use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use serde::de::DeserializeOwned;
use sha2::{Digest, Sha256};

use crate::errors::{CoreError, Result};
use crate::platform;

const SKIP: [&str; 5] = [".git", "node_modules", ".venv", "__pycache__", ".cache"];
static TEMPORARY: AtomicU64 = AtomicU64::new(0);

pub const SCANNER: &str = if cfg!(windows) {
    "betterleaks.exe"
} else {
    "betterleaks"
};

pub fn read_text(path: &Path) -> Result<String> {
    fs::read_to_string(path).map_err(|source| CoreError::Read {
        path: path.to_path_buf(),
        source,
    })
}

pub fn read_toml<T: DeserializeOwned>(path: &Path) -> Result<T> {
    let text = read_text(path)?;
    toml::from_str(&text).map_err(|error| CoreError::Toml {
        path: path.to_path_buf(),
        message: error.message().to_string(),
    })
}

pub fn atomic_write(path: &Path, text: &str) -> Result<()> {
    let failed = |source| CoreError::Write {
        path: path.to_path_buf(),
        source,
    };
    let parent = path.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(parent).map_err(failed)?;
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let number = TEMPORARY.fetch_add(1, Ordering::Relaxed);
    let temporary = parent.join(format!(".{name}.{}.{number}.tmp", std::process::id()));
    let written = write_synced(&temporary, text).and_then(|()| fs::rename(&temporary, path));
    if let Err(source) = written {
        let _ = fs::remove_file(&temporary);
        return Err(failed(source));
    }
    platform::sync_dir(parent).map_err(failed)
}

fn write_synced(path: &Path, text: &str) -> std::io::Result<()> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()
}

fn refuse_link(path: &Path) -> std::io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_symlink() => Err(std::io::Error::other(
            "it is a link, which Cervello never writes through",
        )),
        _ => Ok(()),
    }
}

pub fn with_lock<T>(lock: &Path, work: impl FnOnce() -> Result<T>) -> Result<T> {
    let failed = |source| CoreError::Write {
        path: lock.to_path_buf(),
        source,
    };
    if let Some(parent) = lock.parent() {
        fs::create_dir_all(parent).map_err(failed)?;
    }
    refuse_link(lock).map_err(failed)?;
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(lock)
        .map_err(failed)?;
    file.lock().map_err(failed)?;
    let result = work();
    let _ = file.unlock();
    result
}

pub fn append_line(path: &Path, line: &str) -> Result<()> {
    let name = path
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().to_string());
    let lock = path.with_file_name(format!(".{name}.lock"));
    with_lock(&lock, || {
        let failed = |source| CoreError::Write {
            path: path.to_path_buf(),
            source,
        };
        refuse_link(path).map_err(failed)?;
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .map_err(failed)?;
        file.write_all(format!("{line}\n").as_bytes())
            .map_err(failed)?;
        file.sync_all().map_err(failed)
    })
}

pub fn file_hash(path: &Path) -> Result<String> {
    let bytes = fs::read(path).map_err(|source| CoreError::Read {
        path: path.to_path_buf(),
        source,
    })?;
    Ok(hex(&Sha256::digest(&bytes)))
}

pub fn tree_hash(files: &[PathBuf], root: &Path) -> Result<String> {
    let mut sorted = files.to_vec();
    sorted.sort();
    let mut digest = Sha256::new();
    for path in &sorted {
        digest.update(relative_name(path, root).as_bytes());
        digest.update([0u8]);
        let bytes = fs::read(path).map_err(|source| CoreError::Read {
            path: path.clone(),
            source,
        })?;
        digest.update(Sha256::digest(&bytes));
    }
    Ok(hex(&digest.finalize()))
}

fn relative_name(path: &Path, root: &Path) -> String {
    let relative = path.strip_prefix(root).unwrap_or(path);
    relative
        .components()
        .map(|part| part.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub fn project_files(root: &Path) -> Result<Vec<PathBuf>> {
    if root.join(".git").exists() {
        return git_files(root);
    }
    let mut found = Vec::new();
    walk(root, &mut found).map_err(|source| CoreError::Read {
        path: root.to_path_buf(),
        source,
    })?;
    Ok(found)
}

fn git_files(root: &Path) -> Result<Vec<PathBuf>> {
    let failed = |message: String| CoreError::Git {
        path: root.to_path_buf(),
        message,
    };
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args([
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ])
        .output()
        .map_err(|error| failed(error.to_string()))?;
    if !output.status.success() {
        return Err(failed(
            String::from_utf8_lossy(&output.stderr).trim().to_string(),
        ));
    }
    let listed = String::from_utf8_lossy(&output.stdout);
    Ok(listed
        .split('\0')
        .filter(|name| !name.is_empty())
        .map(|name| root.join(name))
        .filter(|path| path.is_file())
        .collect())
}

fn walk(folder: &Path, found: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let name = entry.file_name();
        if SKIP.iter().any(|skip| name == *skip) {
            continue;
        }
        let kind = entry.file_type()?;
        if kind.is_dir() {
            walk(&entry.path(), found)?;
        } else if entry.path().is_file() {
            found.push(entry.path());
        }
    }
    Ok(())
}
