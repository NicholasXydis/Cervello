use std::fs;
use std::path::{Path, PathBuf};

use crate::models::Layout;

pub const FIELDS: [&str; 6] = ["name", "email", "phone", "address", "host", "path"];

fn collect(value: &toml::Value, found: &mut Vec<String>) {
    match value {
        toml::Value::Table(table) => {
            for (key, inner) in table {
                if let (true, Some(text)) = (FIELDS.contains(&key.as_str()), inner.as_str()) {
                    found.push(text.to_string());
                }
                collect(inner, found);
            }
        }
        toml::Value::Array(items) => items.iter().for_each(|item| collect(item, found)),
        _ => {}
    }
}

pub fn values(home: &Path, login: Option<String>, files: &[PathBuf]) -> Vec<String> {
    let mut found = vec![home.to_string_lossy().to_string()];
    found.extend(login);
    for file in files {
        if let Ok(table) =
            toml::from_str::<toml::Table>(&fs::read_to_string(file).unwrap_or_default())
        {
            collect(&toml::Value::Table(table), &mut found);
        }
    }
    found
        .into_iter()
        .map(|value| value.to_lowercase())
        .filter(|value| value.len() >= 4)
        .collect()
}

pub fn files(layout: &Layout) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = ["profile.toml", "registry.toml", "machines.toml"]
        .iter()
        .map(|name| layout.private().join(name))
        .collect();
    if let Ok(entries) = fs::read_dir(layout.preset()) {
        found.extend(entries.flatten().map(|entry| entry.path()));
    }
    found
}

pub fn login(home: &Path) -> Option<String> {
    home.file_name()
        .map(|name| name.to_string_lossy().to_string())
}
