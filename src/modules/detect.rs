use std::fs;
use std::path::Path;

use cervello_guard::glob;

use super::manifest::Module;

const DEPTH: usize = 3;
const MOST_ENTRIES: usize = 5000;
const PER_FOLDER: usize = 1000;
const SKIPPED: [&str; 11] = [
    ".git",
    "node_modules",
    "target",
    ".venv",
    "venv",
    "dist",
    "build",
    "__pycache__",
    ".cache",
    ".next",
    ".cervello",
];

fn entries(folder: &Path) -> Vec<(String, bool)> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut names: Vec<(String, bool)> = entries
        .take(PER_FOLDER * 20)
        .flatten()
        .filter_map(|entry| {
            let kind = entry.file_type().ok()?;
            Some((
                entry.file_name().to_string_lossy().to_string(),
                kind.is_dir(),
            ))
        })
        .collect();
    names.sort_by_key(|(name, folder)| (*folder, name.clone()));
    names.truncate(PER_FOLDER);
    names
}

pub fn files(root: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut waiting = std::collections::VecDeque::from([(String::new(), 1)]);
    let mut seen = 0;
    while let Some((relative, depth)) = waiting.pop_front() {
        let folder = if relative.is_empty() {
            root.to_path_buf()
        } else {
            root.join(&relative)
        };
        for (name, is_folder) in entries(&folder) {
            seen += 1;
            if seen > MOST_ENTRIES {
                return found;
            }
            let path = if relative.is_empty() {
                name.clone()
            } else {
                format!("{relative}/{name}")
            };
            if !is_folder {
                found.push(path);
            } else if depth < DEPTH && !SKIPPED.contains(&name.as_str()) {
                waiting.push_back((path, depth + 1));
            }
        }
    }
    found
}

pub fn fits(module: &Module, files: &[String]) -> bool {
    module
        .manifest
        .detect
        .iter()
        .any(|pattern| files.iter().any(|file| glob::matches(pattern, file)))
}

pub fn found<'a>(root: &Path, modules: &'a [Module]) -> Vec<&'a Module> {
    let files = files(root);
    modules
        .iter()
        .filter(|module| fits(module, &files))
        .collect()
}
