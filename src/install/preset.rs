use std::fs;
use std::path::Path;

use toml::{Table, Value};

const FILES: [&str; 6] = [
    "preset.toml",
    "modules.toml",
    "connectors.toml",
    "machines.toml",
    "fresh-start.toml",
    "dotfiles.toml",
];
const FOLDERS: [&str; 4] = ["rules", "stacks", "skills", "templates"];

fn key(name: &str, value: &Value) -> Result<(), String> {
    let items = super::options::declared()?;
    let item = cervello_core::options::find(&items, name)
        .ok_or_else(|| format!("{name} is not a preset key Cervello knows"))?;
    cervello_core::options::check(item, value)
}

pub fn check(path: &Path) -> Result<Table, String> {
    let text = fs::read_to_string(path)
        .map_err(|error| format!("{}:1 cannot be read, {error}", path.display()))?;
    let table: Table = toml::from_str(&text)
        .map_err(|error| format!("{}:1 is not valid TOML, {error}", path.display()))?;
    for (name, value) in &table {
        key(name, value).map_err(|error| format!("{}:1 {error}", path.display()))?;
    }
    Ok(table)
}

fn copy_tree(from: &Path, to: &Path) -> Result<(), String> {
    let meta = fs::symlink_metadata(from)
        .map_err(|error| format!("{} cannot be read, {error}", from.display()))?;
    if meta.file_type().is_symlink() {
        return Err(format!(
            "{} is a link, copy the real file into the preset instead",
            from.display()
        ));
    }
    if meta.is_dir() {
        fs::create_dir_all(to).map_err(|error| error.to_string())?;
        for entry in fs::read_dir(from)
            .map_err(|error| format!("{} cannot be read, {error}", from.display()))?
        {
            let entry =
                entry.map_err(|error| format!("{} cannot be read, {error}", from.display()))?;
            copy_tree(&entry.path(), &to.join(entry.file_name()))?;
        }
        return Ok(());
    }
    fs::copy(from, to)
        .map(|_| ())
        .map_err(|error| format!("{} cannot be copied, {error}", from.display()))
}

pub fn adopt(folder: &Path, target: &Path) -> Result<Table, String> {
    let table = check(&folder.join("preset.toml"))?;
    let same = match (fs::canonicalize(folder), fs::canonicalize(target)) {
        (Ok(from), Ok(to)) => from == to || from.starts_with(&to) || to.starts_with(&from),
        _ => false,
    };
    if same {
        return Err(format!(
            "{} is Cervello's own copy of your preset. Give the folder you keep your preset in",
            folder.display()
        ));
    }
    let parent = target.parent().ok_or("the preset folder has no parent")?;
    let fresh = parent.join(".preset.new");
    let _ = fs::remove_dir_all(&fresh);
    fs::create_dir_all(&fresh).map_err(|error| error.to_string())?;
    for name in FILES.iter().chain(FOLDERS.iter()) {
        let from = folder.join(name);
        if fs::symlink_metadata(&from).is_ok()
            && let Err(error) = copy_tree(&from, &fresh.join(name))
        {
            let _ = fs::remove_dir_all(&fresh);
            return Err(error);
        }
    }
    keep_rules(target, &fresh)?;
    let old = parent.join(".preset.old");
    let _ = fs::remove_dir_all(&old);
    if target.exists() {
        fs::rename(target, &old).map_err(|error| error.to_string())?;
    }
    fs::rename(&fresh, target).map_err(|error| error.to_string())?;
    Ok(table)
}

fn keep_rules(target: &Path, fresh: &Path) -> Result<(), String> {
    let earlier = fs::read_to_string(target.join("rules").join("owner.md")).unwrap_or_default();
    if earlier.trim().is_empty() {
        return Ok(());
    }
    let path = fresh.join("rules").join("owner.md");
    let mut text = fs::read_to_string(&path).unwrap_or_default();
    let missing: Vec<&str> = earlier
        .lines()
        .filter(|line| !line.trim().is_empty() && !text.lines().any(|have| have == *line))
        .collect();
    if missing.is_empty() {
        return Ok(());
    }
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    for line in missing {
        text.push_str(line);
        text.push('\n');
    }
    fs::create_dir_all(fresh.join("rules")).map_err(|error| error.to_string())?;
    fs::write(&path, text).map_err(|error| format!("{} cannot be written, {error}", path.display()))
}

pub fn write(target: &Path, table: &Table) -> Result<(), String> {
    let text = toml::to_string(table).map_err(|error| error.to_string())?;
    cervello_core::files::atomic_write(&target.join("preset.toml"), &text)
        .map_err(|error| error.to_string())
}
