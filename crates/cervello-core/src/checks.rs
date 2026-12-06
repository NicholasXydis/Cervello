use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde_json::Value;

use crate::files;
use crate::models::{Layout, Problem};

const KEYS: [&str; 2] = ["ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN"];

pub fn quick(layout: &Layout, lookup: impl Fn(&str) -> Option<String>) -> Vec<Problem> {
    let mut found = hash_list(&layout.cervello_root());
    found.extend(sandbox_on(&layout.managed.join("managed-settings.json")));
    for key in KEYS {
        if lookup(key).is_some_and(|value| !value.is_empty()) {
            found.push(Problem::new(
                "environment",
                1,
                format!("{key} is set, unset it so the subscription login is used"),
            ));
        }
    }
    found
}

const REQUIRED: [&str; 6] = [
    "policy/guard.toml",
    "policy/settings.toml",
    "policy/sites.toml",
    "policy/sites-stacks.toml",
    "policy/sites-languages.toml",
    "install.toml",
];

pub fn hash_list(root: &Path) -> Vec<Problem> {
    let listing = root.join("hashes.json");
    let shown = listing.display().to_string();
    let Ok(text) = fs::read_to_string(&listing) else {
        return vec![Problem::new(shown, 1, "missing, run cervello init")];
    };
    let Ok(hashes) = serde_json::from_str::<BTreeMap<String, String>>(&text) else {
        return vec![Problem::new(
            shown,
            1,
            "is not valid JSON, run cervello init",
        )];
    };
    let absent: Vec<&str> = REQUIRED
        .into_iter()
        .filter(|name| !hashes.contains_key(*name))
        .collect();
    if !absent.is_empty() {
        return vec![Problem::new(
            shown,
            1,
            format!("does not list {}, run cervello init", absent.join(", ")),
        )];
    }
    hashes
        .iter()
        .filter(|(relative, digest)| {
            files::file_hash(&root.join(relative)).ok().as_ref() != Some(*digest)
        })
        .map(|(relative, _)| {
            Problem::new(
                root.join(relative).display().to_string(),
                1,
                "changed since install, run cervello init or cervello rollback",
            )
        })
        .collect()
}

pub fn sandbox_on(path: &Path) -> Option<Problem> {
    let shown = path.display().to_string();
    let Ok(text) = fs::read_to_string(path) else {
        return Some(Problem::new(shown, 1, "missing, run cervello init"));
    };
    let settings: Value = serde_json::from_str(&text).unwrap_or_default();
    let on = |key: &str| settings["sandbox"][key].as_bool() == Some(true);
    if on("enabled") && on("failIfUnavailable") {
        return None;
    }
    Some(Problem::new(
        shown,
        1,
        "the sandbox is not required, run cervello init",
    ))
}
