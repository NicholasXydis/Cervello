use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::files;
use crate::models::Layout;

pub const LOADED: usize = 40;
const NOTE_LINES: usize = 120;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Lesson {
    pub id: String,
    pub lane: u8,
    pub scope: String,
    pub category: String,
    pub statement: String,
    pub evidence: String,
    pub status: String,
    pub created: String,
    pub uses: u32,
}

pub fn folder(layout: &Layout) -> PathBuf {
    layout.private().join("learned").join("lessons")
}

fn path(layout: &Layout, id: &str) -> PathBuf {
    folder(layout).join(format!("{id}.toml"))
}

pub fn valid_id(id: &str) -> bool {
    let bytes = id.as_bytes();
    id.len() == 15
        && bytes[..10].iter().enumerate().all(|(at, byte)| {
            if at == 4 || at == 7 {
                *byte == b'-'
            } else {
                byte.is_ascii_digit()
            }
        })
        && bytes[10] == b'-'
        && bytes[11..]
            .iter()
            .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
}

pub fn new_id(layout: &Layout, day: &str, seed: &str) -> String {
    let mut round = 0u32;
    loop {
        let digest = Sha256::digest(format!("{seed}\0{round}\0{}", std::process::id()).as_bytes());
        let id = format!("{day}-{:02x}{:02x}", digest[0], digest[1]);
        if !path(layout, &id).exists() {
            return id;
        }
        round += 1;
    }
}

pub fn all(layout: &Layout) -> (Vec<Lesson>, Vec<String>) {
    let mut found = Vec::new();
    let mut damaged = Vec::new();
    let Ok(entries) = fs::read_dir(folder(layout)) else {
        return (found, damaged);
    };
    for entry in entries.flatten() {
        let file = entry.path();
        if file.extension().is_none_or(|ext| ext != "toml") {
            continue;
        }
        match files::read_toml::<Lesson>(&file) {
            Ok(lesson)
                if valid_id(&lesson.id)
                    && file
                        .file_stem()
                        .is_some_and(|stem| stem.to_string_lossy() == lesson.id) =>
            {
                found.push(lesson);
            }
            _ => damaged.push(file.display().to_string()),
        }
    }
    found.sort_by(|a, b| b.created.cmp(&a.created).then(a.id.cmp(&b.id)));
    (found, damaged)
}

pub fn find(layout: &Layout, id: &str) -> Option<Lesson> {
    if !valid_id(id) {
        return None;
    }
    files::read_toml(&path(layout, id)).ok()
}

pub fn save(layout: &Layout, lesson: &Lesson) -> Result<(), String> {
    if !valid_id(&lesson.id) {
        return Err(format!("{} is not a lesson id", lesson.id));
    }
    let text = toml::to_string(lesson).map_err(|error| error.to_string())?;
    files::atomic_write(&path(layout, &lesson.id), &text).map_err(|error| error.to_string())
}

pub fn remove(layout: &Layout, id: &str) -> Result<bool, String> {
    if !valid_id(id) {
        return Ok(false);
    }
    match fs::remove_file(path(layout, id)) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error.to_string()),
    }
}

pub fn event(layout: &Layout, day: &str, line: &serde_json::Value) -> Result<(), String> {
    let file = layout
        .private()
        .join("learned")
        .join("events")
        .join(format!("{day}.jsonl"));
    files::append_line(&file, &line.to_string()).map_err(|error| error.to_string())
}

fn loads(lesson: &Lesson) -> bool {
    matches!(lesson.status.as_str(), "active" | "probation")
}

pub fn loaded(layout: &Layout, project: Option<&str>) -> Vec<String> {
    let scope = project.map(|name| format!("project:{name}"));
    let (lessons, _) = all(layout);
    let ours = lessons
        .iter()
        .filter(|lesson| loads(lesson) && Some(&lesson.scope) == scope.as_ref());
    let global = lessons
        .iter()
        .filter(|lesson| loads(lesson) && lesson.scope == "global");
    ours.chain(global)
        .take(LOADED)
        .map(|lesson| format!("- {}", lesson.statement))
        .collect()
}

fn note(lessons: &[&Lesson], title: &str) -> String {
    let mut lines = vec![format!("# {title}"), String::new()];
    if lessons.is_empty() {
        lines.push("No lessons yet.".to_string());
    }
    for lesson in lessons.iter().take(NOTE_LINES - 3) {
        lines.push(format!(
            "- {} ({}, {})",
            lesson.statement, lesson.status, lesson.id
        ));
    }
    lines.join("\n") + "\n"
}

pub fn render(layout: &Layout) -> Result<(), String> {
    let (lessons, _) = all(layout);
    let write = |file: &Path, text: &str| {
        files::atomic_write(file, text).map_err(|error| error.to_string())
    };
    let global: Vec<&Lesson> = lessons
        .iter()
        .filter(|lesson| lesson.scope == "global")
        .collect();
    write(
        &layout.vault.join("Preferences").join("learned.md"),
        &note(&global, "Lessons for every project"),
    )?;
    let mut projects: Vec<&str> = lessons
        .iter()
        .filter_map(|lesson| lesson.scope.strip_prefix("project:"))
        .collect();
    projects.sort_unstable();
    projects.dedup();
    for name in projects {
        if name.is_empty() || name.contains(['/', '\\']) || name.starts_with('.') {
            continue;
        }
        let scope = format!("project:{name}");
        let chosen: Vec<&Lesson> = lessons
            .iter()
            .filter(|lesson| lesson.scope == scope)
            .collect();
        write(
            &layout.vault.join("Projects").join(name).join("learned.md"),
            &note(&chosen, &format!("Lessons for {name}")),
        )?;
    }
    Ok(())
}

const RULES_SHOWN: usize = 60;

pub fn owner_rules(layout: &Layout) -> Vec<String> {
    std::fs::read_to_string(layout.preset().join("rules").join("owner.md"))
        .unwrap_or_default()
        .lines()
        .map(str::trim_end)
        .filter(|line| !line.trim().is_empty())
        .take(RULES_SHOWN)
        .map(str::to_string)
        .collect()
}
