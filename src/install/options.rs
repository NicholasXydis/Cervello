use std::fs;
use std::path::{Path, PathBuf};

use cervello_core::models::Layout;
use cervello_core::options::{self, Declaration, Resolved, Source};
use toml::{Table, Value};

use super::release;

pub struct Asked<'a> {
    pub privileged: &'a dyn Fn(&str) -> Result<(), String>,
    pub say: &'a dyn Fn(&str),
    pub ask: &'a dyn Fn(&str, &str) -> String,
    pub cwd: &'a Path,
}

type Layers = Vec<(Source, Table)>;

const USAGE: &str = "Use cervello config, config explain <key>, config set <key> <value>, config reset <key>, with --machine to change only this machine";

fn shipped(name: &str) -> Result<String, String> {
    release::files_under(name)
        .find(|(path, _)| *path == name)
        .map(|(_, bytes)| String::from_utf8_lossy(bytes).to_string())
        .ok_or_else(|| format!("{name} is missing from this release, reinstall Cervello"))
}

pub fn declared() -> Result<Vec<Declaration>, String> {
    options::declarations(&shipped("policy/options.toml")?)
}

pub fn starter() -> Result<Table, String> {
    toml::from_str(&shipped("presets/starter.toml")?)
        .map_err(|error| format!("presets/starter.toml {error}"))
}

pub fn table(path: &Path) -> Result<Option<Table>, String> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("{}:1 cannot be read, {error}", path.display())),
    };
    let text = String::from_utf8(bytes).map_err(|_| {
        format!(
            "{}:1 is not valid text, fix it or move it away",
            path.display()
        )
    })?;
    toml::from_str(&text)
        .map(Some)
        .map_err(|error| format!("{}:1 is not valid TOML, {error}", path.display()))
}

pub fn save(path: &Path, table: &Table) -> Result<(), String> {
    let text = toml::to_string(table).map_err(|error| error.to_string())?;
    cervello_core::files::atomic_write(path, &text).map_err(|error| error.to_string())
}

pub fn machine(layout: &Layout) -> Result<Table, String> {
    Ok(table(&layout.config())?.unwrap_or_default())
}

pub fn on_starter(layout: &Layout) -> Result<bool, String> {
    Ok(machine(layout)?.get("preset").and_then(Value::as_str) == Some("starter"))
}

pub fn preset_file(layout: &Layout) -> PathBuf {
    layout.preset().join("preset.toml")
}

pub fn project_file(cwd: &Path, home: &Path) -> Option<PathBuf> {
    if !cwd.starts_with(home) {
        return None;
    }
    let mut here = Some(cwd);
    while let Some(folder) = here {
        if folder == home {
            return None;
        }
        let candidate = folder.join("cervello.toml");
        if candidate.is_file() {
            return Some(candidate);
        }
        if folder.join(".git").exists() {
            return None;
        }
        here = folder.parent();
    }
    None
}

pub fn layers(layout: &Layout, cwd: &Path, flags: Table) -> Result<(Layers, Vec<String>), String> {
    let mut notes = Vec::new();
    let preset = if on_starter(layout)? {
        starter()?
    } else {
        table(&preset_file(layout))?.unwrap_or_default()
    };
    let mut found = vec![
        (Source::Preset, preset),
        (Source::Machine, machine(layout)?),
    ];
    if let Some(path) = project_file(cwd, &layout.home) {
        match table(&path) {
            Ok(Some(project)) => found.push((Source::Project, project)),
            Ok(None) => {}
            Err(error) => notes.push(format!("{error}, so the project settings are skipped")),
        }
    }
    found.push((Source::Flag, flags));
    Ok((found, notes))
}

pub fn resolved(layout: &Layout, cwd: &Path, flags: Table) -> Result<Resolved, String> {
    let items = declared()?;
    let (found, mut notes) = layers(layout, cwd, flags)?;
    let mut result = options::resolve(&items, &found);
    notes.append(&mut result.notes);
    result.notes = notes;
    Ok(result)
}

pub fn owner_layers(layout: &Layout) -> Result<Layers, String> {
    let (found, _) = layers(layout, &layout.home, Table::new())?;
    Ok(found
        .into_iter()
        .filter(|(source, _)| matches!(source, Source::Preset | Source::Machine))
        .collect())
}

pub fn owner_resolved(layout: &Layout) -> Result<Resolved, String> {
    Ok(options::resolve(&declared()?, &owner_layers(layout)?))
}

fn list(layout: &Layout, cwd: &Path) -> Result<String, String> {
    let result = resolved(layout, cwd, Table::new())?;
    let width = result.values.keys().map(String::len).max().unwrap_or(0);
    let mut lines: Vec<String> = result
        .values
        .iter()
        .map(|(key, (value, source))| {
            format!(
                "{key:width$}  {}  ({})",
                options::shown(value),
                source.name()
            )
        })
        .collect();
    let preset = if on_starter(layout)? {
        "starter"
    } else {
        "mine"
    };
    lines.push(format!("Preset in use: {preset}"));
    lines.extend(result.notes);
    Ok(lines.join("\n"))
}

fn explain(layout: &Layout, cwd: &Path, key: &str) -> Result<String, String> {
    let items = declared()?;
    let item = options::find(&items, key).ok_or_else(|| unknown(key))?;
    let result = resolved(layout, cwd, Table::new())?;
    let (value, source) = &result.values[key];
    let mut lines = vec![
        format!("{key}: {}", item.explain),
        format!("Now {} ({})", options::shown(value), source.name()),
        format!("Default {}", options::shown(&item.default)),
    ];
    if !item.range.is_empty() {
        lines.push(format!(
            "Allowed {}",
            options::shown(&Value::Array(item.range.clone()))
        ));
    }
    if let Some(safer) = &item.safer {
        lines.push(format!(
            "The {safer} value is the safer one. A change the other way asks for your admin password"
        ));
    }
    Ok(lines.join("\n"))
}

fn unknown(key: &str) -> String {
    format!("{key} is not a setting Cervello knows. Run cervello config to see them all")
}

fn target(layout: &Layout, here: bool) -> Result<PathBuf, String> {
    if here || on_starter(layout)? {
        Ok(layout.config())
    } else {
        Ok(preset_file(layout))
    }
}

fn loosening(asked: &Asked, key: &str) -> Result<(), String> {
    (asked.say)(&format!(
        "This loosens {key}, so your admin password confirms it"
    ));
    (asked.privileged)("true").map_err(|error| format!("{key} did not change, {error}"))
}

fn set(
    layout: &Layout,
    asked: &Asked,
    key: &str,
    text: &str,
    here: bool,
) -> Result<String, String> {
    let items = declared()?;
    let item = options::find(&items, key).ok_or_else(|| unknown(key))?;
    let value = options::parse(item, text)?;
    let now = owner_resolved(layout)?;
    let banned = now
        .values
        .get("haiku")
        .and_then(|(found, _)| found.as_str())
        == Some("never");
    if item.model && banned && text.to_lowercase().contains("haiku") {
        return Err(format!(
            "haiku is never, so {key} cannot be a Haiku model. Change haiku first if you mean it"
        ));
    }
    let before = now.values[key].0.clone();
    if options::looser(item, &before, &value) {
        loosening(asked, key)?;
    }
    let path = target(layout, here)?;
    let mut saved = table(&path)?.unwrap_or_default();
    saved.insert(key.to_string(), value.clone());
    save(&path, &saved)?;
    Ok(format!(
        "{key} is now {} in {}",
        options::shown(&value),
        path.display()
    ))
}

fn reset(layout: &Layout, asked: &Asked, key: &str, here: bool) -> Result<String, String> {
    let items = declared()?;
    let item = options::find(&items, key).ok_or_else(|| unknown(key))?;
    let path = target(layout, here)?;
    let Some(mut saved) = table(&path)? else {
        return Ok(format!(
            "{key} was not set in {}, nothing changed",
            path.display()
        ));
    };
    if saved.remove(key).is_none() {
        return Ok(format!(
            "{key} was not set in {}, nothing changed",
            path.display()
        ));
    }
    let before = owner_resolved(layout)?.values[key].0.clone();
    let mut layered = owner_layers(layout)?;
    for (source, found) in &mut layered {
        let same = match source {
            Source::Machine => path == layout.config(),
            Source::Preset => path == preset_file(layout),
            _ => false,
        };
        if same {
            *found = saved.clone();
        }
    }
    let after = options::resolve(&items, &layered).values[key].0.clone();
    if options::looser(item, &before, &after) {
        loosening(asked, key)?;
    }
    save(&path, &saved)?;
    Ok(format!(
        "{key} is reset in {}, it is now {}",
        path.display(),
        options::shown(&after)
    ))
}

pub fn config(layout: &Layout, words: &[&str], asked: &Asked) -> Result<String, String> {
    let here = words.contains(&"--machine");
    let words: Vec<&str> = words
        .iter()
        .copied()
        .filter(|word| *word != "--machine")
        .collect();
    match words.as_slice() {
        [] | ["list"] if !here => list(layout, asked.cwd),
        ["explain", key] if !here => explain(layout, asked.cwd, key),
        ["set", key, value] => set(layout, asked, key, value, here),
        ["reset", key] => reset(layout, asked, key, here),
        _ => Err(USAGE.to_string()),
    }
}
