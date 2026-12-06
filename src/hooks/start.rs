use std::fs;
use std::path::PathBuf;

use cervello_core::models::{Layout, Record};
use cervello_core::state::State;
use cervello_core::{clock, files};
use cervello_guard::paths::{real, text as path_text, under};
use serde_json::Value;

use super::{helpers, text};

const HANDOFF_LINES: usize = 40;
const LARGE_BYTES: u64 = 5_000_000;
const OLD_SECONDS: u64 = 2 * 86_400;

pub fn run(event: &Value, layout: &Layout, now: u64) -> Result<String, String> {
    let session = text(event, "session_id");
    let state = State::new(layout.state());
    if matches!(text(event, "source"), "" | "startup") {
        helpers::reset(layout, session, now)?;
    }
    let problems = cervello_core::checks::quick(layout, |key| std::env::var(key).ok());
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
            "This folder is not in the registry, so only file reads run here. To register it, the owner runs cervello repo add \"{cwd}\" --class own, or another class, in their own terminal."
        ));
    }
    if class != "unknown" {
        lines.extend(stacks(layout, cwd));
    }
    if let Some(notes) = handoff(layout, &name) {
        lines.push("Handoff from the last session".to_string());
        lines.push(notes);
    }
    let rules = cervello_core::lessons::owner_rules(layout);
    if !rules.is_empty() {
        lines.push("Rules the owner set".to_string());
        lines.extend(rules);
    }
    let scope = (class != "unknown").then_some(name.as_str());
    let learned = cervello_core::lessons::loaded(layout, scope);
    if !learned.is_empty() {
        lines.push("Lessons the owner taught".to_string());
        lines.extend(learned);
    }
    if let Some(warning) = resumed(event, now) {
        lines.push(warning);
    }
    lines.join("\n")
}

fn stacks(layout: &Layout, cwd: &str) -> Vec<String> {
    let found = crate::modules::record::read(layout).and_then(|list| {
        crate::modules::available(layout, &layout.current(), &list).map(|all| (all, list))
    });
    let (all, list) = match found {
        Ok(both) => both,
        Err(error) => {
            return vec![format!(
                "The stack list cannot be read, {error}. The owner runs cervello list to see why."
            )];
        }
    };
    crate::modules::detect::found(std::path::Path::new(cwd), &all)
        .into_iter()
        .map(|module| {
            let name = &module.manifest.name;
            if list.modules.contains_key(name) {
                let check = module.manifest.check.as_deref().unwrap_or("not set");
                format!("This project uses the {name} stack. Its check is `{check}`.")
            } else {
                format!(
                    "This folder fits the {name} stack, which is off. The owner can turn it on with cervello add {name}."
                )
            }
        })
        .collect()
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

pub(super) fn project(layout: &Layout, cwd: &str, today: &str) -> (String, String) {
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
