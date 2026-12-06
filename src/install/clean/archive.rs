use std::fs;
use std::path::{Path, PathBuf};

use cervello_core::models::Layout;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entry {
    pub group: String,
    pub path: String,
    pub stored: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Manifest {
    #[serde(default)]
    pub entry: Vec<Entry>,
}

pub fn root(layout: &Layout, machine: &str) -> PathBuf {
    layout.vault.join("Archive").join(machine)
}

pub fn new_folder(layout: &Layout, machine: &str, day: &str) -> PathBuf {
    let base = root(layout, machine);
    let mut folder = base.join(day);
    let mut round = 2;
    while folder.exists() {
        folder = base.join(format!("{day}-{round}"));
        round += 1;
    }
    folder
}

pub fn stored_name(layout: &Layout, path: &Path) -> PathBuf {
    match path.strip_prefix(&layout.home) {
        Ok(inside) => PathBuf::from("home").join(inside),
        Err(_) => PathBuf::from("outside").join(
            path.to_string_lossy()
                .trim_start_matches(['/', '\\'])
                .replace(':', ""),
        ),
    }
}

#[cfg(unix)]
fn copy_link(from: &Path, to: &Path) -> Result<(), String> {
    let target = fs::read_link(from)
        .map_err(|error| format!("{} cannot be read, {error}", from.display()))?;
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("{} cannot be made, {error}", parent.display()))?;
    }
    std::os::unix::fs::symlink(target, to)
        .map_err(|error| format!("{} cannot be made, {error}", to.display()))
}

#[cfg(not(unix))]
fn copy_link(from: &Path, _to: &Path) -> Result<(), String> {
    Err(format!(
        "{} is a link, which this system cannot archive yet",
        from.display()
    ))
}

pub fn copy_tree(from: &Path, to: &Path) -> Result<(), String> {
    let meta = fs::symlink_metadata(from)
        .map_err(|error| format!("{} cannot be read, {error}", from.display()))?;
    if meta.file_type().is_symlink() {
        return copy_link(from, to);
    }
    if meta.is_dir() {
        fs::create_dir_all(to)
            .map_err(|error| format!("{} cannot be made, {error}", to.display()))?;
        for entry in fs::read_dir(from)
            .map_err(|error| format!("{} cannot be read, {error}", from.display()))?
        {
            let entry = entry.map_err(|error| error.to_string())?;
            copy_tree(&entry.path(), &to.join(entry.file_name()))?;
        }
        return Ok(());
    }
    if !meta.is_file() {
        return Ok(());
    }
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("{} cannot be made, {error}", parent.display()))?;
    }
    fs::copy(from, to)
        .map(|_| ())
        .map_err(|error| format!("{} cannot be copied, {error}", from.display()))
}

pub fn write(folder: &Path, manifest: &Manifest) -> Result<(), String> {
    let text = toml::to_string(manifest).map_err(|error| error.to_string())?;
    cervello_core::files::atomic_write(&folder.join("manifest.toml"), &text)
        .map_err(|error| error.to_string())
}

pub fn read(folder: &Path) -> Result<Manifest, String> {
    cervello_core::files::read_toml(&folder.join("manifest.toml"))
        .map_err(|error| error.to_string())
}

pub fn dated(layout: &Layout, machine: &str) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = fs::read_dir(root(layout, machine))
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.join("manifest.toml").is_file())
        .collect();
    found.sort_by_key(|path| {
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_default();
        let (day, round) = match name.get(10..).and_then(|rest| rest.strip_prefix('-')) {
            Some(round) => (name[..10].to_string(), round.parse::<u32>().unwrap_or(0)),
            None => (name.clone(), 1),
        };
        (day, round)
    });
    found
}

pub fn trash(home: &Path) -> Result<PathBuf, String> {
    if cfg!(target_os = "macos") {
        Ok(home.join(".Trash"))
    } else if cfg!(target_os = "linux") {
        Ok(home
            .join(".local")
            .join("share")
            .join("Trash")
            .join("files"))
    } else {
        Err(
            "moving to the Trash is not built for this system yet, so choose archive or keep"
                .to_string(),
        )
    }
}

pub fn to_trash(layout: &Layout, bin: &Path, path: &Path) -> Result<PathBuf, String> {
    let target = bin.join(stored_name(layout, path));
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("{} cannot be made, {error}", parent.display()))?;
    }
    if fs::rename(path, &target).is_ok() {
        return Ok(target);
    }
    copy_tree(path, &target)?;
    let removed = if path.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    };
    removed.map_err(|error| {
        format!(
            "{} was copied to the Trash but cannot be removed, {error}",
            path.display()
        )
    })?;
    Ok(target)
}
