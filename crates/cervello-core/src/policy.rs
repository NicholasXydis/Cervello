use std::collections::BTreeMap;
use std::path::Path;

use toml::Table;

use crate::errors::{CoreError, Result};
use crate::files;

pub const FILES: [&str; 8] = [
    "settings", "sites", "guard", "routing", "limits", "jobs", "facts", "tools",
];

#[derive(Debug, Clone, PartialEq)]
pub struct Policy {
    files: BTreeMap<String, Table>,
}

impl Policy {
    pub fn get(&self, name: &str) -> Option<&Table> {
        self.files.get(name)
    }
}

pub fn load(dir: &Path) -> Result<Policy> {
    let mut loaded = BTreeMap::new();
    for name in FILES {
        let path = dir.join(format!("{name}.toml"));
        if !path.exists() {
            return Err(CoreError::MissingPolicy(path));
        }
        loaded.insert(name.to_string(), files::read_toml::<Table>(&path)?);
    }
    Ok(Policy { files: loaded })
}
