use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

const PHASE: [&str; 25] = [
    "T1.1", "T1.2", "T1.3", "T1.4", "T1.5", "T1.8", "T1.9", "T1.11", "T1.12", "T1.14", "T1.15",
    "T1.16", "T1.20", "T1.21", "T1.22", "T1.23", "T1.24", "T1.25", "T1.26", "T1.27", "T1.31",
    "T1.33", "T1.34", "T1.35", "T1.44",
];
pub const LIVE: [&str; 8] = ["T1.1", "T1.2", "T1.3", "T1.4", "T1.5", "T1.6", "T1.7", "S1"];

fn leading_id(text: &str) -> Option<(String, &str)> {
    let mut chars = text.chars();
    let letter = chars.next().filter(|char| "gtfrcs".contains(*char))?;
    let rest = chars.as_str();
    let first: String = rest.chars().take_while(char::is_ascii_digit).collect();
    if first.is_empty() {
        return None;
    }
    let after = &rest[first.len()..];
    let second: String = after
        .strip_prefix('_')
        .map(|tail| tail.chars().take_while(char::is_ascii_digit).collect())
        .unwrap_or_default();
    let ending = &after[if second.is_empty() {
        0
    } else {
        second.len() + 1
    }..];
    if !(ending.is_empty() || ending.starts_with('_')) {
        return None;
    }
    let upper = letter.to_ascii_uppercase();
    let found = if second.is_empty() {
        format!("{upper}{first}")
    } else {
        format!("{upper}{first}.{second}")
    };
    Some((found, ending.strip_prefix('_').unwrap_or(ending)))
}

pub fn test_ids(name: &str) -> Vec<String> {
    let mut rest = name.rsplit("::").next().unwrap_or(name);
    let mut found = Vec::new();
    while let Some((next, after)) = leading_id(rest) {
        found.push(next);
        rest = after;
    }
    found
}

pub fn test_id(name: &str) -> Option<String> {
    test_ids(name).into_iter().next()
}

pub fn outcomes(output: &str) -> (BTreeMap<String, bool>, Vec<String>) {
    let mut by_id: BTreeMap<String, bool> = BTreeMap::new();
    let mut failed = Vec::new();
    for line in output.lines() {
        let Some(rest) = line.strip_prefix("test ") else {
            continue;
        };
        let Some((name, result)) = rest.rsplit_once(" ... ") else {
            continue;
        };
        let passed = match result.trim() {
            "ok" => true,
            "FAILED" => false,
            _ => continue,
        };
        if !passed {
            failed.push(name.to_string());
        }
        for found in test_ids(name) {
            let before = by_id.get(&found).copied().unwrap_or(true);
            by_id.insert(found, before && passed);
        }
    }
    (by_id, failed)
}

fn state(by_id: &BTreeMap<String, bool>, found: &str) -> &'static str {
    match by_id.get(found) {
        None => "not built",
        Some(true) => "pass",
        Some(false) => "fail",
    }
}

pub fn status(
    by_id: &BTreeMap<String, bool>,
    live: &BTreeMap<String, String>,
    today: &str,
) -> String {
    let mut lines = vec![
        "# Status".to_string(),
        String::new(),
        format!(
            "Written by cervello test on {today}. Live results come only from cervello test --live in your own terminal."
        ),
        String::new(),
        "## Guard steps".to_string(),
        String::new(),
    ];
    lines.extend((0..=16).map(|step| format!("- G{step} {}", state(by_id, &format!("G{step}")))));
    lines.extend([
        String::new(),
        "## Phase 1a tests".to_string(),
        String::new(),
    ]);
    for found in PHASE
        .iter()
        .chain(LIVE.iter().filter(|item| !PHASE.contains(item)))
    {
        let extra = if LIVE.contains(found) {
            format!(
                ", live {}",
                live.get(*found).map_or("not run", String::as_str)
            )
        } else {
            String::new()
        };
        lines.push(format!("- {found} unit {}{extra}", state(by_id, found)));
    }
    let listed: Vec<String> = (0..=16)
        .map(|step| format!("G{step}"))
        .chain(PHASE.iter().chain(LIVE.iter()).map(|item| item.to_string()))
        .collect();
    lines.extend([String::new(), "## Other checks".to_string(), String::new()]);
    lines.extend(
        by_id
            .keys()
            .filter(|found| !listed.contains(found))
            .map(|found| format!("- {found} {}", state(by_id, found))),
    );
    lines.join("\n") + "\n"
}

pub struct Unit {
    pub by_id: BTreeMap<String, bool>,
    pub failed: Vec<String>,
    pub passed: bool,
}

pub fn unit(root: &Path) -> Result<Unit, String> {
    let output = Command::new("cargo")
        .args([
            "test",
            "--workspace",
            "--features",
            "test-root",
            "--no-fail-fast",
        ])
        .current_dir(root)
        .output()
        .map_err(|error| format!("cargo did not start, {error}"))?;
    let text = String::from_utf8_lossy(&output.stdout);
    let (by_id, mut failed) = outcomes(&text);
    if !output.status.success() && failed.is_empty() {
        let errors = String::from_utf8_lossy(&output.stderr);
        failed.push(
            errors
                .lines()
                .rev()
                .take(20)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect::<Vec<_>>()
                .join("\n"),
        );
    }
    Ok(Unit {
        by_id,
        failed,
        passed: output.status.success(),
    })
}

fn tests_for(root: &Path, live: bool) -> Result<Unit, String> {
    if root.join("Cargo.toml").is_file() {
        unit(root)
    } else if live {
        Ok(Unit {
            by_id: BTreeMap::new(),
            failed: Vec::new(),
            passed: true,
        })
    } else {
        Err("cervello test runs the unit tests only inside the Cervello source folder. Run cervello test --live for the live tests".to_string())
    }
}

pub fn command(root: &Path, home: &Path, live: bool, today: &str) -> (u8, String) {
    let Unit {
        by_id,
        failed,
        passed,
    } = match tests_for(root, live) {
        Ok(found) => found,
        Err(error) => return (1, error),
    };
    let saved = home.join(".cervello").join("state").join("live.json");
    let results: BTreeMap<String, String> = if live {
        match cervello_core::paths::resolve() {
            Ok(layout) => match super::live::folder(home) {
                Ok(base) => super::live::run(&saved, &layout, &base),
                Err(error) => return (1, error),
            },
            Err(error) => {
                return (
                    1,
                    format!("cervello test --live cannot find the install, {error}"),
                );
            }
        }
    } else {
        std::fs::read_to_string(&saved)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    };
    if root.join("docs").is_dir() && root.join("policy").is_dir() {
        let _ = cervello_core::files::atomic_write(
            &root.join("docs").join("STATUS.md"),
            &status(&by_id, &results, today),
        );
    }
    let live_ok = !live || results.values().all(|value| value == "pass");
    let mut shown = failed;
    if live {
        shown.extend(
            results
                .iter()
                .filter(|(_, value)| *value != "pass")
                .map(|(name, value)| format!("{name} {value}")),
        );
    }
    ((!(passed && live_ok)).into(), shown.join("\n"))
}
