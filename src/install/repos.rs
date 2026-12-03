use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use cervello_core::models::Layout;
use serde::{Deserialize, Serialize};

pub const CLASSES: [&str; 5] = ["own", "shared", "unknown", "hackathon", "scratch"];
pub const COMMENTS: [&str; 3] = ["none", "allowed", "required"];
pub const AGENTS: [&str; 3] = ["codex", "opencode", "gemini"];
pub const FOLDERS: [&str; 5] = ["Code", "Projects", "Developer", "src", "repos"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub path: String,
    pub class: String,
    #[serde(default = "none")]
    pub comments: String,
    #[serde(default)]
    pub agents: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ends: Option<String>,
}

fn none() -> String {
    "none".to_string()
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Registry {
    #[serde(default)]
    pub repos: BTreeMap<String, Entry>,
    #[serde(flatten)]
    pub rest: toml::Table,
}

pub fn path(layout: &Layout) -> PathBuf {
    layout.private().join("registry.toml")
}

pub fn load(layout: &Layout) -> Result<Registry, String> {
    let file = path(layout);
    match fs::read_to_string(&file) {
        Ok(text) => toml::from_str(&text)
            .map_err(|error| format!("{}:1 is not valid TOML, {error}", file.display())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Registry::default()),
        Err(error) => Err(format!("{}:1 cannot be read, {error}", file.display())),
    }
}

pub fn save(layout: &Layout, registry: &Registry) -> Result<(), String> {
    let text = toml::to_string(registry).map_err(|error| error.to_string())?;
    cervello_core::files::atomic_write(&path(layout), &text).map_err(|error| error.to_string())
}

pub fn expanded(raw: &str, home: &Path) -> PathBuf {
    raw.strip_prefix("~/")
        .map_or_else(|| PathBuf::from(raw), |rest| home.join(rest))
}

fn real(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

pub fn class_of(layout: &Layout, registry: &Registry, dir: &Path, today: &str) -> (String, String) {
    let here = real(dir);
    let mut candidates: Vec<(String, String, PathBuf)> = vec![
        (
            "your vault".to_string(),
            "own".to_string(),
            real(&layout.vault),
        ),
        (
            "Cervello's cache".to_string(),
            "own".to_string(),
            real(&layout.cache()),
        ),
    ];
    for (name, entry) in &registry.repos {
        let ended =
            entry.class == "hackathon" && entry.ends.as_deref().is_some_and(|ends| ends < today);
        let class = if ended { "own" } else { entry.class.as_str() };
        candidates.push((
            name.clone(),
            class.to_string(),
            real(&expanded(&entry.path, &layout.home)),
        ));
    }
    candidates
        .into_iter()
        .filter(|(_, _, path)| here.starts_with(path))
        .max_by_key(|(_, _, path)| path.as_os_str().len())
        .map_or_else(
            || (String::new(), "unknown".to_string()),
            |(name, class, _)| (name, class),
        )
}

pub fn checked(kind: &str, value: &str, allowed: &[&str]) -> Result<String, String> {
    if allowed.contains(&value) {
        Ok(value.to_string())
    } else {
        Err(format!(
            "{value} is not a {kind}. Choose one of {}",
            allowed.join(", ")
        ))
    }
}

pub fn agent_list(text: &str) -> Result<Vec<String>, String> {
    text.split(',')
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(|item| checked("add on agent", item, &AGENTS))
        .collect()
}

pub fn date(text: &str) -> Result<String, String> {
    let parts: Vec<u32> = text
        .split('-')
        .filter_map(|part| part.parse().ok())
        .collect();
    let shaped = text.len() == 10 && text.chars().filter(|char| *char == '-').count() == 2;
    let valid = match parts.as_slice() {
        [year, month, day] if shaped && (1..=12).contains(month) => {
            let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
            let last = match month {
                2 if leap => 29,
                2 => 28,
                4 | 6 | 9 | 11 => 30,
                _ => 31,
            };
            (1..=last).contains(day)
        }
        _ => false,
    };
    if valid {
        Ok(text.to_string())
    } else {
        Err(format!("{text} is not a date. Write it as 2026-12-31"))
    }
}

pub fn name_for(registry: &Registry, folder: &Path) -> String {
    let base = folder.file_name().map_or_else(
        || "project".to_string(),
        |name| name.to_string_lossy().to_string(),
    );
    let mut name = base.clone();
    let mut number = 2;
    while registry.repos.contains_key(&name) {
        name = format!("{base}-{number}");
        number += 1;
    }
    name
}

pub fn listed(layout: &Layout, registry: &Registry, folder: &Path) -> bool {
    let target = real(folder);
    registry
        .repos
        .values()
        .any(|entry| real(&expanded(&entry.path, &layout.home)) == target)
}

pub fn show(registry: &Registry) -> String {
    if registry.repos.is_empty() {
        return "No repositories are listed yet. Add one with cervello repo add <path> --class own"
            .to_string();
    }
    registry
        .repos
        .iter()
        .map(|(name, entry)| {
            let agents = if entry.agents.is_empty() {
                "no add on agents".to_string()
            } else {
                entry.agents.join(", ")
            };
            let ends = entry
                .ends
                .as_ref()
                .map_or_else(String::new, |ends| format!(" until {ends}"));
            format!(
                "{name}  {}{ends}  comments {}  {agents}  {}",
                entry.class, entry.comments, entry.path
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}
