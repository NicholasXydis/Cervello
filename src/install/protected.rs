use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use cervello_core::files::file_hash;
use serde::Serialize;

use super::{diff, tools};

const POLICY: [&str; 5] = [
    "settings.toml",
    "sites.toml",
    "sites-stacks.toml",
    "sites-languages.toml",
    "guard.toml",
];
pub const TOP: [&str; 2] = ["managed-settings.json", "CLAUDE.md"];

pub struct Sources<'a> {
    pub guard: &'a Path,
    pub policy: &'a Path,
    pub scanner: &'a Path,
    pub agents: &'a Path,
}

pub const PLUGIN_FOLDER: &str = "marketplace/plugins/cervello";

#[derive(Serialize)]
struct InstallFile<'a> {
    home: &'a str,
    vault: &'a str,
    release: &'a str,
}

fn walk(root: &Path, relative: &str, found: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(root.join(relative)) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let path = if relative.is_empty() {
            name
        } else {
            format!("{relative}/{name}")
        };
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            walk(root, &path, found);
        } else if path != "hashes.json" {
            found.push(path);
        }
    }
}

pub fn hashed(root: &Path) -> Result<BTreeMap<String, String>, String> {
    let mut names = Vec::new();
    walk(root, "", &mut names);
    names.extend(TOP.iter().map(|name| format!("../{name}")));
    names
        .into_iter()
        .filter(|name| root.join(name).exists())
        .map(|name| {
            file_hash(&root.join(&name))
                .map(|digest| (name, digest))
                .map_err(|error| error.to_string())
        })
        .collect()
}

fn write(path: &Path, text: &str) -> Result<(), String> {
    fs::write(path, text)
        .map_err(|error| format!("{}:1 cannot be written, {error}", path.display()))
}

fn copy(from: &Path, to: &Path) -> Result<(), String> {
    fs::copy(from, to)
        .map(|_| ())
        .map_err(|error| format!("{}:1 cannot be copied, {error}", from.display()))
}

fn plugin(root: &Path, sources: &Sources, rendered: &BTreeMap<&str, String>) -> Result<(), String> {
    let marketplace = root.join("marketplace");
    let plugin = root.join(PLUGIN_FOLDER);
    for folder in [
        marketplace.join(".claude-plugin"),
        plugin.join(".claude-plugin"),
        plugin.join("hooks"),
        plugin.join("agents"),
    ] {
        fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    }
    write(
        &marketplace.join(".claude-plugin").join("marketplace.json"),
        &rendered["marketplace.json"],
    )?;
    write(
        &plugin.join(".claude-plugin").join("plugin.json"),
        &rendered["plugin.json"],
    )?;
    write(
        &plugin.join("hooks").join("hooks.json"),
        &rendered["plugin-hooks.json"],
    )?;
    for entry in fs::read_dir(sources.agents)
        .map_err(|error| error.to_string())?
        .flatten()
    {
        let path = entry.path();
        if path.extension().is_some_and(|ext| ext == "md") {
            copy(&path, &plugin.join("agents").join(entry.file_name()))?;
        }
    }
    Ok(())
}

pub fn stage(
    staging: &Path,
    sources: &Sources,
    install: (&str, &str, &str),
    rendered: &BTreeMap<&str, String>,
) -> Result<PathBuf, String> {
    let tree = staging.join("protected");
    let _ = fs::remove_dir_all(&tree);
    let root = tree.join("cervello");
    fs::create_dir_all(root.join("policy")).map_err(|error| error.to_string())?;
    fs::create_dir_all(root.join("bin")).map_err(|error| error.to_string())?;
    for name in POLICY {
        copy(&sources.policy.join(name), &root.join("policy").join(name))?;
    }
    copy(
        sources.scanner,
        &root.join("bin").join(cervello_core::files::SCANNER),
    )?;
    copy(sources.guard, &root.join("bin").join("cervello-guard"))?;
    tools::executable(&root.join("bin").join(cervello_core::files::SCANNER))?;
    tools::executable(&root.join("bin").join("cervello-guard"))?;
    let (home, vault, release) = install;
    let record = toml::to_string(&InstallFile {
        home,
        vault,
        release,
    })
    .map_err(|error| error.to_string())?;
    write(&root.join("install.toml"), &record)?;
    write(&root.join("version"), &format!("{release}\n"))?;
    for name in TOP {
        write(&tree.join(name), &rendered[name])?;
    }
    plugin(&root, sources, rendered)?;
    let hashes =
        serde_json::to_string_pretty(&hashed(&root)?).map_err(|error| error.to_string())?;
    write(&root.join("hashes.json"), &format!("{hashes}\n"))?;
    Ok(tree)
}

fn text_names(tree: &Path) -> Vec<String> {
    let mut names: Vec<String> = TOP.iter().map(|name| name.to_string()).collect();
    names.push("cervello/install.toml".to_string());
    names.push("cervello/version".to_string());
    names.extend(POLICY.iter().map(|name| format!("cervello/policy/{name}")));
    let mut plugin = Vec::new();
    walk(&tree.join("cervello"), "marketplace", &mut plugin);
    names.extend(plugin.into_iter().map(|name| format!("cervello/{name}")));
    names.retain(|name| tree.join(name).exists());
    names
}

fn hashes(folder: &Path) -> BTreeMap<String, String> {
    fs::read_to_string(folder.join("cervello").join("hashes.json"))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

pub fn changes(tree: &Path, managed: &Path) -> Vec<String> {
    let mut found = Vec::new();
    for name in text_names(tree) {
        let before = fs::read_to_string(managed.join(&name)).unwrap_or_default();
        let after = fs::read_to_string(tree.join(&name)).unwrap_or_default();
        found.extend(diff::lines(&before, &after, &name));
    }
    let after = hashes(tree);
    let installed = managed.join("cervello");
    let before: BTreeMap<String, String> = after
        .keys()
        .filter_map(|name| {
            file_hash(&installed.join(name))
                .ok()
                .map(|digest| (name.clone(), digest))
        })
        .collect();
    let names: std::collections::BTreeSet<&String> = before.keys().chain(after.keys()).collect();
    for name in names {
        let text = name.starts_with("policy/")
            || name.starts_with("marketplace/")
            || name.starts_with("../")
            || name == "install.toml"
            || name == "version";
        if !text && before.get(name) != after.get(name) {
            found.push(format!("binary file cervello/{name} changed"));
        }
    }
    found
}
