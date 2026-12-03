#![cfg(unix)]

mod install_support;

use std::collections::BTreeMap;
use std::fs;
use std::process::Command;

use cervello::install::{rollback, tools};
use install_support::{Setup, plain, refuse};
use serde_json::Value;

fn settings(setup: &Setup) -> Value {
    serde_json::from_str(&fs::read_to_string(setup.managed.join("managed-settings.json")).unwrap())
        .unwrap()
}

fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item.as_str().unwrap().to_string())
        .collect()
}

#[test]
fn a_first_install_places_every_layer() {
    let setup = Setup::new();
    assert_eq!(setup.install(), 0);
    let found = settings(&setup);
    assert_eq!(found["sandbox"]["enabled"], true);
    let deny_write = strings(&found["sandbox"]["filesystem"]["denyWrite"]);
    assert!(deny_write.contains(&format!("{}/.cervello/**", setup.home.display())));
    assert!(strings(&found["permissions"]["deny"]).contains(&"Edit(//**/.git/**)".to_string()));
    assert!(setup.managed.join("cervello/bin/cervello-guard").exists());
    assert!(
        fs::read_to_string(setup.home.join(".claude/CLAUDE.md"))
            .unwrap()
            .contains(".cervello/releases/current/rules/working.md")
    );
    assert!(
        setup
            .home
            .join(".cache/cervello/uv/sdists-v9/.git")
            .is_symlink()
    );
    assert!(setup.layout().current().join("bin/cervello").exists());
    assert_eq!(
        fs::read_to_string(setup.home.join(".cervello/private/profile.toml")).unwrap(),
        fs::read_to_string("starter/profile.toml").unwrap()
    );
    assert!(setup.vault.join("Home.md").exists());
}

#[test]
fn f06_the_release_comes_from_the_program_and_needs_no_clone() {
    let setup = Setup::new();
    setup.install();
    let current = setup.layout().current();
    assert_eq!(
        fs::read_to_string(current.join("policy/settings.toml")).unwrap(),
        fs::read_to_string("policy/settings.toml").unwrap()
    );
    assert!(current.join("rules/hard.md").exists());
    assert!(!current.join("src").exists());
}

#[test]
fn t1_11_a_refused_admin_question_changes_nothing() {
    let setup = Setup::new();
    let result = setup
        .run_with(
            &|question, default| setup.answer(question, default, "no"),
            &plain,
        )
        .unwrap();
    assert_eq!(result, 1);
    assert!(!setup.managed.join("managed-settings.json").exists());
    assert!(!setup.layout().current().exists());
    assert!(!setup.home.join(".claude/CLAUDE.md").exists());
}

#[test]
fn f11_claude_setup_changes_are_shown_and_can_be_refused() {
    let setup = Setup::new();
    let ask = |question: &str, default: &str| {
        if question.contains("Claude Code setup") {
            "no".to_string()
        } else {
            setup.answer(question, default, "yes")
        }
    };
    assert_eq!(setup.run_with(&ask, &plain).unwrap(), 1);
    assert!(!setup.home.join(".claude").exists());
    assert!(
        setup
            .said
            .borrow()
            .iter()
            .any(|text| text.contains("~/.claude/CLAUDE.md"))
    );
}

#[test]
fn f03_a_failed_admin_step_leaves_the_old_release_live() {
    let setup = Setup::new();
    setup.install();
    let first = setup.current();
    let memory = fs::read_to_string(setup.home.join(".claude/CLAUDE.md")).unwrap();
    setup.new_program("two");
    let result = setup.run_with(
        &|question, default| setup.answer(question, default, "yes"),
        &refuse,
    );
    assert!(result.is_err());
    assert_eq!(setup.current(), first);
    assert_eq!(setup.protected_version(), first);
    assert_eq!(
        fs::read_to_string(setup.home.join(".claude/CLAUDE.md")).unwrap(),
        memory
    );
}

#[test]
fn t1_12_a_second_install_rolls_back_whole() {
    let setup = Setup::new();
    setup.install();
    let first = setup.current();
    setup.new_program("two");
    setup.install();
    assert_ne!(setup.current(), first);
    assert_eq!(
        rollback::run(&setup.layout(), true, &plain, &|_| {}).unwrap(),
        0
    );
    assert_eq!(setup.current(), first);
    assert_eq!(setup.protected_version(), first);
}

#[test]
fn rollback_never_pairs_a_release_with_an_older_protected_layer() {
    let setup = Setup::new();
    setup.install();
    setup.new_program("two");
    setup.install();
    let second = setup.current();
    setup.new_program("three");
    setup.install();
    rollback::run(&setup.layout(), true, &plain, &|_| {}).unwrap();
    assert_eq!(setup.current(), second);
    assert_eq!(setup.protected_version(), second);
}

#[test]
fn f04_rollback_takes_away_skills_a_newer_release_added() {
    let setup = Setup::new();
    setup.install();
    setup.new_program("two");
    setup.install();
    let extra = setup.home.join(".claude/skills/extra");
    fs::create_dir_all(&extra).unwrap();
    fs::write(extra.join("SKILL.md"), "newer").unwrap();
    fs::write(extra.join(".cervello"), "newer\n").unwrap();
    rollback::run(&setup.layout(), false, &plain, &|_| {}).unwrap();
    assert!(!extra.join("SKILL.md").exists());
    assert!(setup.home.join(".claude/skills/check/SKILL.md").exists());
}

#[test]
fn the_change_list_shows_a_new_guard_program() {
    let setup = Setup::new();
    setup.install();
    fs::write(&setup.guard, "#!/bin/sh\nexit 1\n").unwrap();
    setup.install();
    assert!(
        setup
            .said
            .borrow()
            .iter()
            .any(|text| text.contains("cervello/bin/cervello-guard"))
    );
}

#[test]
fn f15_the_integrity_list_holds_every_file_written() {
    let setup = Setup::new();
    setup.install();
    let root = setup.managed.join("cervello");
    let hashes: BTreeMap<String, String> =
        serde_json::from_str(&fs::read_to_string(root.join("hashes.json")).unwrap()).unwrap();
    for name in [
        "version",
        "install.toml",
        "bin/cervello-guard",
        "bin/betterleaks",
        "policy/settings.toml",
        "../managed-settings.json",
        "../CLAUDE.md",
    ] {
        assert!(hashes.contains_key(name), "{name} not in {hashes:?}");
    }
    assert!(cervello_core::checks::hash_list(&root).is_empty());
}

#[test]
fn f10_a_quote_in_the_vault_path_keeps_every_file_whole() {
    let setup = Setup::with_vault("o'neil \"vault\"");
    assert_eq!(setup.install(), 0);
    let record: toml::Table =
        toml::from_str(&fs::read_to_string(setup.managed.join("cervello/install.toml")).unwrap())
            .unwrap();
    assert_eq!(
        record["vault"].as_str().unwrap(),
        setup.vault.to_string_lossy()
    );
    let config: toml::Table =
        toml::from_str(&fs::read_to_string(setup.home.join(".cervello/config.toml")).unwrap())
            .unwrap();
    assert_eq!(
        config["vault"].as_str().unwrap(),
        setup.vault.to_string_lossy()
    );
    assert!(
        strings(&settings(&setup)["permissions"]["additionalDirectories"])
            .contains(&setup.vault.to_string_lossy().to_string())
    );
}

#[test]
fn every_placed_file_is_owned_with_a_backup_of_what_it_replaced() {
    let setup = Setup::new();
    fs::create_dir_all(setup.home.join(".claude")).unwrap();
    fs::write(setup.home.join(".claude/CLAUDE.md"), "my own notes\n").unwrap();
    setup.install();
    let owned: Value = serde_json::from_str(
        &fs::read_to_string(setup.home.join(".cervello/state/owned.json")).unwrap(),
    )
    .unwrap();
    let memory = owned["files"]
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
    assert_eq!(memory["sha256"].as_str().unwrap().len(), 64);
    assert_eq!(
        fs::read_to_string(memory["backup"].as_str().unwrap()).unwrap(),
        "my own notes\n"
    );
    assert!(
        fs::read_to_string(setup.home.join(".claude/CLAUDE.md"))
            .unwrap()
            .ends_with("my own notes\n")
    );
}

#[test]
fn a_wrong_checksum_installs_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("tool.tar.gz");
    fs::write(&path, "not the real tool").unwrap();
    assert!(tools::verify(&path, &"0".repeat(64)).is_err());
    assert!(!path.exists());
}

#[test]
fn unpack_takes_only_the_named_program() {
    let folder = tempfile::tempdir().unwrap();
    let bundle = folder.path().join("bundle");
    fs::create_dir_all(&bundle).unwrap();
    fs::write(bundle.join("README.md"), "docs").unwrap();
    fs::write(bundle.join("betterleaks"), "#!/bin/sh\n").unwrap();
    let archive = folder.path().join("bundle.tar.gz");
    let status = Command::new("tar")
        .arg("-czf")
        .arg(&archive)
        .arg("-C")
        .arg(&bundle)
        .args(["README.md", "betterleaks"])
        .status()
        .unwrap();
    assert!(status.success());
    let out = folder.path().join("out");
    let target = tools::unpack(&archive, "betterleaks", &out).unwrap();
    let names: Vec<String> = fs::read_dir(target.parent().unwrap())
        .unwrap()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().to_string())
        .collect();
    assert_eq!(names, vec!["betterleaks".to_string()]);
}
