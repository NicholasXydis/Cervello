use std::fs;
use std::path::Path;

const SKIP_DIRS: [&str; 12] = [
    ".git",
    ".claude",
    ".github",
    ".live",
    "private",
    "__pycache__",
    ".cache",
    "node_modules",
    ".venv",
    "build",
    "dist",
    "target",
];

const GENERATED: [&str; 3] = ["fuzz/corpus/", "fuzz/artifacts/", "fuzz/coverage/"];

pub fn generated(relative: &str) -> bool {
    GENERATED.iter().any(|folder| relative.starts_with(folder))
}

fn skipped(relative: &str) -> bool {
    relative.starts_with("tests/fixtures/")
        || generated(relative)
        || relative.split('/').any(|part| {
            SKIP_DIRS.contains(&part) || part.ends_with(".egg-info") || part.starts_with('.')
        })
}

fn skipped_wide(relative: &str) -> bool {
    relative.starts_with("tests/fixtures/structure/")
        || generated(relative)
        || relative.split('/').any(|part| {
            (SKIP_DIRS.contains(&part) && part != ".github") || part.ends_with(".egg-info")
        })
}

fn walk(
    root: &Path,
    relative: &str,
    files: &mut Vec<String>,
    folders: &mut Vec<String>,
    skip: fn(&str) -> bool,
) {
    let Ok(entries) = fs::read_dir(root.join(relative)) else {
        return;
    };
    let mut names: Vec<(String, bool)> = entries
        .flatten()
        .map(|entry| {
            let name = entry.file_name().to_string_lossy().to_string();
            let folder = entry.file_type().is_ok_and(|kind| kind.is_dir());
            (name, folder)
        })
        .collect();
    names.sort();
    for (name, folder) in names {
        let path = if relative.is_empty() {
            name
        } else {
            format!("{relative}/{name}")
        };
        if folder {
            if !skip(&format!("{path}/")) {
                folders.push(format!("{path}/"));
                walk(root, &path, files, folders, skip);
            }
        } else if !skip(&path) {
            files.push(path);
        }
    }
}

pub fn files(root: &Path) -> Vec<String> {
    let mut files = Vec::new();
    walk(root, "", &mut files, &mut Vec::new(), skipped);
    files
}

pub fn every_file(root: &Path) -> Vec<String> {
    let mut files = Vec::new();
    walk(root, "", &mut files, &mut Vec::new(), skipped_wide);
    files
}

pub fn folders(root: &Path) -> Vec<String> {
    let mut folders = Vec::new();
    walk(root, "", &mut Vec::new(), &mut folders, skipped);
    folders
}

pub fn read(root: &Path, relative: &str) -> Option<String> {
    fs::read_to_string(root.join(relative)).ok()
}
