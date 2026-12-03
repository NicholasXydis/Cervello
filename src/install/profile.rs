use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::release::files_under;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub vault: String,
    pub comments: String,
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
        write(&private.join(&path["starter/".len()..]), bytes)?;
    }
    Ok(())
}

fn server(private: &Path, host: &str) -> Result<(), String> {
    let path = private.join("registry.toml");
    let mut registry: toml::Table = fs::read_to_string(&path)
        .ok()
        .and_then(|text| toml::from_str(&text).ok())
        .unwrap_or_default();
    let mut table = toml::Table::new();
    table.insert("host".to_string(), toml::Value::String(host.to_string()));
    registry.insert("server".to_string(), toml::Value::Table(table));
    let text = toml::to_string(&registry).map_err(|error| error.to_string())?;
    write(&path, text.as_bytes())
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

pub fn setup(home: &Path, ask: &dyn Fn(&str, &str) -> String) -> Result<Config, String> {
    let base = home.join(".cervello");
    let config = base.join("config.toml");
    if let Ok(text) = fs::read_to_string(&config) {
        return toml::from_str(&text)
            .map_err(|error| format!("{}:1 is not valid TOML, {error}", config.display()));
    }
    let private = base.join("private");
    if !private.exists() {
        starter(&private)?;
    }
    let default_vault = home.join("Documents").join("Cervello");
    let vault_path = ask(
        "Path of your Obsidian vault",
        &default_vault.to_string_lossy(),
    );
    let host = ask("Server host for cervello server, leave empty for none", "");
    let comments = ask(
        "Default comment policy, none or allowed or required",
        "none",
    );
    let found = Config {
        vault: vault_path,
        comments,
    };
    let text = toml::to_string(&found).map_err(|error| error.to_string())?;
    write(&config, text.as_bytes())?;
    if !host.is_empty() {
        server(&private, &host)?;
    }
    vault(&expand_home(&found.vault, home))?;
    Ok(found)
}
