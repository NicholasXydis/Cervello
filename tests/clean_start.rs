#![cfg(unix)]

mod clean_support;
mod install_support;

use std::fs;
use std::path::{Path, PathBuf};

use cervello::install::clean;
use cervello::install::probe::Probe;
use cervello_core::lessons;
use clean_support::{Home, OWNER};
use install_support::READY;

#[test]
fn t1_13_a_clean_start_archive_restores_with_one_command() {
    let home = Home::new();
    let cervello_skills: Vec<PathBuf> = fs::read_dir(home.claude("skills"))
        .unwrap()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| !path.ends_with("mine"))
        .collect();
    assert_eq!(home.run(&OWNER, &READY).unwrap(), 0, "{}", home.all());
    assert!(!home.claude("projects/-code-app/memory").exists());
    assert!(!home.claude("projects/-code-app/abc.jsonl").exists());
    assert!(!home.claude("settings.json").exists());
    assert!(!home.claude("skills/mine").exists() && !home.claude("agents/old.md").exists());
    assert!(cervello_skills.iter().all(|path| path.exists()));
    let memory = fs::read_to_string(home.claude("CLAUDE.md")).unwrap();
    assert!(
        memory.contains("/.cervello/releases/") && !memory.contains("short sentences"),
        "{memory}"
    );
    assert!(!home.own.join("CLAUDE.md").exists());
    assert_eq!(
        fs::read_to_string(home.own.join("AGENTS.md")).unwrap(),
        "Use tabs\n"
    );
    assert_eq!(
        fs::read_to_string(home.shared.join("CLAUDE.md")).unwrap(),
        "Their rules\n"
    );
    let trash = clean::archive::trash(&home.setup.home).unwrap();
    assert!(trash.read_dir().unwrap().count() > 0);
    assert!(clean::done(&home.setup.layout()));
    assert_eq!(home.restore(None, "yes").unwrap(), 0, "{}", home.all());
    assert_eq!(
        fs::read_to_string(home.claude("settings.json")).unwrap(),
        "{\"theme\": \"dark\"}\n"
    );
    assert!(home.claude("projects/-code-app/memory/MEMORY.md").exists());
    assert!(home.claude("skills/mine/SKILL.md").exists());
    assert_eq!(
        fs::read_to_string(home.own.join("CLAUDE.md")).unwrap(),
        "Use tabs\n"
    );
    let memory = fs::read_to_string(home.claude("CLAUDE.md")).unwrap();
    assert!(
        memory.contains("/.cervello/releases/") && memory.contains("- Write short sentences"),
        "{memory}"
    );
    assert!(!home.claude("projects/-code-app/abc.jsonl").exists());
}

#[test]
fn t1_32_the_import_makes_lessons_and_agents_files_only_after_a_preview() {
    let home = Home::new();
    let layout = home.setup.layout();
    let answers = [
        ("to memory", "import"),
        ("to project-rules", "import"),
        ("to agent-setup", "import"),
        ("to sessions", "keep"),
        ("Make these imports", "no"),
    ];
    home.run(&answers, &READY).unwrap();
    let said = home.all();
    assert!(
        said.contains("1 memory notes become lessons") && said.contains("2 lines are skipped"),
        "{said}"
    );
    assert!(
        said.contains("AGENTS.md gets your old project rules") && said.contains("+Use tabs"),
        "{said}"
    );
    assert!(lessons::all(&layout).0.is_empty());
    assert!(!home.own.join("AGENTS.md").exists());
    assert!(!layout.preset().join("rules/owner.md").exists());
    assert!(!clean::done(&layout));
    let mut yes = answers;
    yes[4] = ("Make these imports", "yes");
    home.run(&yes, &READY).unwrap();
    let (found, _) = lessons::all(&layout);
    assert_eq!(found.len(), 1);
    assert_eq!(
        (found[0].statement.as_str(), found[0].status.as_str()),
        ("The owner likes tests first", "pending")
    );
    assert_eq!(
        fs::read_to_string(home.own.join("AGENTS.md")).unwrap(),
        "Use tabs\n"
    );
    assert_eq!(
        fs::read_to_string(home.own.join("CLAUDE.md")).unwrap(),
        "Use tabs\n"
    );
    assert_eq!(
        fs::read_to_string(layout.preset().join("rules/owner.md")).unwrap(),
        "- Write short sentences\n"
    );
    assert!(home.claude("settings.json").exists());
}

#[test]
fn a_no_to_the_archive_or_a_wrong_word_moves_nothing() {
    let home = Home::new();
    let mut answers = OWNER;
    answers[4] = ("Write the archive", "no");
    answers[6] = ("Type remove", "yes");
    home.run(&answers, &READY).unwrap();
    assert!(home.claude("settings.json").exists());
    assert!(home.claude("projects/-code-app/memory").exists());
    assert!(home.claude("projects/-code-app/abc.jsonl").exists());
    assert!(home.own.join("CLAUDE.md").exists());
    assert!(!home.setup.vault.join("Archive").exists());
    assert!(home.all().contains("Nothing moved to the Trash"));
}

struct Busy;

impl Probe for Busy {
    fn run(&self, program: &str, _args: &[&str]) -> Option<(i32, String)> {
        (program == "pgrep").then(|| (0, "123".to_string()))
    }
    fn read(&self, _path: &Path) -> Option<String> {
        None
    }
    fn exists(&self, _path: &Path) -> bool {
        false
    }
    fn found(&self, _program: &str) -> bool {
        true
    }
}

#[test]
fn nothing_moves_while_a_claude_code_session_is_open() {
    let home = Home::new();
    assert_eq!(home.run(&OWNER, &Busy).unwrap(), 1);
    assert!(home.all().contains("Close every session"));
    assert!(
        home.claude("settings.json").exists() && home.claude("projects/-code-app/memory").exists()
    );
    assert!(!home.setup.vault.join("Archive").exists());
    assert!(!clean::done(&home.setup.layout()));
}

#[test]
fn a_wrong_answer_is_asked_again_and_then_kept() {
    for answer in ["import", "keep, remove", "shred", "archive"] {
        let home = Home::new();
        let answers = [
            ("to sessions", answer),
            ("to memory", "keep"),
            ("to agent-setup", "keep"),
            ("to project-rules", "keep"),
        ];
        assert_eq!(home.run(&answers, &READY).unwrap(), 1, "{answer}");
        assert_eq!(
            home.all().matches("sessions stays as it is").count(),
            3,
            "{answer}"
        );
        assert!(home.claude("projects/-code-app/abc.jsonl").exists());
        assert!(!clean::done(&home.setup.layout()), "{answer}");
    }
}
