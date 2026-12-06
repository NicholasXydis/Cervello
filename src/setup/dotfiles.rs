use std::fs;
use std::path::{Path, PathBuf};

use cervello_core::models::Layout;

use super::{Asked, Runner, yes};

const SHOWN_LINES: usize = 200;

pub fn repository(layout: &Layout) -> Result<Option<String>, String> {
    let path = layout.preset().join("dotfiles.toml");
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("{}:1 cannot be read, {error}", path.display())),
    };
    let table: toml::Table = toml::from_str(&text)
        .map_err(|error| format!("{}:1 is not valid TOML, {error}", path.display()))?;
    let Some(repo) = table.get("repo").and_then(toml::Value::as_str) else {
        return Ok(None);
    };
    let plain = (1..=200).contains(&repo.len())
        && !repo.starts_with('-')
        && !repo.contains("..")
        && repo
            .chars()
            .all(|char| char.is_ascii_alphanumeric() || "._/:@-".contains(char));
    if !plain {
        return Err(format!(
            "{}:1 repo must be a plain repository address, not {repo:?}",
            path.display()
        ));
    }
    Ok(Some(repo.to_string()))
}

fn chezmoi(words: &[&str]) -> Vec<String> {
    let mut args = vec!["exec".to_string(), "--".to_string(), "chezmoi".to_string()];
    args.extend(words.iter().map(ToString::to_string));
    args
}

fn targets(layout: &Layout, managed: &str) -> Result<Vec<(PathBuf, PathBuf)>, String> {
    let real_home = fs::canonicalize(&layout.home).unwrap_or_else(|_| layout.home.clone());
    let mut found = Vec::new();
    for line in managed
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
    {
        let target = PathBuf::from(line);
        let Ok(relative) = target
            .strip_prefix(&layout.home)
            .or_else(|_| target.strip_prefix(&real_home))
        else {
            return Err(format!(
                "chezmoi manages {line}, which is outside your home folder {}, so it cannot be backed up. Nothing was applied",
                layout.home.display()
            ));
        };
        if relative
            .components()
            .any(|part| !matches!(part, std::path::Component::Normal(_)))
        {
            return Err(format!(
                "chezmoi listed {line}, which is not a plain path. Nothing was applied"
            ));
        }
        found.push((target.clone(), relative.to_path_buf()));
    }
    Ok(found)
}

fn keep(layout: &Layout, stamp: &str, managed: &str) -> Result<(), String> {
    let targets = targets(layout, managed)?;
    super::keep(layout, stamp)?;
    let folder = layout.state().join("backups").join("setup").join(stamp);
    for (target, relative) in targets {
        let Ok(kind) = fs::symlink_metadata(&target) else {
            continue;
        };
        let copy = folder.join("dotfiles").join(relative);
        if let Some(parent) = copy.parent() {
            fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        let kept = if kind.file_type().is_symlink() {
            fs::read_link(&target).and_then(|link| link_to(&link, &copy))
        } else if kind.is_file() {
            fs::copy(&target, &copy).map(|_| ())
        } else {
            continue;
        };
        kept.map_err(|error| format!("{} cannot be backed up, {error}", target.display()))?;
    }
    Ok(())
}

#[cfg(unix)]
fn link_to(link: &Path, at: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(link, at)
}

#[cfg(not(unix))]
fn link_to(_link: &Path, _at: &Path) -> std::io::Result<()> {
    Ok(())
}

fn restore(from: &Path, to: &Path) -> Result<(), String> {
    for entry in fs::read_dir(from)
        .map_err(|error| error.to_string())?
        .flatten()
    {
        let target = to.join(entry.file_name());
        let kind = entry.file_type().map_err(|error| error.to_string())?;
        if kind.is_dir() {
            restore(&entry.path(), &target)?;
            continue;
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        if fs::symlink_metadata(&target).is_ok_and(|found| !found.is_dir()) {
            fs::remove_file(&target).map_err(|error| error.to_string())?;
        }
        let put = if kind.is_symlink() {
            fs::read_link(entry.path()).and_then(|link| link_to(&link, &target))
        } else {
            fs::copy(entry.path(), &target).map(|_| ())
        };
        put.map_err(|error| format!("{} cannot be put back, {error}", target.display()))?;
    }
    Ok(())
}

pub fn undo(layout: &Layout, folder: &Path) -> Result<(), String> {
    let saved = folder.join("dotfiles");
    if saved.is_dir() {
        restore(&saved, &layout.home)?;
    }
    Ok(())
}

fn fetched(repo: &str, runner: &dyn Runner, asked: &Asked) -> Result<bool, String> {
    if runner.output("mise", &chezmoi(&["source-path"])).is_ok() {
        return Ok(true);
    }
    (asked.say)(&format!(
        "To show what would change, chezmoi first downloads your Dotfiles repository {repo} into ~/.local/share/chezmoi. Nothing else in your home folder changes until you say yes again."
    ));
    if !yes(&(asked.ask)("Download your Dotfiles repository?", "n")) {
        (asked.say)("Your dotfiles were left alone.");
        return Ok(false);
    }
    runner.shown("mise", &chezmoi(&["init", repo]))?;
    Ok(true)
}

pub fn run(layout: &Layout, runner: &dyn Runner, asked: &Asked) -> Result<u8, String> {
    let Some(repo) = repository(layout)? else {
        (asked.say)(
            "No Dotfiles repository is set in your preset's dotfiles.toml, so your dotfiles were left alone.",
        );
        return Ok(0);
    };
    if runner.output("mise", &chezmoi(&["--version"])).is_err() {
        (asked.say)(
            "chezmoi is not installed yet. It comes with the core group, so run cervello setup with the core group first.",
        );
        return Ok(1);
    }
    if !fetched(&repo, runner, asked)? {
        return Ok(1);
    }
    let diff = runner.output("mise", &chezmoi(&["diff", "--no-pager"]))?;
    if diff.trim().is_empty() {
        (asked.say)("Your dotfiles already match your Dotfiles repository.");
        return Ok(0);
    }
    let shown: Vec<&str> = diff.lines().take(SHOWN_LINES).collect();
    (asked.say)(&format!(
        "chezmoi would make these changes\n{}",
        shown.join("\n")
    ));
    if diff.lines().count() > SHOWN_LINES {
        (asked.say)("The rest is in chezmoi diff.");
    }
    if !yes(&(asked.ask)("Apply your dotfiles?", "n")) {
        (asked.say)("Your dotfiles were left alone.");
        return Ok(1);
    }
    let managed = runner.output(
        "mise",
        &chezmoi(&[
            "managed",
            "--include",
            "files,symlinks",
            "--path-style",
            "absolute",
        ]),
    )?;
    keep(layout, asked.stamp, &managed)?;
    runner.shown("mise", &chezmoi(&["apply"]))?;
    (asked.say)("Your dotfiles are applied. cervello setup --undo puts the earlier files back.");
    Ok(0)
}
