use std::fs;
use std::path::{Path, PathBuf};

use cervello_core::models::Layout;

use super::generate::quoted;
use super::user::OwnedFile;

pub struct Asked<'a> {
    pub privileged: &'a dyn Fn(&str) -> Result<(), String>,
    pub say: &'a dyn Fn(&str),
    pub ask: &'a dyn Fn(&str, &str) -> String,
}

const FLOOR: [&str; 11] = [
    "managed-settings.json",
    "managed-settings.json.prev",
    "managed-settings.json.swap",
    "CLAUDE.md",
    "CLAUDE.md.prev",
    "CLAUDE.md.swap",
    "cervello",
    "cervello.prev",
    "cervello.undo",
    "cervello.new",
    "cervello.broken",
];

pub fn floor_script(managed: &Path) -> String {
    let mut steps = vec!["set -e".to_string()];
    for name in FLOOR {
        steps.push(format!(
            "rm -rf {}",
            quoted(&managed.join(name).to_string_lossy())
        ));
    }
    steps.join("\n")
}

fn removed_folders(layout: &Layout) -> Vec<PathBuf> {
    vec![
        layout.releases(),
        layout.state(),
        layout.base().join("tools"),
        layout.base().join("staging"),
        layout.cache(),
    ]
}

fn latest_archive(layout: &Layout) -> Option<PathBuf> {
    let machine = super::verbs::machine_name(layout).ok()?;
    super::clean::archive::dated(layout, &machine).pop()
}

fn offer_restore(layout: &Layout, asked: &Asked) -> Result<(), String> {
    if latest_archive(layout).is_none() {
        return Ok(());
    }
    let machine = super::verbs::machine_name(layout)?;
    let restore = super::clean::restore::Asked {
        say: asked.say,
        ask: asked.ask,
        machine: &machine,
        now: cervello_core::clock::now(),
    };
    super::clean::restore::run(layout, None, &restore).map(|_| ())
}

fn preview(layout: &Layout, owned: &[OwnedFile]) -> String {
    let shown = |path: &Path| path.display().to_string();
    let mut lines = vec![format!(
        "These go, with one admin prompt\n  the protected files in {}",
        shown(&layout.managed)
    )];
    for file in owned {
        let how = if file.backup.is_empty() {
            "removed"
        } else {
            "put back as it was before Cervello"
        };
        lines.push(format!("  {} {how}", file.path));
    }
    lines.extend(
        removed_folders(layout)
            .iter()
            .map(|path| format!("  {}", shown(path))),
    );
    lines.push(format!(
        "These stay\n  your notes in {}\n  your preset in {}\n  your registry and lessons in {}\n  your keys in {}",
        shown(&layout.vault),
        shown(&layout.preset()),
        shown(&layout.private()),
        shown(&layout.secrets())
    ));
    lines.push(match latest_archive(layout) {
        Some(folder) => format!(
            "Your latest clean start archive is {}, and you can put it back after the uninstall",
            folder.display()
        ),
        None => "No clean start archive exists, so there is nothing to restore".to_string(),
    });
    lines.join("\n")
}

fn cervello_skills(layout: &Layout) -> Vec<PathBuf> {
    let skills = layout.home.join(".claude").join("skills");
    fs::read_dir(&skills)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.join(".cervello").exists())
        .collect()
}

fn gone(target: &Path) -> std::io::Result<()> {
    fs::remove_file(target).or_else(|error| {
        if error.kind() == std::io::ErrorKind::NotFound {
            Ok(())
        } else {
            Err(error)
        }
    })
}

pub fn without_import(text: &str) -> String {
    text.lines()
        .filter(|line| {
            !(line.trim_start().starts_with('@') && line.contains("/.cervello/releases/"))
        })
        .map(|line| format!("{line}\n"))
        .collect::<String>()
        .trim_start_matches('\n')
        .to_string()
}

fn edited_memory(file: &OwnedFile, target: &Path, notes: &mut Vec<String>) -> std::io::Result<()> {
    let kept = without_import(&fs::read_to_string(target)?);
    let before = fs::read_to_string(&file.backup).unwrap_or_default();
    if kept.trim().is_empty() {
        gone(target)?;
    } else {
        fs::write(target, &kept)?;
    }
    if !file.backup.is_empty() && before.trim() != kept.trim() {
        let copy = target.with_file_name("CLAUDE.md.before-cervello");
        fs::copy(&file.backup, &copy)?;
        notes.push(format!(
            "{} changed after the install, so your changes stay in it. The file as it was before Cervello is in {}",
            target.display(),
            copy.display()
        ));
    }
    Ok(())
}

fn put_back(file: &OwnedFile, notes: &mut Vec<String>) -> std::io::Result<()> {
    let target = PathBuf::from(&file.path);
    let edited = target.file_name().is_some_and(|name| name == "CLAUDE.md")
        && target.exists()
        && cervello_core::files::file_hash(&target).ok().as_deref() != Some(file.sha256.as_str());
    if edited {
        edited_memory(file, &target, notes)
    } else if file.backup.is_empty() {
        gone(&target)
    } else {
        fs::copy(&file.backup, &target).map(|_| ())
    }
}

fn home_layer(layout: &Layout, owned: &[OwnedFile], notes: &mut Vec<String>) -> Vec<String> {
    let ours = cervello_skills(layout);
    let mut problems = Vec::new();
    for file in owned {
        if let Err(error) = put_back(file, notes) {
            problems.push(format!("{} {error}", file.path));
        }
    }
    if !problems.is_empty() {
        return problems;
    }
    for folder in ours {
        let _ = fs::remove_dir_all(folder);
    }
    let skills = layout.home.join(".claude").join("skills");
    for file in owned {
        if let Some(parent) = PathBuf::from(&file.path).parent()
            && parent.parent() == Some(skills.as_path())
        {
            let _ = fs::remove_dir(parent);
        }
    }
    for folder in removed_folders(layout) {
        if let Err(error) = fs::remove_dir_all(&folder)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            problems.push(format!("{} {error}", folder.display()));
        }
    }
    problems
}

pub fn run(layout: &Layout, asked: &Asked) -> Result<u8, String> {
    super::lock::exclusive(&layout.home, || locked(layout, asked))
}

fn locked(layout: &Layout, asked: &Asked) -> Result<u8, String> {
    let owned = super::user::owned_list(layout)?.files;
    (asked.say)(&preview(layout, &owned));
    let answer = (asked.ask)("Uninstall Cervello, yes or no", "no");
    if !matches!(answer.trim().to_lowercase().as_str(), "y" | "yes") {
        (asked.say)("Nothing changed");
        return Ok(1);
    }
    let script = format!(
        "{}\nrm -rf {}",
        floor_script(&layout.managed),
        quoted(&layout.state().join("guard-off").to_string_lossy())
    );
    (asked.privileged)(&script)
        .map_err(|error| format!("{error}. Your home files were not touched. The protected files may be partly removed, so run cervello uninstall again"))?;
    let mut notes = Vec::new();
    let problems = home_layer(layout, &owned, &mut notes);
    for note in &notes {
        (asked.say)(note);
    }
    if problems.is_empty() {
        if let Err(error) = offer_restore(layout, asked) {
            (asked.say)(&format!(
                "The archive did not come back, {error}. Copy what you need from the vault archive by hand"
            ));
        }
        (asked.say)(
            "Cervello is uninstalled. Start a new Claude Code session to drop its settings. To remove the program too, run uv tool uninstall cervello",
        );
        Ok(0)
    } else {
        Err(format!(
            "the protected files are gone but some home files could not be put back, {}. The backups stay in ~/.cervello/state/backups, so run cervello uninstall again",
            problems.join(", ")
        ))
    }
}
