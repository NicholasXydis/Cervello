use std::fs;
use std::path::{Path, PathBuf};

use cervello_core::models::Layout;

pub const BUILT: [&str; 4] = ["memory", "project-rules", "agent-setup", "sessions"];
pub const LATER: [&str; 6] = [
    "other-agents",
    "caches",
    "idle-dependencies",
    "models",
    "simulators",
    "duplicates",
];
pub const KEPT: [&str; 4] = ["logins", "ssh", "history", "project-data"];

const SETUP: [&str; 9] = [
    "settings.json",
    "settings.local.json",
    "rules",
    "skills",
    "agents",
    "commands",
    "hooks",
    "output-styles",
    "CLAUDE.md",
];
const PROJECT: [&str; 14] = [
    "CLAUDE.md",
    "CLAUDE.local.md",
    ".claude/CLAUDE.md",
    ".claude/rules",
    ".claude/agents",
    ".claude/commands",
    ".claude/skills",
    ".claude/settings.json",
    ".claude/settings.local.json",
    ".cursorrules",
    ".cursor/rules",
    ".clinerules",
    ".windsurfrules",
    ".github/copilot-instructions.md",
];
const SESSION_FOLDERS: [&str; 4] = ["todos", "shell-snapshots", "file-history", "debug"];
const OWN: [&str; 3] = ["own", "hackathon", "scratch"];

#[derive(Debug, Clone)]
pub struct Item {
    pub group: &'static str,
    pub path: PathBuf,
    pub bytes: u64,
}

fn real(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|meta| !meta.file_type().is_symlink())
}

pub fn size(path: &Path) -> u64 {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return 0;
    };
    if meta.file_type().is_symlink() {
        return 0;
    }
    if !meta.is_dir() {
        return meta.len();
    }
    fs::read_dir(path)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| size(&entry.path()))
        .sum()
}

fn push(found: &mut Vec<Item>, group: &'static str, path: PathBuf) {
    if real(&path) {
        let bytes = size(&path);
        found.push(Item { group, path, bytes });
    }
}

fn projects_folder(layout: &Layout) -> PathBuf {
    layout.home.join(".claude").join("projects")
}

fn entries(path: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = fs::read_dir(path)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| real(path))
        .collect();
    found.sort();
    found
}

fn owned_by_cervello(layout: &Layout) -> Vec<PathBuf> {
    super::super::user::owned_list(layout)
        .map(|owned| {
            owned
                .files
                .into_iter()
                .map(|file| PathBuf::from(file.path))
                .collect()
        })
        .unwrap_or_default()
}

fn setup(layout: &Layout, found: &mut Vec<Item>) {
    let claude = layout.home.join(".claude");
    let owned = owned_by_cervello(layout);
    for name in SETUP {
        let path = claude.join(name);
        if name == "skills" || name == "agents" {
            for inner in entries(&path) {
                let ours = owned.iter().any(|file| file.starts_with(&inner));
                let synced =
                    name == "skills" && inner.file_name().is_some_and(|leaf| leaf == "synced");
                if !ours && !synced {
                    push(found, "agent-setup", inner);
                }
            }
        } else if name == "CLAUDE.md" {
            if super::import::own_lines(&path).is_some() {
                push(found, "agent-setup", path);
            }
        } else {
            push(found, "agent-setup", path);
        }
    }
}

pub fn repositories(layout: &Layout) -> Vec<PathBuf> {
    let Ok(registry) = super::super::repos::load(layout) else {
        return Vec::new();
    };
    let mut found: Vec<PathBuf> = registry
        .repos
        .values()
        .filter(|entry| OWN.contains(&entry.class.as_str()))
        .map(|entry| super::super::profile::expand_home(&entry.path, &layout.home))
        .filter(|path| real(path) && path.is_dir() && *path != layout.home)
        .collect();
    found.sort();
    found.dedup();
    found
}

pub fn scan(layout: &Layout) -> Vec<Item> {
    let mut found = Vec::new();
    for project in entries(&projects_folder(layout)) {
        push(&mut found, "memory", project.join("memory"));
        for inner in entries(&project) {
            if inner.file_name().is_some_and(|name| name != "memory") {
                push(&mut found, "sessions", inner);
            }
        }
    }
    for name in SESSION_FOLDERS {
        push(
            &mut found,
            "sessions",
            layout.home.join(".claude").join(name),
        );
    }
    setup(layout, &mut found);
    for repository in repositories(layout) {
        for name in PROJECT {
            push(&mut found, "project-rules", repository.join(name));
        }
    }
    found
}

pub fn shown_size(bytes: u64) -> String {
    match bytes {
        0..1_000 => format!("{bytes} B"),
        1_000..1_000_000 => format!("{} KB", bytes / 1_000),
        1_000_000..1_000_000_000 => format!("{} MB", bytes / 1_000_000),
        _ => format!("{} GB", bytes / 1_000_000_000),
    }
}
