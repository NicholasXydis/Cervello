use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use cervello_core::models::Layout;

use super::repos::{self, AGENTS, CLASSES, COMMENTS, Entry, Registry};

pub struct Asked<'a> {
    pub ask: &'a dyn Fn(&str, &str) -> String,
    pub cwd: &'a Path,
    pub comments: String,
}

const USAGE: &str = "Use cervello repo list, repo add <path> --class <class>, repo set <name> with --class, --comments or --agents, or repo remove <name>";

fn flags(words: &[&str], allowed: &[&str]) -> Result<BTreeMap<String, String>, String> {
    let mut found = BTreeMap::new();
    let mut rest = words.iter();
    while let Some(flag) = rest.next() {
        if !allowed.contains(flag) {
            return Err(format!("{flag} is not a repo option. {USAGE}"));
        }
        let value = rest
            .next()
            .ok_or_else(|| format!("{flag} needs a value. {USAGE}"))?;
        found.insert(
            flag.trim_start_matches('-').to_string(),
            (*value).to_string(),
        );
    }
    Ok(found)
}

fn agreed(asked: &Asked, question: &str) -> bool {
    matches!(
        (asked.ask)(&format!("{question}, yes or no"), "no")
            .trim()
            .to_lowercase()
            .as_str(),
        "y" | "yes"
    )
}

fn apply(entry: &mut Entry, given: &BTreeMap<String, String>) -> Result<(), String> {
    if let Some(class) = given.get("class") {
        entry.class = repos::checked("class", class, &CLASSES)?;
    }
    if let Some(comments) = given.get("comments") {
        entry.comments = repos::checked("comment policy", comments, &COMMENTS)?;
    }
    if let Some(agents) = given.get("agents") {
        entry.agents = repos::agent_list(agents)?;
    }
    if let Some(ends) = given.get("ends") {
        entry.ends = Some(repos::date(ends)?);
    }
    if given.contains_key("ends") && entry.class != "hackathon" {
        return Err("--ends is only for a hackathon entry, add --class hackathon".to_string());
    }
    if entry.class == "hackathon" && entry.ends.is_none() {
        return Err("a hackathon entry needs its last day, add --ends 2026-12-31".to_string());
    }
    if entry.class != "hackathon" {
        entry.ends = None;
    }
    Ok(())
}

fn project_folder(layout: &Layout, given: &Path) -> Result<PathBuf, String> {
    let folder = std::fs::canonicalize(given)
        .map_err(|_| format!("{} is not a folder on this computer", given.display()))?;
    if !folder.is_dir() {
        return Err(format!("{} is not a folder", folder.display()));
    }
    let home = std::fs::canonicalize(&layout.home).unwrap_or_else(|_| layout.home.clone());
    if home.starts_with(&folder) {
        return Err(format!(
            "{} holds your whole home folder. Add each project folder on its own",
            folder.display()
        ));
    }
    if folder.starts_with(home.join(".cervello")) || folder.starts_with(home.join(".claude")) {
        return Err(format!(
            "{} belongs to Cervello or Claude Code and cannot be a project",
            folder.display()
        ));
    }
    Ok(folder)
}

fn add(
    layout: &Layout,
    registry: &mut Registry,
    words: &[&str],
    asked: &Asked,
) -> Result<String, String> {
    let (raw, rest) = words.split_first().ok_or(USAGE)?;
    let given = flags(rest, &["--class", "--comments", "--agents", "--ends"])?;
    if !given.contains_key("class") {
        return Err(format!(
            "repo add needs --class, one of {}",
            CLASSES.join(", ")
        ));
    }
    let folder = project_folder(layout, &asked.cwd.join(raw))?;
    if repos::listed(layout, registry, &folder) {
        return Err(format!(
            "{} is already listed. Change it with cervello repo set",
            folder.display()
        ));
    }
    let mut entry = Entry {
        path: folder.to_string_lossy().to_string(),
        class: String::new(),
        comments: asked.comments.clone(),
        agents: Vec::new(),
        ends: None,
    };
    apply(&mut entry, &given)?;
    let name = repos::name_for(registry, &folder);
    if !agreed(
        asked,
        &format!("Add {name} at {} as {}", entry.path, entry.class),
    ) {
        return Ok("Nothing changed".to_string());
    }
    registry.repos.insert(name.clone(), entry);
    Ok(format!(
        "Added {name}. New Claude Code sessions there use its class"
    ))
}

fn set(registry: &mut Registry, words: &[&str], asked: &Asked) -> Result<String, String> {
    let (name, rest) = words.split_first().ok_or(USAGE)?;
    let given = flags(rest, &["--class", "--comments", "--agents", "--ends"])?;
    if given.is_empty() {
        return Err(format!(
            "repo set needs --class, --comments or --agents. Agents are {}",
            AGENTS.join(", ")
        ));
    }
    let mut entry = registry.repos.get(*name).cloned().ok_or_else(|| {
        format!("no repository is named {name}. See them with cervello repo list")
    })?;
    apply(&mut entry, &given)?;
    let changes: Vec<String> = given
        .iter()
        .map(|(key, value)| format!("{key} {value}"))
        .collect();
    if !agreed(asked, &format!("Set {name} to {}", changes.join(", "))) {
        return Ok("Nothing changed".to_string());
    }
    registry.repos.insert((*name).to_string(), entry);
    Ok(format!("Changed {name}"))
}

fn remove(registry: &mut Registry, words: &[&str], asked: &Asked) -> Result<String, String> {
    let [name] = words else {
        return Err(USAGE.to_string());
    };
    if !registry.repos.contains_key(*name) {
        return Err(format!(
            "no repository is named {name}. See them with cervello repo list"
        ));
    }
    if !agreed(
        asked,
        &format!("Remove {name}, so its folder counts as unknown again"),
    ) {
        return Ok("Nothing changed".to_string());
    }
    registry.repos.remove(*name);
    Ok(format!("Removed {name}"))
}

pub fn run(layout: &Layout, words: &[&str], asked: &Asked) -> Result<String, String> {
    let mut registry = repos::load(layout)?;
    let before = toml::to_string(&registry).map_err(|error| error.to_string())?;
    let said = match words {
        ["list"] => return Ok(repos::show(&registry)),
        ["add", rest @ ..] => add(layout, &mut registry, rest, asked)?,
        ["set", rest @ ..] => set(&mut registry, rest, asked)?,
        ["remove", rest @ ..] => remove(&mut registry, rest, asked)?,
        _ => return Err(USAGE.to_string()),
    };
    if toml::to_string(&registry).map_err(|error| error.to_string())? != before {
        repos::save(layout, &registry)?;
    }
    Ok(said)
}
