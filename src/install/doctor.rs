use std::fs;
use std::io::Read;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, UNIX_EPOCH};

use cervello_core::checks;
use cervello_core::models::{Layout, Problem};
use serde::Deserialize;

const TOKEN_DAYS: f64 = 90.0;
const WARN_DAYS: f64 = 14.0;
const VERSION_LIMIT: Duration = Duration::from_secs(20);

#[derive(Deserialize)]
struct Tools {
    tool: Vec<Tool>,
}

#[derive(Deserialize)]
struct Tool {
    name: String,
    #[serde(default)]
    version: String,
    #[serde(default)]
    source: String,
}

fn token(layout: &Layout, now: u64) -> Vec<Problem> {
    let path = layout.secrets().join("github");
    let shown = path.display().to_string();
    let meta = match fs::metadata(&path) {
        Ok(meta) => meta,
        Err(_) => return Vec::new(),
    };
    let made = meta
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |since| since.as_secs());
    let left = TOKEN_DAYS - now.saturating_sub(made) as f64 / 86_400.0;
    if left >= WARN_DAYS {
        return Vec::new();
    }
    vec![Problem::new(
        shown,
        1,
        format!(
            "the GitHub token runs out in about {} days, make a new one",
            left as i64
        ),
    )]
}

fn version_of(command: &str) -> String {
    let Ok(mut child) = Command::new(command)
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        return String::new();
    };
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if started.elapsed() < VERSION_LIMIT => {
                std::thread::sleep(Duration::from_millis(10));
            }
            _ => {
                let _ = child.kill();
                return String::new();
            }
        }
    }
    let mut text = String::new();
    if let Some(mut output) = child.stdout.take() {
        let _ = output.read_to_string(&mut text);
    }
    text
}

fn versions(layout: &Layout) -> Vec<Problem> {
    let path = layout.current().join("policy").join("tools.toml");
    let tools: Tools = match cervello_core::files::read_toml(&path) {
        Ok(tools) => tools,
        Err(error) => {
            return vec![Problem::new(
                path.display().to_string(),
                1,
                format!("{error}, run cervello init"),
            )];
        }
    };
    tools
        .tool
        .iter()
        .filter(|tool| tool.source == "installed" && !tool.version.is_empty())
        .filter(|tool| {
            let command = if tool.name == "claude-code" {
                "claude"
            } else {
                tool.name.as_str()
            };
            !version_of(command)
                .split_whitespace()
                .any(|word| word.trim_start_matches('v') == tool.version)
        })
        .map(|tool| {
            Problem::new(
                "policy/tools.toml",
                1,
                format!(
                    "{} is not {}, run cervello upgrade or pin the new version",
                    tool.name, tool.version
                ),
            )
        })
        .collect()
}

fn scanner(layout: &Layout) -> Option<Problem> {
    let path = layout
        .cervello_root()
        .join("bin")
        .join(cervello_core::files::SCANNER);
    let found = if !path.exists() {
        "the secret scanner is missing, run cervello init"
    } else if super::tools::starts(&path).is_err() {
        "the secret scanner does not start on this system, so every edit is refused. Run cervello init"
    } else {
        return None;
    };
    Some(Problem::new(path.display().to_string(), 1, found))
}

fn drift(layout: &Layout) -> Option<Problem> {
    use crate::modules::{available, record, sync};
    if !record::path(layout).exists() && !sync::shared_rules(layout).exists() {
        return None;
    }
    let release = layout.current();
    let planned = record::read(layout).and_then(|list| {
        let modules = available(layout, &release, &list)?;
        sync::plan(layout, &release, &list, &modules)
    });
    let place = sync::rules_folder(layout).display().to_string();
    match planned {
        Ok(plan) => {
            let count = plan.changes.writes.len() + plan.changes.removes.len();
            (count > 0).then(|| {
                Problem::new(
                    place,
                    1,
                    format!("{count} files Cervello writes for agents changed or are missing. Run cervello sync"),
                )
            })
        }
        Err(error) => Some(Problem::new(
            place,
            1,
            format!("the module list cannot be read, {error}"),
        )),
    }
}

pub fn run(layout: &Layout, lookup: impl Fn(&str) -> Option<String>, now: u64) -> Vec<Problem> {
    let mut found = checks::quick(layout, lookup);
    found.extend(token(layout, now));
    found.extend(versions(layout));
    found.extend(scanner(layout));
    found.extend(drift(layout));
    found
}

pub fn report(found: &[Problem]) -> (u8, String) {
    if found.is_empty() {
        return (0, "cervello doctor found nothing to fix".to_string());
    }
    let lines: Vec<String> = found.iter().map(ToString::to_string).collect();
    (1, lines.join("\n"))
}
