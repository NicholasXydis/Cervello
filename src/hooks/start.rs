use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use cervello_core::models::{Layout, Problem, Record};
use cervello_core::state::State;
use cervello_core::{clock, files};
use cervello_guard::paths::{real, text as path_text, under};
use serde_json::Value;

use super::{helpers, text};

const HANDOFF_LINES: usize = 40;
const LARGE_BYTES: u64 = 5_000_000;
const OLD_SECONDS: u64 = 2 * 86_400;
const KEYS: [&str; 2] = ["ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN"];

pub fn run(event: &Value, layout: &Layout, now: u64) -> Result<String, String> {
    let session = text(event, "session_id");
    let state = State::new(layout.state());
    if matches!(text(event, "source"), "" | "startup") {
        helpers::reset(layout, session, now)?;
    }
    let problems = quick(layout, |key| std::env::var(key).ok());
    if !problems.is_empty() {
        state
            .remove("health", session)
            .map_err(|error| error.to_string())?;
        let found: Vec<String> = problems.iter().take(5).map(ToString::to_string).collect();
        return Ok(format!(
            "Cervello start check failed. {} Fix the cause and start a new session.",
            found.join(" ")
        ));
    }
    let health = Record::Health {
        session: session.to_string(),
        at: clock::stamp(now),
        floor: "ok".to_string(),
        sandbox: "ok".to_string(),
        login: "subscription".to_string(),
        version: release(layout),
    };
    state
        .write("health", session, &health)
        .map_err(|error| error.to_string())?;
    Ok(greeting(event, layout, now))
}

fn greeting(event: &Value, layout: &Layout, now: u64) -> String {
    let cwd = text(event, "cwd");
    let (name, class) = project(layout, cwd, &clock::day(now));
    let mut lines = vec![format!("Cervello is on. Project {name}, class {class}.")];
    if class == "unknown" {
        lines.push(format!(
            "This folder is not in the registry, so only file reads run here. To register it, the owner runs cervello repo \"{cwd}\" in their own terminal."
        ));
    }
    if let Some(notes) = handoff(layout, &name) {
        lines.push("Handoff from the last session".to_string());
        lines.push(notes);
    }
    if let Some(warning) = resumed(event, now) {
        lines.push(warning);
    }
    lines.join("\n")
}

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

fn hash_list(root: &Path) -> Vec<Problem> {
    let listing = root.join("hashes.json");
    let Ok(text) = fs::read_to_string(&listing) else {
        return vec![Problem::new(
            listing.display().to_string(),
            1,
            "missing, run cervello install",
        )];
    };
    let Ok(hashes) = serde_json::from_str::<BTreeMap<String, String>>(&text) else {
        return vec![Problem::new(
            listing.display().to_string(),
            1,
            "is not valid JSON, run cervello install",
        )];
    };
    hashes
        .iter()
        .filter(|(relative, digest)| {
            files::file_hash(&root.join(relative)).ok().as_ref() != Some(*digest)
        })
        .map(|(relative, _)| {
            Problem::new(
                root.join(relative).display().to_string(),
                1,
                "changed since install, run cervello install or cervello rollback",
            )
        })
        .collect()
}

fn sandbox_on(path: &Path) -> Option<Problem> {
    let shown = path.display().to_string();
    let Ok(text) = fs::read_to_string(path) else {
        return Some(Problem::new(shown, 1, "missing, run cervello install"));
    };
    let settings: Value = serde_json::from_str(&text).unwrap_or_default();
    let on = |key: &str| settings["sandbox"][key].as_bool() == Some(true);
    if on("enabled") && on("failIfUnavailable") {
        return None;
    }
    Some(Problem::new(
        shown,
        1,
        "the sandbox is not required, run cervello install",
    ))
}

fn release(layout: &Layout) -> String {
    fs::canonicalize(layout.current())
        .ok()
        .and_then(|path| {
            path.file_name()
                .map(|name| name.to_string_lossy().to_string())
        })
        .unwrap_or_else(|| "none".to_string())
}

fn project(layout: &Layout, cwd: &str, today: &str) -> (String, String) {
    let here = real(&PathBuf::from(cwd));
    let fallback = || {
        let name = here
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().to_string());
        (name, "unknown".to_string())
    };
    let Ok(registry) = files::read_toml::<toml::Table>(&layout.private().join("registry.toml"))
    else {
        return fallback();
    };
    let repos = registry.get("repos").and_then(toml::Value::as_table);
    let best = repos
        .into_iter()
        .flatten()
        .filter_map(|(name, entry)| {
            let raw = entry.get("path")?.as_str()?;
            let path = raw
                .strip_prefix("~/")
                .map_or_else(|| PathBuf::from(raw), |rest| layout.home.join(rest));
            let path = real(&path);
            under(&here, &path).then(|| (path_text(&path).len(), name, entry))
        })
        .max_by_key(|(length, _, _)| *length);
    let Some((_, name, entry)) = best else {
        return fallback();
    };
    let class = entry
        .get("class")
        .and_then(toml::Value::as_str)
        .unwrap_or("unknown");
    let ended = entry
        .get("ends")
        .map(|ends| {
            ends.as_str()
                .map_or_else(|| ends.to_string(), str::to_string)
        })
        .is_some_and(|ends| ends.as_str() < today);
    let class = if class == "hackathon" && ended {
        "own"
    } else {
        class
    };
    (name.clone(), class.to_string())
}

fn handoff(layout: &Layout, name: &str) -> Option<String> {
    let path = layout.vault.join("Projects").join(name).join("handoff.md");
    let text = fs::read_to_string(path).ok()?;
    let lines: Vec<&str> = text.lines().take(HANDOFF_LINES).collect();
    (!lines.is_empty()).then(|| lines.join("\n"))
}

fn resumed(event: &Value, now: u64) -> Option<String> {
    if text(event, "source") != "resume" {
        return None;
    }
    let meta = fs::metadata(text(event, "transcript_path")).ok()?;
    let changed = meta
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs();
    (meta.len() > LARGE_BYTES && now.saturating_sub(changed) > OLD_SECONDS).then(|| {
        "This resumed session is large and old. A fresh session with /handoff costs less."
            .to_string()
    })
}
