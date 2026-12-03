use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use cervello_core::models::Layout;

use super::{release, user};

const LEFTOVER_AGE: Duration = Duration::from_secs(3600);

pub enum Fix {
    Folder(PathBuf),
    Private(PathBuf),
    Home(user::Changes),
    Leftover(PathBuf),
}

pub struct Asked<'a> {
    pub say: &'a dyn Fn(&str),
    pub ask: &'a dyn Fn(&str, &str) -> String,
}

fn folders(layout: &Layout) -> Vec<PathBuf> {
    vec![
        layout.state(),
        layout.base().join("tools"),
        layout.secrets(),
        layout.private(),
        layout.cache(),
    ]
}

#[cfg(unix)]
fn open_to_others(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    fs::symlink_metadata(path)
        .is_ok_and(|meta| meta.is_dir() && meta.permissions().mode() & 0o077 != 0)
}

#[cfg(not(unix))]
fn open_to_others(_path: &Path) -> bool {
    false
}

fn leftovers(folder: &Path, now: SystemTime, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        let name = entry.file_name().to_string_lossy().to_string();
        if meta.is_dir() && !meta.file_type().is_symlink() {
            leftovers(&path, now, found);
        } else if meta.is_file()
            && name.starts_with('.')
            && name.ends_with(".tmp")
            && meta
                .modified()
                .ok()
                .and_then(|time| now.duration_since(time).ok())
                .is_some_and(|age| age > LEFTOVER_AGE)
        {
            found.push(path);
        }
    }
}

pub fn fixes(layout: &Layout) -> Vec<(String, Fix)> {
    let mut found = Vec::new();
    for folder in folders(layout) {
        if !folder.exists() {
            found.push((
                format!("make the missing folder {}", folder.display()),
                Fix::Folder(folder),
            ));
        }
    }
    let secrets = layout.secrets();
    if open_to_others(&secrets) {
        found.push((
            format!("make {} readable by you alone", secrets.display()),
            Fix::Private(secrets),
        ));
    }
    if let Some(current) = release::live(layout) {
        let import = format!("@{}/rules/working.md\n", layout.current().display());
        let changes = user::plan(layout, &current, &import);
        if !changes.writes.is_empty() || !changes.removes.is_empty() {
            found.push((
                format!(
                    "put back your Claude Code setup as the release wrote it\n{}",
                    user::describe(&changes, &layout.home)
                ),
                Fix::Home(changes),
            ));
        }
    }
    let mut stale = Vec::new();
    for folder in [layout.state(), layout.private(), layout.preset()] {
        leftovers(&folder, SystemTime::now(), &mut stale);
    }
    for path in stale {
        found.push((
            format!("remove the half written file {}", path.display()),
            Fix::Leftover(path),
        ));
    }
    found
}

#[cfg(unix)]
fn private(path: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))
        .map_err(|error| format!("{} cannot be changed, {error}", path.display()))
}

#[cfg(not(unix))]
fn private(_path: &Path) -> Result<(), String> {
    Ok(())
}

fn apply(layout: &Layout, fix: &Fix) -> Result<(), String> {
    match fix {
        Fix::Folder(folder) => {
            fs::create_dir_all(folder)
                .map_err(|error| format!("{} cannot be made, {error}", folder.display()))?;
            if *folder == layout.secrets() {
                private(folder)?;
            }
            Ok(())
        }
        Fix::Private(folder) => private(folder),
        Fix::Home(changes) => {
            let stamp = format!("doctor-{}", cervello_core::clock::now());
            user::apply(layout, changes, &stamp).map(|_| ())
        }
        Fix::Leftover(path) => fs::remove_file(path)
            .map_err(|error| format!("{} cannot be removed, {error}", path.display())),
    }
}

pub fn run(layout: &Layout, asked: &Asked) -> Result<u8, String> {
    super::lock::exclusive(&layout.home, || locked(layout, asked))
}

fn locked(layout: &Layout, asked: &Asked) -> Result<u8, String> {
    let found = fixes(layout);
    if found.is_empty() {
        (asked.say)(
            "cervello doctor --fix found no safe fix to make. The safety floor changes only with cervello init or upgrade",
        );
        return Ok(0);
    }
    let mut lines = vec!["cervello doctor --fix would".to_string()];
    lines.extend(found.iter().map(|(text, _)| format!("  {text}")));
    lines.push("It never changes the safety floor".to_string());
    (asked.say)(&lines.join("\n"));
    let answer = (asked.ask)("Make these fixes, yes or no", "no");
    if !matches!(answer.trim().to_lowercase().as_str(), "y" | "yes") {
        (asked.say)("Nothing changed");
        return Ok(1);
    }
    let mut failed = Vec::new();
    for (text, fix) in &found {
        if let Err(error) = apply(layout, fix) {
            failed.push(format!("{text}: {error}"));
        }
    }
    if failed.is_empty() {
        (asked.say)(&format!(
            "Made {} fixes. Run cervello doctor to check the rest",
            found.len()
        ));
        Ok(0)
    } else {
        Err(format!("some fixes failed, {}", failed.join(", ")))
    }
}
