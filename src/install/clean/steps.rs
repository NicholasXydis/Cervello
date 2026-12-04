use std::fs;
use std::path::{Path, PathBuf};

use cervello_core::lessons::{self, Lesson};
use cervello_core::models::Layout;
use cervello_core::{clock, personal};

use super::archive::{self, Entry, Manifest};
use super::scan::{Item, shown_size};
use super::{Asked, import, secrets};

const SHOWN: usize = 30;

fn yes(answer: &str) -> bool {
    matches!(answer.trim().to_lowercase().as_str(), "y" | "yes")
}

fn memory_file(layout: &Layout) -> PathBuf {
    layout.home.join(".claude").join("CLAUDE.md")
}

fn listed(items: &[&Item]) -> Vec<String> {
    let mut lines: Vec<String> = items
        .iter()
        .take(SHOWN)
        .map(|item| format!("  {}, {}", item.path.display(), shown_size(item.bytes)))
        .collect();
    if items.len() > SHOWN {
        lines.push(format!("  and {} more", items.len() - SHOWN));
    }
    lines
}

fn picked<'a>(items: &'a [Item], groups: &[&str]) -> Vec<&'a Item> {
    items
        .iter()
        .filter(|item| groups.contains(&item.group))
        .collect()
}

fn write_archive(
    layout: &Layout,
    chosen: &[&Item],
    folder: &Path,
    asked: &Asked,
) -> Result<Vec<PathBuf>, String> {
    let mut manifest = Manifest::default();
    let mut held = Vec::new();
    for item in chosen {
        let stored = PathBuf::from("files").join(archive::stored_name(layout, &item.path));
        let target = folder.join(&stored);
        let memory = (item.path == memory_file(layout))
            .then(|| import::own_lines(&item.path).unwrap_or_default());
        let found = secrets::found_in(layout, &item.path, memory.as_deref())?;
        if !found.is_empty() {
            for file in &found {
                (asked.say)(&format!(
                    "{} holds what looks like a secret, so {} is not archived and stays where it is",
                    file.display(),
                    item.path.display()
                ));
            }
            held.push(item.path.clone());
            continue;
        }
        match &memory {
            Some(text) => cervello_core::files::atomic_write(&target, text)
                .map_err(|error| error.to_string())?,
            None => archive::copy_tree(&item.path, &target)?,
        }
        manifest.entry.push(Entry {
            group: item.group.to_string(),
            path: item.path.to_string_lossy().to_string(),
            stored: stored.to_string_lossy().replace('\\', "/"),
        });
    }
    if !manifest.entry.is_empty() {
        archive::write(folder, &manifest)?;
    }
    Ok(held)
}

#[derive(Default)]
pub struct Archived {
    pub groups: Vec<String>,
    pub folder: Option<PathBuf>,
    pub held: Vec<PathBuf>,
}

pub fn archive(
    layout: &Layout,
    items: &[Item],
    groups: &[&str],
    asked: &Asked,
) -> Result<Archived, String> {
    let chosen = picked(items, groups);
    if chosen.is_empty() {
        return Ok(Archived::default());
    }
    let folder = archive::new_folder(layout, asked.machine, &clock::day(asked.now));
    let mut lines = vec![format!(
        "These are copied into {}, then moved away",
        folder.display()
    )];
    lines.extend(listed(&chosen));
    (asked.say)(&lines.join("\n"));
    if !yes(&(asked.ask)("Write the archive, yes or no", "no")) {
        (asked.say)("Nothing was archived, so nothing of those groups moves away");
        return Ok(Archived::default());
    }
    let held = match write_archive(layout, &chosen, &folder, asked) {
        Ok(held) => held,
        Err(error) => {
            let _ = fs::remove_dir_all(&folder);
            return Err(format!(
                "the archive could not be written, {error}. Nothing moved"
            ));
        }
    };
    let written: Vec<&&Item> = chosen
        .iter()
        .filter(|item| !held.contains(&item.path))
        .collect();
    let mut done: Vec<String> = groups.iter().map(|group| (*group).to_string()).collect();
    done.retain(|group| written.iter().any(|item| item.group == group));
    Ok(Archived {
        groups: done,
        folder: (!written.is_empty()).then_some(folder),
        held,
    })
}

fn save_lessons(layout: &Layout, statements: &[String], asked: &Asked) -> Result<(), String> {
    let day = clock::day(asked.now);
    let known: Vec<String> = lessons::all(layout)
        .0
        .into_iter()
        .map(|lesson| lesson.statement)
        .collect();
    for statement in statements
        .iter()
        .filter(|statement| !known.contains(statement))
    {
        let lesson = Lesson {
            id: lessons::new_id(layout, &day, statement),
            lane: 1,
            scope: "global".to_string(),
            category: cervello_core::lesson_words::category(statement).to_string(),
            statement: statement.clone(),
            evidence: "imported by the clean start from an old memory note".to_string(),
            status: "pending".to_string(),
            created: clock::stamp(asked.now),
            uses: 0,
        };
        lessons::save(layout, &lesson)?;
    }
    Ok(())
}

pub fn import(
    layout: &Layout,
    items: &[Item],
    groups: &[&str],
    asked: &Asked,
) -> Result<bool, String> {
    if groups.is_empty() {
        return Ok(false);
    }
    let values = personal::values(
        &layout.home,
        personal::login(&layout.home),
        &personal::files(layout),
    );
    let imported = import::plan(layout, groups, items, &values);
    let preview = import::preview(&imported);
    if preview.is_empty() {
        (asked.say)("There is nothing to import");
        return Ok(false);
    }
    (asked.say)(&preview);
    if !yes(&(asked.ask)("Make these imports, yes or no", "no")) {
        (asked.say)("Nothing was imported");
        return Ok(false);
    }
    save_lessons(layout, &imported.lessons, asked)?;
    if !imported.lessons.is_empty() {
        lessons::render(layout)?;
    }
    for (path, text, _) in &imported.agents {
        cervello_core::files::atomic_write(path, text).map_err(|error| error.to_string())?;
    }
    super::super::rules::add_all(layout, &imported.rules)?;
    Ok(true)
}

fn move_away(layout: &Layout, bin: &Path, item: &Item) -> Result<(), String> {
    if item.path != memory_file(layout) {
        return archive::to_trash(layout, bin, &item.path).map(|_| ());
    }
    let copy = bin.join(archive::stored_name(layout, &item.path));
    archive::copy_tree(&item.path, &copy)?;
    let kept = import::cervello_lines(&item.path);
    if kept.is_empty() {
        fs::remove_file(&item.path).map_err(|error| error.to_string())
    } else {
        cervello_core::files::atomic_write(&item.path, &kept).map_err(|error| error.to_string())
    }
}

pub fn remove(
    layout: &Layout,
    items: &[Item],
    groups: &[&str],
    held: &[PathBuf],
    asked: &Asked,
) -> Result<usize, String> {
    let chosen: Vec<&Item> = picked(items, groups)
        .into_iter()
        .filter(|item| !held.contains(&item.path))
        .collect();
    if chosen.is_empty() {
        return Ok(0);
    }
    if super::busy(asked) {
        return Err("a Claude Code session is open. Close every session, then run cervello init again. The archive is written and nothing moved yet".to_string());
    }
    let bin = archive::trash(&layout.home)?.join(format!(
        "cervello-{}",
        clock::stamp(asked.now).replace(':', "-")
    ));
    let mut lines = vec![format!("These move to the Trash, in {}", bin.display())];
    lines.extend(listed(&chosen));
    lines.push("Your Cervello line in ~/.claude/CLAUDE.md stays".to_string());
    (asked.say)(&lines.join("\n"));
    let answer = (asked.ask)("Type remove to move them to the Trash", "");
    if answer.trim() != "remove" {
        (asked.say)("Nothing moved to the Trash");
        return Ok(0);
    }
    for item in &chosen {
        move_away(layout, &bin, item)
            .map_err(|error| format!("{error}. What already moved is in {}", bin.display()))?;
    }
    let mut groups: Vec<&str> = chosen.iter().map(|item| item.group).collect();
    groups.sort_unstable();
    groups.dedup();
    Ok(groups.len())
}

pub fn finish(layout: &Layout, asked: &Asked, folder: Option<&Path>) -> Result<(), String> {
    let mut table = toml::Table::new();
    table.insert("day".to_string(), clock::day(asked.now).into());
    if let Some(folder) = folder {
        table.insert(
            "archive".to_string(),
            folder.to_string_lossy().to_string().into(),
        );
    }
    let text = toml::to_string(&table).map_err(|error| error.to_string())?;
    cervello_core::files::atomic_write(&layout.state().join("fresh-start.toml"), &text)
        .map_err(|error| error.to_string())
}
