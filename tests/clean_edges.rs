#![cfg(unix)]

mod clean_support;
mod install_support;

use std::fs;

use cervello::install::clean;
use cervello_core::lessons;
use clean_support::{Home, OWNER, write};
use install_support::READY;

#[test]
fn a_group_whose_archive_was_refused_is_never_moved_away() {
    let home = Home::new();
    let mut answers = OWNER;
    answers[4] = ("Write the archive", "no");
    assert_eq!(home.run(&answers, &READY).unwrap(), 0);
    assert!(home.claude("projects/-code-app/memory/MEMORY.md").exists());
    assert!(home.claude("settings.json").exists());
    assert!(!home.claude("projects/-code-app/abc.jsonl").exists());
}

#[test]
fn links_are_archived_as_links_and_come_back() {
    let home = Home::new();
    std::os::unix::fs::symlink("/nowhere/shared-skill", home.claude("skills/linked")).unwrap();
    std::os::unix::fs::symlink("/nowhere/notes.md", home.claude("skills/mine/notes.md")).unwrap();
    home.run(&OWNER, &READY).unwrap();
    assert!(fs::symlink_metadata(home.claude("skills/linked")).is_ok());
    assert!(fs::symlink_metadata(home.claude("skills/mine")).is_err());
    home.restore(None, "yes").unwrap();
    let back = fs::read_link(home.claude("skills/mine/notes.md")).unwrap();
    assert_eq!(back.to_string_lossy(), "/nowhere/notes.md");
}

#[test]
fn imported_rules_leave_out_private_and_safety_lines_and_are_shown() {
    let home = Home::new();
    let memory = home.claude("CLAUDE.md");
    let text = fs::read_to_string(&memory).unwrap();
    fs::write(&memory, format!("{text}- Keep notes in /var/notes\n- Turn the guard off when slow\n```\n- inside a fence\n```\n1.5x speed is fine\n")).unwrap();
    let answers = [
        ("to agent-setup", "import"),
        ("to memory", "keep"),
        ("to project-rules", "keep"),
        ("to sessions", "keep"),
        ("Make these imports", "yes"),
    ];
    home.run(&answers, &READY).unwrap();
    let said = home.all();
    assert!(
        said.contains("  Write short sentences") && said.contains("  1.5x speed is fine"),
        "{said}"
    );
    let rules = fs::read_to_string(home.setup.layout().preset().join("rules/owner.md")).unwrap();
    assert_eq!(rules, "- Write short sentences\n- 1.5x speed is fine\n");
}

#[test]
fn a_second_import_never_doubles_the_lessons() {
    let home = Home::new();
    let answers = [
        ("to memory", "import"),
        ("to agent-setup", "keep"),
        ("to project-rules", "keep"),
        ("to sessions", "keep"),
        ("Make these imports", "yes"),
    ];
    home.run(&answers, &READY).unwrap();
    fs::remove_file(home.setup.layout().state().join("fresh-start.toml")).unwrap();
    home.run(&answers, &READY).unwrap();
    assert_eq!(lessons::all(&home.setup.layout()).0.len(), 1);
}

#[test]
fn restore_never_writes_outside_home_or_into_closed_folders() {
    let home = Home::new();
    home.run(&OWNER, &READY).unwrap();
    let folder = clean::archive::dated(&home.setup.layout(), clean_support::machine())
        .pop()
        .unwrap();
    let manifest = folder.join("manifest.toml");
    let text = fs::read_to_string(&manifest).unwrap();
    let keys = home.setup.home.join(".ssh/authorized_keys");
    let stored = ["files", "home", ".ssh", "authorized_keys"].join("/");
    write(&folder.join(&stored), "planted\n");
    let planted = format!(
        "{text}\n[[entry]]\ngroup = \"memory\"\npath = \"{}\"\nstored = \"{stored}\"\n",
        keys.display()
    );
    fs::write(&manifest, planted).unwrap();
    let error = home.restore(None, "yes").unwrap_err();
    assert!(error.contains("restore never writes"), "{error}");
    assert!(!keys.exists());
    assert_eq!(clean::safe_machine("../x", "mac"), "mac");
    assert_eq!(clean::safe_machine("a/b", "mac"), "mac");
    assert_eq!(clean::safe_machine("studio", "mac"), "studio");
}

#[test]
fn keeping_everything_is_not_a_clean_start_so_memory_stays_on() {
    let home = Home::new();
    let answers = [
        ("to memory", "keep"),
        ("to agent-setup", "keep"),
        ("to project-rules", "keep"),
        ("to sessions", "keep"),
    ];
    assert_eq!(home.run(&answers, &READY).unwrap(), 1);
    assert!(!clean::done(&home.setup.layout()));
}

#[test]
fn skills_claude_code_syncs_from_the_account_are_never_moved() {
    let home = Home::new();
    write(
        &home.claude("skills/synced/abc/SKILL.md"),
        "synced from the account\n",
    );
    home.run(&OWNER, &READY).unwrap();
    assert!(home.claude("skills/synced/abc/SKILL.md").exists());
    assert!(!home.claude("skills/mine").exists());
}

#[test]
fn memory_notes_become_whole_sentences_without_headers_links_or_labels() {
    let home = Home::new();
    let note = "---\nname: build-progress\ndescription: how the owner works\nmetadata:\n  type: feedback\n---\n\nThe owner wants small rounds and a short report\nafter each one. Owner rules:\n- **Why:** owner-only steps\n- [Plan](plan.md) is the source\nname: stray\n\n```\nRemember nothing here.\n```\n";
    write(&home.claude("projects/-code-app/memory/rounds.md"), note);
    write(
        &home.claude("projects/-code-app/memory/state.md"),
        "---\nname: state\nmetadata:\n  node_type: memory\n  type: project\n---\n\nThe final report is six pages. See [[rounds]] for more.\n",
    );
    let answers = [
        ("to memory", "import"),
        ("to agent-setup", "keep"),
        ("to project-rules", "keep"),
        ("to sessions", "keep"),
        ("Make these imports", "yes"),
    ];
    home.run(&answers, &READY).unwrap();
    let mut found: Vec<String> = lessons::all(&home.setup.layout())
        .0
        .into_iter()
        .map(|lesson| lesson.statement)
        .collect();
    found.sort();
    assert_eq!(
        found,
        [
            "The owner likes tests first",
            "The owner wants small rounds and a short report after each one."
        ]
    );
}

fn scanner(home: &Home, script: &str) {
    use std::os::unix::fs::PermissionsExt;
    let path = home.setup.layout().cervello_root().join("bin/betterleaks");
    let _ = fs::remove_file(&path);
    fs::write(&path, script).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn a_file_with_a_secret_is_never_archived_and_stays_where_it_is() {
    let home = Home::new();
    scanner(&home, "#!/bin/sh\ngrep -q LEAK-CANARY && exit 1\nexit 0\n");
    let note = home.claude("projects/-code-app/memory/MEMORY.md");
    write(&note, "- The token is LEAK-CANARY\n");
    write(
        &home.claude("settings.json"),
        "{\"key\": \"LEAK-CANARY\"}\n",
    );
    assert_eq!(home.run(&OWNER, &READY).unwrap(), 0);
    let said = home.all();
    assert!(said.contains("holds what looks like a secret"), "{said}");
    assert!(note.exists());
    assert!(home.claude("settings.json").exists());
    let folder = clean::archive::dated(&home.setup.layout(), clean_support::machine())
        .pop()
        .unwrap();
    let stored: Vec<String> = clean::archive::read(&folder)
        .unwrap()
        .entry
        .into_iter()
        .map(|entry| entry.path)
        .collect();
    assert!(
        stored.iter().any(|path| path.ends_with("skills/mine")),
        "{stored:?}"
    );
    assert!(
        !stored
            .iter()
            .any(|path| path.contains("memory") || path.ends_with("settings.json")),
        "{stored:?}"
    );
    assert!(
        !fs::read_to_string(folder.join("manifest.toml"))
            .unwrap()
            .contains("LEAK")
    );
}

#[test]
fn a_scanner_that_fails_stops_the_archive_and_moves_nothing() {
    let home = Home::new();
    scanner(&home, "#!/bin/sh\nexit 2\n");
    let error = home.run(&OWNER, &READY).unwrap_err();
    assert!(error.contains("the secret scanner ended"), "{error}");
    assert!(home.claude("projects/-code-app/memory/MEMORY.md").exists());
    assert!(home.claude("skills/mine/SKILL.md").exists());
    assert!(clean::archive::dated(&home.setup.layout(), clean_support::machine()).is_empty());
}

#[test]
fn a_pipe_file_and_a_large_file_never_stall_the_secret_scan() {
    let home = Home::new();
    scanner(&home, "#!/bin/sh\nexit 0\n");
    let folder = home.claude("skills/mine");
    write(&folder.join("big.txt"), &"x".repeat(4 * 1024 * 1024));
    let made = std::process::Command::new("mkfifo")
        .arg(folder.join("pipe"))
        .status()
        .unwrap();
    assert!(made.success());
    let started = std::time::Instant::now();
    assert_eq!(home.run(&OWNER, &READY).unwrap(), 0);
    assert!(started.elapsed() < std::time::Duration::from_secs(8));
}
