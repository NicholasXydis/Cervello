#![cfg(unix)]

mod install_support;

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use cervello::install::profile::checked_vault;
use cervello::install::rollback::{self, Asked};
use install_support::{Setup, plain};

fn snapshot(folder: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut found = BTreeMap::new();
    let mut stack = vec![folder.to_path_buf()];
    while let Some(next) = stack.pop() {
        for entry in fs::read_dir(&next).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else {
                let key = path
                    .strip_prefix(folder)
                    .unwrap()
                    .to_string_lossy()
                    .to_string();
                if !key.starts_with("cervello.undo") {
                    found.insert(key, fs::read(&path).unwrap_or_default());
                }
            }
        }
    }
    found
}

fn failing_at(marker: &'static str) -> impl Fn(&str) -> Result<(), String> {
    move |script: &str| {
        if script.contains("cervello.undo") && !script.contains("mkdir") {
            return plain(script);
        }
        let mut lines: Vec<String> = Vec::new();
        for line in script.lines() {
            lines.push(line.to_string());
            if marker == "middle" && line.starts_with("mv ") && line.contains("cervello.new") {
                lines.push("false".to_string());
            }
        }
        if marker == "end" {
            lines.push("false".to_string());
        }
        plain(&lines.join("\n"))
    }
}

#[test]
fn f03_a_first_install_that_fails_late_leaves_no_protected_files() {
    let setup = Setup::new();
    fs::create_dir_all(&setup.home).unwrap();
    fs::write(setup.home.join(".cache"), "a file where a folder should be").unwrap();
    let result = setup.run_with(
        &|question, default| setup.answer(question, default, "yes"),
        &plain,
    );
    assert!(result.is_err());
    assert!(!setup.managed.join("cervello").exists());
    assert!(!setup.managed.join("managed-settings.json").exists());
    assert!(!setup.managed.join("cervello.undo").exists());
    assert_eq!(setup.current(), "");
}

#[test]
fn f03_a_swap_that_fails_halfway_or_at_the_end_puts_every_protected_file_back() {
    for marker in ["middle", "end"] {
        let setup = Setup::new();
        assert_eq!(setup.install(), 0);
        setup.new_program("two");
        assert_eq!(setup.install(), 0);
        let before = snapshot(&setup.managed);
        let live = setup.current();
        setup.new_program("three");
        let refuse_late = failing_at(marker);
        let result = setup.run_with(
            &|question, default| setup.answer(question, default, "yes"),
            &refuse_late,
        );
        assert!(result.is_err(), "{marker}");
        let after = snapshot(&setup.managed);
        let differ: Vec<&String> = before
            .keys()
            .chain(after.keys())
            .filter(|key| before.get(*key) != after.get(*key))
            .collect();
        assert!(differ.is_empty(), "{marker} {differ:?}");
        assert_eq!(setup.current(), live, "{marker}");
    }
}

#[test]
fn r3_a_changed_guard_program_is_found_and_put_right() {
    let setup = Setup::new();
    assert_eq!(setup.install(), 0);
    let guard = setup.managed.join("cervello/bin/cervello-guard");
    let original = fs::read(&guard).unwrap();
    fs::write(&guard, "#!/bin/sh\nexit 0\n").unwrap();
    setup.said.borrow_mut().clear();
    assert_eq!(setup.install(), 0);
    assert!(
        setup
            .said
            .borrow()
            .iter()
            .any(|text| text.contains("binary file cervello/bin/cervello-guard changed"))
    );
    assert_eq!(fs::read(&guard).unwrap(), original);
}

fn answering(answer: &'static str) -> Asked<'static> {
    Asked {
        privileged: &plain,
        say: &|_| {},
        ask: Box::leak(Box::new(move |_: &str, _: &str| answer.to_string())),
    }
}

#[test]
fn r11_a_rollback_needs_a_typed_yes_and_a_kept_release() {
    let setup = Setup::new();
    assert_eq!(setup.install(), 0);
    let first = setup.current();
    setup.new_program("two");
    assert_eq!(setup.install(), 0);
    let second = setup.current();
    assert_eq!(
        rollback::run(&setup.layout(), true, &answering("")).unwrap(),
        1
    );
    assert_eq!(setup.current(), second);
    fs::remove_dir_all(setup.layout().releases().join(&first)).unwrap();
    assert_eq!(
        rollback::run(&setup.layout(), true, &answering("yes")).unwrap(),
        1
    );
    assert_eq!(setup.current(), second);
}

#[test]
fn r11_a_failed_protected_rollback_leaves_everything_as_it_was() {
    let setup = Setup::new();
    assert_eq!(setup.install(), 0);
    setup.new_program("two");
    assert_eq!(setup.install(), 0);
    let second = setup.current();
    let memory = fs::read_to_string(setup.home.join(".claude/CLAUDE.md")).unwrap();
    let refused = Asked {
        privileged: &|_| Err("refused".to_string()),
        say: &|_| {},
        ask: &|_, _| "yes".to_string(),
    };
    assert!(rollback::run(&setup.layout(), true, &refused).is_err());
    assert_eq!(setup.current(), second);
    assert_eq!(setup.protected_version(), second);
    assert_eq!(
        fs::read_to_string(setup.home.join(".claude/CLAUDE.md")).unwrap(),
        memory
    );
}

#[test]
fn r9_a_vault_must_be_a_folder_of_its_own() {
    let home = Path::new("/Users/example");
    for bad in [
        "",
        "~",
        "/",
        "/Users",
        "notes",
        "~/.cervello/vault",
        "~/.claude/notes",
        "~/.ssh/x",
    ] {
        assert!(checked_vault(bad, home).is_err(), "{bad}");
    }
    assert_eq!(
        checked_vault(" ~/Documents/Cervello ", home).unwrap(),
        home.join("Documents/Cervello")
    );
    assert_eq!(
        checked_vault("/Volumes/Notes", home).unwrap(),
        Path::new("/Volumes/Notes")
    );
}

#[test]
fn r1_a_broken_preset_stops_before_any_file_is_written() {
    let setup = Setup::new();
    let folder = setup.home.join("my-preset");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("preset.toml"), "agents = [\"cursor\"]\n").unwrap();
    let result = setup.run_full(
        &|question, default| setup.answer(question, default, "yes"),
        &plain,
        &install_support::READY,
        Some(folder),
    );
    assert!(result.is_err());
    assert!(!setup.home.join(".cervello").exists());
}

#[test]
fn r13_the_ownership_record_keeps_the_backup_of_the_original_file() {
    let setup = Setup::new();
    let memory = setup.home.join(".claude/CLAUDE.md");
    fs::create_dir_all(memory.parent().unwrap()).unwrap();
    fs::write(&memory, "my own rules\n").unwrap();
    assert_eq!(setup.install(), 0);
    setup.new_program("two");
    assert_eq!(setup.install(), 0);
    let record: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(setup.layout().state().join("owned.json")).unwrap(),
    )
    .unwrap();
    let entry = record["files"]
        .as_array()
        .unwrap()
        .iter()
        .find(|file| {
            file["path"]
                .as_str()
                .unwrap()
                .ends_with(".claude/CLAUDE.md")
        })
        .unwrap();
    let backup = entry["backup"].as_str().unwrap();
    assert_eq!(fs::read_to_string(backup).unwrap(), "my own rules\n");
}

#[test]
fn a_new_guard_that_fails_its_safety_check_changes_nothing() {
    let setup = Setup::new();
    assert_eq!(setup.install(), 0);
    let live = setup.current();
    let before = snapshot(&setup.managed);
    fs::write(&setup.guard, "#!/bin/sh\nexit 0\n").unwrap();
    setup.new_program("two");
    let error = setup
        .run_with(
            &|question, default| setup.answer(question, default, "yes"),
            &plain,
        )
        .unwrap_err();
    assert!(error.contains("safety check"), "{error}");
    assert_eq!(setup.current(), live);
    assert_eq!(snapshot(&setup.managed), before);
}

#[test]
fn v2_an_old_undo_snapshot_is_never_applied_to_a_later_install() {
    let setup = Setup::new();
    assert_eq!(setup.install(), 0);
    setup.new_program("two");
    assert_eq!(setup.install(), 0);
    let second = setup.protected_version();
    let before = snapshot(&setup.managed);
    setup.new_program("three");
    let fails_at_once = |script: &str| {
        if script.contains("cervello.undo") && !script.contains("mkdir") {
            return plain(script);
        }
        plain(&script.replacen("set -e", "set -e\nfalse", 1))
    };
    let result = setup.run_with(
        &|question, default| setup.answer(question, default, "yes"),
        &fails_at_once,
    );
    assert!(result.is_err());
    assert_eq!(setup.protected_version(), second);
    assert_eq!(snapshot(&setup.managed), before);
}
