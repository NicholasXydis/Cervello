use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::release::files_under;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub vault: String,
    #[serde(default)]
    pub machine: String,
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    fs::write(path, bytes)
        .map_err(|error| format!("{}:1 cannot be written, {error}", path.display()))
}

pub fn expand_home(path: &str, home: &Path) -> PathBuf {
    match path.strip_prefix("~/") {
        Some(rest) => home.join(rest),
        None => PathBuf::from(path),
    }
}

fn starter(private: &Path) -> Result<(), String> {
    for (path, bytes) in
        files_under("starter/").filter(|(path, _)| !path.starts_with("starter/vault/"))
    {
        let target = private.join(&path["starter/".len()..]);
        if !target.exists() {
            write(&target, bytes)?;
        }
    }
    Ok(())
}

pub fn checked_vault(answer: &str, home: &Path) -> Result<PathBuf, String> {
    let trimmed = answer.trim();
    let expanded = if trimmed == "~" {
        home.to_path_buf()
    } else {
        expand_home(trimmed, home)
    };
    let refuse = |why: &str| {
        Err(format!(
            "the vault {trimmed} {why}. Choose a folder of its own, such as ~/Documents/Cervello"
        ))
    };
    if trimmed.is_empty() || !expanded.is_absolute() {
        return refuse("is not a full path");
    }
    if trimmed.contains(['*', '?', '[', ']', '{', '}']) {
        return refuse("holds a character such as * or [ that settings read as a pattern");
    }
    if home.starts_with(&expanded) {
        return refuse("would hold your whole home folder");
    }
    for inside in [".cervello", ".claude", ".ssh"] {
        if expanded.starts_with(home.join(inside)) {
            return refuse("is inside a folder agents may not write");
        }
    }
    Ok(expanded)
}

pub fn vault(path: &Path) -> Result<(), String> {
    if path.exists() {
        return Ok(());
    }
    for (file, bytes) in files_under("starter/vault/") {
        write(&path.join(&file["starter/vault/".len()..]), bytes)?;
    }
    Ok(())
}

pub fn setup(
    home: &Path,
    ask: &dyn Fn(&str, &str) -> String,
    machine: &str,
) -> Result<Config, String> {
    let base = home.join(".cervello");
    let config = base.join("config.toml");
    let existing = match fs::read(&config) {
        Ok(bytes) => Some(String::from_utf8(bytes).map_err(|_| {
            format!(
                "{}:1 is not valid text, so nothing changed. Fix it or move it away",
                config.display()
            )
        })?),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(format!("{}:1 cannot be read, {error}", config.display())),
    };
    if let Some(text) = existing {
        let found: Config = toml::from_str(&text)
            .map_err(|error| format!("{}:1 is not valid TOML, {error}", config.display()))?;
        vault(&expand_home(&found.vault, home))?;
        return Ok(found);
    }
    starter(&base.join("private"))?;
    let default_vault = home.join("Documents").join("Cervello");
    let answer = ask(
        "Path of your Obsidian vault",
        &default_vault.to_string_lossy(),
    );
    let vault_path = checked_vault(&answer, home)?;
    let machine = ask(
        "A short plain name for this computer, such as laptop",
        machine,
    );
    let found = Config {
        vault: vault_path.to_string_lossy().to_string(),
        machine: machine.trim().to_string(),
    };
    vault(&vault_path)?;
    let text = toml::to_string(&found).map_err(|error| error.to_string())?;
    write(&config, text.as_bytes())?;
    Ok(found)
}

pub fn folders(layout: &cervello_core::models::Layout) -> Result<(), String> {
    for folder in [
        layout.state(),
        layout.base().join("tools"),
        layout.secrets(),
    ] {
        fs::create_dir_all(&folder)
            .map_err(|error| format!("{} cannot be made, {error}", folder.display()))?;
    }
    private_mode(&layout.secrets())
}

#[cfg(unix)]
fn private_mode(path: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o700)).map_err(|error| error.to_string())
}

#[cfg(not(unix))]
fn private_mode(_path: &Path) -> Result<(), String> {
    Ok(())
}
