use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use super::manifest::{MANIFEST, Module, read};

fn folders(root: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.join(MANIFEST).is_file())
        .collect();
    found.sort();
    found
}

#[derive(Debug, Default)]
pub struct Gathered {
    pub modules: Vec<Module>,
    pub broken: BTreeMap<String, String>,
}

pub fn gather(release: &Path, preset: &Path) -> Gathered {
    let mut found: BTreeMap<String, Module> = BTreeMap::new();
    let mut broken = BTreeMap::new();
    for (root, from_preset) in [(release, false), (preset, true)] {
        for folder in folders(&root.join("stacks")) {
            let name = folder
                .file_name()
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_default();
            match read(&folder, from_preset) {
                Ok(module) => {
                    broken.remove(&name);
                    found.insert(module.manifest.name.clone(), module);
                }
                Err(error) => {
                    found.remove(&name);
                    broken.insert(name, error);
                }
            }
        }
    }
    Gathered {
        modules: found.into_values().collect(),
        broken,
    }
}

pub fn available(release: &Path, preset: &Path) -> Result<Vec<Module>, String> {
    let gathered = gather(release, preset);
    match gathered.broken.into_values().next() {
        Some(error) => Err(error),
        None => Ok(gathered.modules),
    }
}
