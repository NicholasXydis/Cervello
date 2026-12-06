#![cfg(unix)]

mod clean_support;
mod install_support;

use std::cell::RefCell;
use std::path::Path;

use cervello::install::clean;
use cervello::install::probe::Probe;
use clean_support::{Home, machine, write};
use install_support::READY;

fn offered(home: &Home) -> (Vec<(String, String)>, String) {
    let asked_for = RefCell::new(Vec::new());
    let said = RefCell::new(Vec::new());
    let say = |text: &str| said.borrow_mut().push(text.to_string());
    let ask = |question: &str, default: &str| {
        asked_for
            .borrow_mut()
            .push((question.to_string(), default.to_string()));
        "keep".to_string()
    };
    let asked = clean::Asked {
        say: &say,
        ask: &ask,
        probe: &READY,
        machine: machine(),
        now: 1_764_756_000,
    };
    assert_eq!(clean::run(&home.setup.layout(), &asked).unwrap(), 1);
    (asked_for.into_inner(), said.into_inner().join("\n"))
}

fn default_of(found: &[(String, String)], group: &str) -> String {
    let question = format!("What happens to {group},");
    found
        .iter()
        .find(|(asked, _)| asked.starts_with(&question))
        .map(|(_, default)| default.clone())
        .unwrap_or_else(|| panic!("{group} was not asked about"))
}

#[test]
fn without_a_preset_memory_is_imported_and_agent_setup_archived() {
    let home = Home::new();
    let (found, said) = offered(&home);
    assert_eq!(found.len(), 4, "{found:?}");
    assert_eq!(default_of(&found, "memory"), "import");
    assert_eq!(default_of(&found, "agent-setup"), "archive");
    assert_eq!(default_of(&found, "project-rules"), "keep");
    assert_eq!(default_of(&found, "sessions"), "keep");
    assert!(
        !said.contains("keep cannot go with another choice"),
        "{said}"
    );
    for line in [
        "  memory, 1 items",
        "  project-rules, 1 items",
        "  agent-setup, 4 items",
        "  sessions, 1 items",
        "are not built yet and stay as they are",
    ] {
        assert!(said.contains(line), "{line} not in {said}");
    }
}

#[test]
fn a_preset_sets_the_defaults_and_only_importable_groups_get_import() {
    let home = Home::new();
    write(
        &home.setup.layout().preset().join("fresh-start.toml"),
        "archive = [\"memory\", \"sessions\"]\nimport = [\"memory\", \"sessions\"]\nremove = [\"sessions\", \"agent-setup\"]\n",
    );
    let (found, _) = offered(&home);
    assert_eq!(default_of(&found, "memory"), "archive, import");
    assert_eq!(default_of(&found, "sessions"), "archive, remove");
    assert_eq!(default_of(&found, "agent-setup"), "remove");
    assert_eq!(default_of(&found, "project-rules"), "keep");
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

const KEEP_ALL: [(&str, &str); 4] = [
    ("to memory", "keep"),
    ("to agent-setup", "keep"),
    ("to project-rules", "keep"),
    ("to sessions", "keep"),
];

fn with(answers: &[(&'static str, &'static str)]) -> Vec<(&'static str, &'static str)> {
    let mut all: Vec<(&str, &str)> = answers.to_vec();
    all.extend(KEEP_ALL);
    all.extend([
        ("Write the archive", "yes"),
        ("Make these imports", "yes"),
        ("Type remove", "remove"),
    ]);
    all
}

#[test]
fn an_open_session_stops_an_archive_or_a_removal_but_not_an_import() {
    for answers in [[("to agent-setup", "archive")], [("to sessions", "remove")]] {
        let home = Home::new();
        assert_eq!(home.run(&with(&answers), &Busy).unwrap(), 1);
        assert!(home.all().contains("Close every session"), "{answers:?}");
    }
    let home = Home::new();
    home.run(&with(&[("to memory", "import")]), &Busy).unwrap();
    assert!(
        !home.all().contains("Close every session"),
        "{}",
        home.all()
    );
}

#[test]
fn one_archived_group_is_counted_as_one_group() {
    let home = Home::new();
    assert_eq!(
        home.run(&with(&[("to agent-setup", "archive")]), &READY)
            .unwrap(),
        0
    );
    assert!(home.all().contains("1 group archived"), "{}", home.all());
}

#[test]
fn a_machine_name_that_hides_or_breaks_a_path_is_replaced() {
    for bad in ["", ".hidden", "a\tb", "a:b", "a\\b"] {
        assert_eq!(clean::safe_machine(bad, "mac"), "mac", "{bad:?}");
    }
}

#[test]
fn a_group_with_nothing_in_it_is_not_asked_about() {
    let home = Home::new();
    std::fs::remove_file(home.claude("projects/-code-app/abc.jsonl")).unwrap();
    let (found, said) = offered(&home);
    assert_eq!(found.len(), 3, "{found:?}");
    assert!(
        !found
            .iter()
            .any(|(question, _)| question.contains("to sessions")),
        "{found:?}"
    );
    assert!(!said.contains("  sessions,"), "{said}");
}
