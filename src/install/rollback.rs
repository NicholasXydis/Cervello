use std::fs;
use std::path::{Path, PathBuf};

use cervello_core::models::Layout;

use super::{release, scripts, user};

fn name(path: &Path) -> String {
    path.file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().to_string())
}

fn version(folder: &Path) -> String {
    fs::read_to_string(folder.join("version"))
        .unwrap_or_default()
        .trim()
        .to_string()
}

fn protected_layer(
    layout: &Layout,
    id: &str,
    privileged: &dyn Fn(&str) -> Result<(), String>,
) -> Result<String, String> {
    if version(&layout.managed.join("cervello")) == id {
        return Ok("The protected layer already matches that release".to_string());
    }
    if version(&layout.managed.join("cervello.prev")) != id {
        return Ok(format!(
            "The protected layer of release {id} is not kept. Run cervello init from that release to restore it"
        ));
    }
    privileged(&scripts::rollback_script(&layout.managed))?;
    Ok("The protected layer moved back too".to_string())
}

pub struct Asked<'a> {
    pub privileged: &'a dyn Fn(&str) -> Result<(), String>,
    pub say: &'a dyn Fn(&str),
    pub ask: &'a dyn Fn(&str, &str) -> String,
}

fn kept(layout: &Layout, target: &Path) -> bool {
    let releases = fs::canonicalize(layout.releases()).ok();
    let found = fs::canonicalize(target).ok();
    match (releases, found) {
        (Some(releases), Some(found)) => {
            found.parent() == Some(releases.as_path())
                && found.join("bin").join("cervello").is_file()
        }
        _ => false,
    }
}

fn confirmed(asked: &Asked, from: &str, to: &str) -> bool {
    let question = format!("Roll back from release {from} to release {to}, yes or no");
    let yes = matches!(
        (asked.ask)(&question, "no").trim().to_lowercase().as_str(),
        "y" | "yes"
    );
    if !yes {
        (asked.say)("Nothing changed");
    }
    yes
}

pub fn run(layout: &Layout, protected_too: bool, asked: &Asked) -> Result<u8, String> {
    super::lock::exclusive(&layout.home, || locked(layout, protected_too, asked))
}

fn locked(layout: &Layout, protected_too: bool, asked: &Asked) -> Result<u8, String> {
    let record = layout.releases().join("previous");
    let Ok(text) = fs::read_to_string(&record) else {
        (asked.say)("There is no previous release to roll back to");
        return Ok(1);
    };
    let target = PathBuf::from(text.trim());
    let current = release::live(layout)
        .ok_or_else(|| "there is no current release to roll back from".to_string())?;
    let id = name(&target);
    if !kept(layout, &target) {
        (asked.say)(&format!(
            "The previous release {id} is no longer on this computer. Nothing changed"
        ));
        return Ok(1);
    }
    let import = format!("@{}/rules/working.md\n", layout.current().display());
    let changes = user::plan(layout, &target, &import);
    if !changes.writes.is_empty() || !changes.removes.is_empty() {
        (asked.say)(&format!(
            "Your Claude Code setup goes back to release {id}\n{}",
            user::describe(&changes, &layout.home)
        ));
    }
    if !confirmed(asked, &name(&current), &id) {
        return Ok(1);
    }
    let undo = user::apply(layout, &changes, &format!("rollback-{id}"))?;
    if let Err(error) = release::switch(&layout.current(), &target) {
        user::restore(&undo);
        return Err(error);
    }
    if protected_too {
        match protected_layer(layout, &id, asked.privileged) {
            Ok(text) => (asked.say)(&text),
            Err(error) => {
                let _ = release::switch(&layout.current(), &current);
                user::restore(&undo);
                return Err(format!(
                    "{error}. The release and your Claude Code setup were put back. The protected files may have moved part way, so run cervello doctor"
                ));
            }
        }
    }
    fs::write(&record, current.to_string_lossy().as_bytes()).map_err(|error| error.to_string())?;
    (asked.say)(&format!("The current release is now {id}"));
    Ok(0)
}
