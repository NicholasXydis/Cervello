use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use cervello_core::models::Layout;

use super::manifest::{self, Module};
use super::record::Record;
use crate::install::user::{self, Changes};

pub struct Plan {
    pub changes: Changes,
    pub missing: Vec<String>,
}

pub fn rules_folder(layout: &Layout) -> PathBuf {
    layout.home.join(".claude").join("rules").join("cervello")
}

pub fn shared_rules(layout: &Layout) -> PathBuf {
    layout.agents().join("AGENTS.md")
}

fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path)
        .map_err(|error| format!("{}:1 cannot be read, {error}", path.display()))
}

fn global_rules(layout: &Layout, release: &Path) -> Result<String, String> {
    let mut text = read(&release.join("rules").join("hard.md"))?;
    text.push('\n');
    text.push_str(&read(&release.join("rules").join("working.md"))?);
    let owner = layout.preset().join("rules").join("owner.md");
    if let Ok(mine) = fs::read_to_string(owner)
        && !mine.trim().is_empty()
    {
        text.push_str("\n# Rules the owner set\n\n");
        text.push_str(mine.trim_end());
        text.push('\n');
    }
    Ok(text)
}

pub fn rule_file(module: &Module) -> Result<Option<String>, String> {
    let Some(sheet) = manifest::rule_sheet(module)? else {
        return Ok(None);
    };
    let mut text = String::from("---\npaths:\n");
    for pattern in &module.manifest.paths {
        text.push_str(&format!("  - \"{pattern}\"\n"));
    }
    text.push_str("---\n\n");
    text.push_str(sheet.trim_end());
    text.push('\n');
    Ok(Some(text))
}

fn wanted(
    layout: &Layout,
    release: &Path,
    record: &Record,
    modules: &[Module],
) -> Result<(BTreeMap<PathBuf, String>, Vec<String>), String> {
    let mut files = BTreeMap::new();
    let mut missing = Vec::new();
    files.insert(shared_rules(layout), global_rules(layout, release)?);
    for name in record.modules.keys() {
        let Some(module) = modules.iter().find(|module| &module.manifest.name == name) else {
            missing.push(name.clone());
            continue;
        };
        if let Some(text) = rule_file(module)? {
            files.insert(rules_folder(layout).join(format!("{name}.md")), text);
        }
    }
    Ok((files, missing))
}

fn ours(layout: &Layout) -> Result<Vec<PathBuf>, String> {
    let folder = rules_folder(layout);
    let shared = shared_rules(layout);
    Ok(user::owned_list(layout)?
        .files
        .into_iter()
        .map(|file| PathBuf::from(file.path))
        .filter(|path| path.parent() == Some(folder.as_path()) || path == &shared)
        .filter(|path| path.is_file())
        .collect())
}

pub fn plan(
    layout: &Layout,
    release: &Path,
    record: &Record,
    modules: &[Module],
) -> Result<Plan, String> {
    let (files, missing) = wanted(layout, release, record, modules)?;
    let mut changes = Changes::default();
    for (path, text) in &files {
        if fs::read(path).ok().as_deref() != Some(text.as_bytes()) {
            changes
                .writes
                .push((path.clone(), text.as_bytes().to_vec()));
        }
    }
    for path in ours(layout)? {
        if !files.contains_key(&path) {
            changes.removes.push(path);
        }
    }
    Ok(Plan { changes, missing })
}

pub fn apply(layout: &Layout, plan: &Plan, stamp: &str) -> Result<(), String> {
    if plan.changes.writes.is_empty() && plan.changes.removes.is_empty() {
        return Ok(());
    }
    user::apply(layout, &plan.changes, stamp).map(|_| ())
}

pub fn describe(layout: &Layout, plan: &Plan) -> String {
    let mut lines = Vec::new();
    let described = user::describe(&plan.changes, &layout.home);
    if !described.is_empty() {
        lines.push(described);
    }
    for name in &plan.missing {
        lines.push(format!(
            "{name} is on but no longer ships, so its rule sheet is left out. Run cervello remove {name} to take it off the list"
        ));
    }
    lines.join("\n")
}
