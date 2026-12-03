use std::fs;
use std::path::{Path, PathBuf};

use cervello_core::models::Layout;

use super::archive::{self, Entry};

pub struct Asked<'a> {
    pub say: &'a dyn Fn(&str),
    pub ask: &'a dyn Fn(&str, &str) -> String,
    pub machine: &'a str,
    pub now: u64,
}

fn pick(layout: &Layout, machine: &str, date: Option<&str>) -> Result<PathBuf, String> {
    let all = archive::dated(layout, machine);
    let found = match date {
        None => all.last().cloned(),
        Some(date) => all
            .iter()
            .rev()
            .find(|path| {
                path.file_name()
                    .is_some_and(|name| name.to_string_lossy().starts_with(date))
            })
            .cloned(),
    };
    found.ok_or_else(|| match date {
        Some(date) => format!(
            "there is no clean start archive from {date} in {}",
            archive::root(layout, machine).display()
        ),
        None => format!(
            "there is no clean start archive in {}",
            archive::root(layout, machine).display()
        ),
    })
}

fn memory_file(layout: &Layout) -> PathBuf {
    layout.home.join(".claude").join("CLAUDE.md")
}

fn how(layout: &Layout, entry: &Entry) -> String {
    let path = PathBuf::from(&entry.path);
    if !path.exists() {
        format!("  put back {}", entry.path)
    } else if path == memory_file(layout) {
        format!(
            "  add your old lines back to {}, below Cervello's line",
            entry.path
        )
    } else {
        format!(
            "  {} exists now, so it moves to the Trash and the archived one comes back",
            entry.path
        )
    }
}

fn inside(folder: &Path, stored: &str) -> Option<PathBuf> {
    let relative = Path::new(stored);
    let safe = relative
        .components()
        .all(|part| matches!(part, std::path::Component::Normal(_)));
    safe.then(|| folder.join(relative))
}

fn allowed(layout: &Layout, target: &Path, entry: &Entry) -> Result<(), String> {
    let plain = target.is_absolute()
        && target.components().all(|part| {
            !matches!(
                part,
                std::path::Component::ParentDir | std::path::Component::CurDir
            )
        });
    let stored = PathBuf::from("files").join(archive::stored_name(layout, target));
    if !plain || stored.to_string_lossy().replace('\\', "/") != entry.stored {
        return Err(format!(
            "{} does not match where the archive keeps it",
            entry.path
        ));
    }
    let home = &layout.home;
    let closed = [
        home.join(".ssh"),
        home.join(".cervello"),
        layout.managed.clone(),
    ];
    if closed.iter().any(|folder| target.starts_with(folder)) {
        return Err(format!("{} is a place restore never writes", entry.path));
    }
    let inside_home = target.starts_with(home) && target != home.as_path();
    let in_project = super::scan::repositories(layout)
        .iter()
        .any(|project| target.starts_with(project) && target != project.as_path());
    if inside_home || in_project {
        Ok(())
    } else {
        Err(format!(
            "{} is outside your home and your projects",
            entry.path
        ))
    }
}

fn put_back(layout: &Layout, folder: &Path, entry: &Entry, bin: &Path) -> Result<(), String> {
    let source = inside(folder, &entry.stored)
        .ok_or_else(|| format!("{} names a place outside the archive", entry.stored))?;
    let target = PathBuf::from(&entry.path);
    allowed(layout, &target, entry)?;
    if target == memory_file(layout) && target.exists() {
        let now = fs::read_to_string(&target).unwrap_or_default();
        let old = fs::read_to_string(&source).map_err(|error| error.to_string())?;
        if now.contains(old.trim()) {
            return Ok(());
        }
        let joined = format!("{}\n\n{old}", now.trim_end());
        return cervello_core::files::atomic_write(&target, &joined)
            .map_err(|error| error.to_string());
    }
    if fs::symlink_metadata(&target).is_ok() {
        archive::to_trash(layout, bin, &target)?;
    }
    archive::copy_tree(&source, &target)
}

pub fn run(layout: &Layout, date: Option<&str>, asked: &Asked) -> Result<u8, String> {
    let folder = pick(layout, asked.machine, date)?;
    let manifest = archive::read(&folder)?;
    let mut lines = vec![format!(
        "cervello init --restore puts back the archive in {}",
        folder.display()
    )];
    lines.extend(manifest.entry.iter().map(|entry| how(layout, entry)));
    (asked.say)(&lines.join("\n"));
    let answer = (asked.ask)("Restore this archive, yes or no", "no");
    if !matches!(answer.trim().to_lowercase().as_str(), "y" | "yes") {
        (asked.say)("Nothing changed");
        return Ok(1);
    }
    let stamp = cervello_core::clock::stamp(asked.now).replace(':', "-");
    let bin = archive::trash(&layout.home)?.join(format!("cervello-restore-{stamp}"));
    let mut failed = Vec::new();
    for entry in &manifest.entry {
        if let Err(error) = put_back(layout, &folder, entry, &bin) {
            failed.push(format!("{} {error}", entry.path));
        }
    }
    if failed.is_empty() {
        (asked.say)("The archive is back. Start a new Claude Code session to load it");
        Ok(0)
    } else {
        Err(format!(
            "some files did not come back, {}",
            failed.join(", ")
        ))
    }
}
