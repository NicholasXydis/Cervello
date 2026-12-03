use std::fs;
use std::path::{Path, PathBuf};

use cervello_core::models::Layout;

use super::{protected, release, user};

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
    privileged(&protected::rollback_script(&layout.managed))?;
    Ok("The protected layer moved back too".to_string())
}

pub fn run(
    layout: &Layout,
    protected_too: bool,
    privileged: &dyn Fn(&str) -> Result<(), String>,
    say: &dyn Fn(&str),
) -> Result<u8, String> {
    let record = layout.releases().join("previous");
    let Ok(text) = fs::read_to_string(&record) else {
        say("There is no previous release to roll back to");
        return Ok(1);
    };
    let target = PathBuf::from(text.trim());
    let current = release::live(layout)
        .ok_or_else(|| "there is no current release to roll back from".to_string())?;
    let id = name(&target);
    let import = format!("@{}/rules/working.md\n", layout.current().display());
    let changes = user::plan(layout, &target, &import);
    if !changes.writes.is_empty() || !changes.removes.is_empty() {
        say(&format!(
            "Your Claude Code setup goes back to release {id}\n{}",
            user::describe(&changes, &layout.home)
        ));
    }
    let undo = user::apply(layout, &changes, &format!("rollback-{id}"))?;
    if let Err(error) = release::switch(&layout.current(), &target) {
        user::restore(&undo);
        return Err(error);
    }
    fs::write(&record, current.to_string_lossy().as_bytes()).map_err(|error| error.to_string())?;
    if protected_too {
        say(&protected_layer(layout, &id, privileged)?);
    }
    say(&format!("The current release is now {id}"));
    Ok(0)
}
