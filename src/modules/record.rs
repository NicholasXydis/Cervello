use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use cervello_core::models::Layout;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Record {
    #[serde(default)]
    pub modules: BTreeMap<String, Entry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub version: String,
    pub kind: String,
    pub source: String,
}

pub fn path(layout: &Layout) -> PathBuf {
    layout.preset().join("modules.toml")
}

pub fn previous(layout: &Layout) -> PathBuf {
    layout.preset().join("modules.toml.old")
}

pub fn read_from(path: &std::path::Path) -> Result<Record, String> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Record::default());
        }
        Err(error) => return Err(format!("{}:1 cannot be read, {error}", path.display())),
    };
    let record: Record = toml::from_str(&text).map_err(|error| {
        format!(
            "{}:1 is damaged, {error}. Nothing changed. Fix the file or move it away to start a new list",
            path.display()
        )
    })?;
    for name in record.modules.keys() {
        if !super::manifest::plain_name(name) {
            return Err(format!(
                "{}:1 names {name:?}, which is not a plain module name",
                path.display()
            ));
        }
    }
    Ok(record)
}

pub fn read(layout: &Layout) -> Result<Record, String> {
    read_from(&path(layout))
}

pub fn write(layout: &Layout, record: &Record) -> Result<(), String> {
    let target = path(layout);
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("{}:1 cannot be made, {error}", parent.display()))?;
    }
    let text = toml::to_string(record).map_err(|error| error.to_string())?;
    cervello_core::files::atomic_write(&target, &text)
        .map_err(|error| format!("{}:1 cannot be written, {error}", target.display()))
}

pub fn keep_previous(layout: &Layout) -> Result<(), String> {
    let now = path(layout);
    let old = previous(layout);
    match fs::read_to_string(&now) {
        Ok(text) => cervello_core::files::atomic_write(&old, &text)
            .map_err(|error| format!("{}:1 cannot be written, {error}", old.display())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            let _ = fs::remove_file(&old);
            cervello_core::files::atomic_write(&old, "").map_err(|error| error.to_string())
        }
        Err(error) => Err(format!("{}:1 cannot be read, {error}", now.display())),
    }
}
