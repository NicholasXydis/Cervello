use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use cervello_core::files::file_hash;
use cervello_core::models::Layout;
use serde::{Deserialize, Serialize};

const MARKER: &str = ".cervello";

#[derive(Default)]
pub struct Changes {
    pub writes: Vec<(PathBuf, Vec<u8>)>,
    pub removes: Vec<PathBuf>,
}

pub struct Undo {
    steps: Vec<(PathBuf, Option<PathBuf>)>,
}

#[derive(Default, Serialize, Deserialize)]
struct Owned {
    files: Vec<OwnedFile>,
}

#[derive(Serialize, Deserialize)]
struct OwnedFile {
    path: String,
    sha256: String,
    backup: String,
}

fn files(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            found.extend(files(&path));
        } else {
            found.push(path);
        }
    }
    found
}

fn want(changes: &mut Changes, target: PathBuf, bytes: Vec<u8>) {
    if fs::read(&target).ok().as_ref() != Some(&bytes) {
        changes.writes.push((target, bytes));
    }
}

fn skills(changes: &mut Changes, claude: &Path, release: &Path) {
    let shipped: BTreeSet<String> = fs::read_dir(release.join("skills"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .map(|entry| entry.file_name().to_string_lossy().to_string())
        .collect();
    let stamp = release
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().to_string());
    for name in &shipped {
        let source = release.join("skills").join(name);
        let target = claude.join("skills").join(name);
        if target.exists() && !target.join(MARKER).exists() {
            continue;
        }
        let mut kept = BTreeSet::new();
        for file in files(&source) {
            let relative = file.strip_prefix(&source).unwrap_or(&file).to_path_buf();
            kept.insert(target.join(&relative));
            want(
                changes,
                target.join(&relative),
                fs::read(&file).unwrap_or_default(),
            );
        }
        kept.insert(target.join(MARKER));
        want(
            changes,
            target.join(MARKER),
            format!("{stamp}\n").into_bytes(),
        );
        changes.removes.extend(
            files(&target)
                .into_iter()
                .filter(|file| !kept.contains(file)),
        );
    }
    for entry in fs::read_dir(claude.join("skills"))
        .into_iter()
        .flatten()
        .flatten()
    {
        let name = entry.file_name().to_string_lossy().to_string();
        if !shipped.contains(&name) && entry.path().join(MARKER).exists() {
            changes.removes.extend(files(&entry.path()));
        }
    }
}

pub fn plan(layout: &Layout, release: &Path, import: &str) -> Changes {
    let claude = layout.home.join(".claude");
    let mut changes = Changes::default();
    let memory = claude.join("CLAUDE.md");
    let existing = fs::read_to_string(&memory).unwrap_or_default();
    if !existing.contains(".cervello/releases") {
        let joined = if existing.is_empty() {
            import.to_string()
        } else {
            format!("{import}\n{existing}")
        };
        changes.writes.push((memory, joined.into_bytes()));
    }
    skills(&mut changes, &claude, release);
    for agent in files(&release.join("agents")) {
        if let Some(name) = agent.file_name() {
            want(
                &mut changes,
                claude.join("agents").join(name),
                fs::read(&agent).unwrap_or_default(),
            );
        }
    }
    changes
}

pub fn describe(changes: &Changes, home: &Path) -> String {
    let shown = |path: &Path| format!("~/{}", path.strip_prefix(home).unwrap_or(path).display());
    let mut lines: Vec<String> = changes
        .writes
        .iter()
        .map(|(path, _)| format!("write {}", shown(path)))
        .collect();
    lines.extend(
        changes
            .removes
            .iter()
            .map(|path| format!("remove {}", shown(path))),
    );
    lines.join("\n")
}

fn backup(layout: &Layout, stamp: &str, target: &Path) -> Result<Option<PathBuf>, String> {
    if !target.exists() {
        return Ok(None);
    }
    let relative = target.strip_prefix(&layout.home).unwrap_or(target);
    let copy = layout.state().join("backups").join(stamp).join(relative);
    if let Some(parent) = copy.parent() {
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    fs::copy(target, &copy)
        .map_err(|error| format!("{}:1 cannot be backed up, {error}", target.display()))?;
    Ok(Some(copy))
}

fn record(layout: &Layout, target: &Path, backup: Option<&Path>) -> Result<(), String> {
    let path = layout.state().join("owned.json");
    let mut owned: Owned = fs::read_to_string(&path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    let key = target.to_string_lossy().to_string();
    owned.files.retain(|file| file.path != key);
    if target.exists() {
        owned.files.push(OwnedFile {
            path: key,
            sha256: file_hash(target).map_err(|error| error.to_string())?,
            backup: backup.map_or_else(String::new, |copy| copy.to_string_lossy().to_string()),
        });
    }
    let text = serde_json::to_string_pretty(&owned).map_err(|error| error.to_string())?;
    cervello_core::files::atomic_write(&path, &format!("{text}\n"))
        .map_err(|error| error.to_string())
}

pub fn apply(layout: &Layout, changes: &Changes, stamp: &str) -> Result<Undo, String> {
    let mut undo = Undo { steps: Vec::new() };
    let result = (|| {
        for (target, bytes) in &changes.writes {
            let saved = backup(layout, stamp, target)?;
            undo.steps.push((target.clone(), saved.clone()));
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent).map_err(|error| {
                    format!("{}:1 cannot be created, {error}", parent.display())
                })?;
            }
            fs::write(target, bytes)
                .map_err(|error| format!("{}:1 cannot be written, {error}", target.display()))?;
            record(layout, target, saved.as_deref())?;
        }
        for target in &changes.removes {
            let saved = backup(layout, stamp, target)?;
            undo.steps.push((target.clone(), saved.clone()));
            fs::remove_file(target).map_err(|error| error.to_string())?;
            record(layout, target, saved.as_deref())?;
        }
        Ok(())
    })();
    match result {
        Ok(()) => Ok(undo),
        Err(error) => {
            restore(&undo);
            Err(error)
        }
    }
}

pub fn restore(undo: &Undo) {
    for (target, saved) in undo.steps.iter().rev() {
        match saved {
            Some(copy) => {
                let _ = fs::copy(copy, target);
            }
            None => {
                let _ = fs::remove_file(target);
            }
        }
    }
}
