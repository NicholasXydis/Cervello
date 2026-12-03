use std::fs;
use std::path::{Path, PathBuf};

use cervello_core::lesson_words::{self, LIMIT};
use cervello_core::models::Layout;

use super::notes::{body, candidates, guidance, marker, skipped};
use super::scan::Item;

pub struct Imported {
    pub lessons: Vec<String>,
    pub skipped: usize,
    pub agents: Vec<(PathBuf, String, Vec<String>)>,
    pub rules: Vec<String>,
}

fn ours(line: &str) -> bool {
    line.trim_start().starts_with('@') && line.contains("/.cervello/releases/")
}

pub fn own_lines(path: &Path) -> Option<String> {
    let text = fs::read_to_string(path).ok()?;
    let kept: Vec<&str> = text.lines().filter(|line| !ours(line)).collect();
    let joined = kept.join("\n").trim().to_string();
    (!joined.is_empty()).then(|| joined + "\n")
}

pub fn cervello_lines(path: &Path) -> String {
    fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter(|line| ours(line))
        .map(|line| format!("{line}\n"))
        .collect()
}

fn plain_lines(text: &str) -> Vec<String> {
    let mut fenced = false;
    let mut found = Vec::new();
    for line in body(text).lines() {
        let line = line.trim();
        if line.starts_with("```") || line.starts_with("~~~") {
            fenced = !fenced;
            continue;
        }
        if fenced || skipped(line) {
            continue;
        }
        let line = marker(line).trim();
        if !line.is_empty() {
            found.push(line.to_string());
        }
    }
    found
}

fn markdown(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.is_dir() && !meta.file_type().is_symlink() {
            markdown(&path, found);
        } else if meta.is_file() && path.extension().is_some_and(|ext| ext == "md") {
            found.push(path);
        }
    }
}

fn lessons(items: &[&Item], personal: &[String]) -> (Vec<String>, usize) {
    let mut kept = Vec::new();
    let mut skipped = 0;
    let mut files = Vec::new();
    for item in items {
        markdown(&item.path, &mut files);
    }
    files.sort();
    for file in files {
        let text = fs::read_to_string(&file).unwrap_or_default();
        if !guidance(&text) {
            continue;
        }
        for line in candidates(&text) {
            let fits = line.chars().count() <= LIMIT;
            if fits && lesson_words::refused(&line, personal).is_none() && !kept.contains(&line) {
                kept.push(line);
            } else {
                skipped += 1;
            }
        }
    }
    (kept, skipped)
}

fn agents(items: &[&Item]) -> Vec<(PathBuf, String, Vec<String>)> {
    let mut found: Vec<(PathBuf, String, Vec<String>)> = Vec::new();
    for item in items {
        let name = item.path.to_string_lossy().replace('\\', "/");
        let root = if name.ends_with("/.claude/CLAUDE.md") {
            item.path.parent().and_then(Path::parent)
        } else if name.ends_with("/CLAUDE.md") {
            item.path.parent()
        } else {
            None
        };
        let Some(root) = root else { continue };
        let text: String = fs::read_to_string(&item.path)
            .unwrap_or_default()
            .lines()
            .filter(|line| line.trim() != "@AGENTS.md")
            .map(|line| format!("{line}\n"))
            .collect();
        if text.trim().is_empty() {
            continue;
        }
        let target = root.join("AGENTS.md");
        let before = match found.iter().find(|(path, _, _)| *path == target) {
            Some((_, after, _)) => after.clone(),
            None => fs::read_to_string(&target).unwrap_or_default(),
        };
        if before.contains(text.trim()) {
            continue;
        }
        let after = if before.trim().is_empty() {
            text
        } else {
            format!("{}\n\n{text}", before.trim_end())
        };
        let shown = super::super::diff::lines(&before, &after, &target.to_string_lossy());
        found.retain(|(path, _, _)| *path != target);
        found.push((target, after, shown));
    }
    found
}

fn rules(items: &[&Item], layout: &Layout, personal: &[String]) -> Vec<String> {
    let memory = layout.home.join(".claude").join("CLAUDE.md");
    items
        .iter()
        .filter(|item| item.path == memory)
        .filter_map(|item| own_lines(&item.path))
        .flat_map(|text| plain_lines(&text))
        .filter(|line| lesson_words::refused(line, personal).is_none())
        .collect()
}

pub fn plan(layout: &Layout, groups: &[&str], items: &[Item], personal: &[String]) -> Imported {
    let chosen = |group: &str| -> Vec<&Item> {
        if groups.contains(&group) {
            items.iter().filter(|item| item.group == group).collect()
        } else {
            Vec::new()
        }
    };
    let (lessons, skipped) = lessons(&chosen("memory"), personal);
    Imported {
        lessons,
        skipped,
        agents: agents(&chosen("project-rules")),
        rules: rules(&chosen("agent-setup"), layout, personal),
    }
}

pub fn preview(imported: &Imported) -> String {
    let mut lines = Vec::new();
    if !imported.lessons.is_empty() || imported.skipped > 0 {
        lines.push(format!(
            "{} memory notes become lessons waiting for your approval, {} lines are skipped as too long, private or about safety",
            imported.lessons.len(),
            imported.skipped
        ));
        lines.extend(
            imported
                .lessons
                .iter()
                .take(10)
                .map(|line| format!("  {line}")),
        );
    }
    for (path, _, shown) in &imported.agents {
        lines.push(format!("{} gets your old project rules", path.display()));
        lines.extend(shown.iter().take(20).map(|line| format!("  {line}")));
    }
    if !imported.rules.is_empty() {
        lines.push(format!(
            "{} lines of your global rules join your preset rules, lines with a path, a private detail or a safety topic are left out",
            imported.rules.len()
        ));
        lines.extend(
            imported
                .rules
                .iter()
                .take(20)
                .map(|line| format!("  {line}")),
        );
    }
    lines.join("\n")
}
