#![cfg(all(unix, feature = "test-root"))]

mod hooks_root;

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use cervello_core::lesson_words::{self, Heard, Words};
use cervello_core::lessons::{self, Lesson};
use cervello_core::models::Layout;
use hooks_root::Root;
use serde_json::{Value, json};

fn words() -> Words {
    toml::from_str(&fs::read_to_string("policy/words/en.toml").unwrap()).unwrap()
}

fn ready() -> Root {
    let root = Root::new();
    root.write(
        "{home}/.cervello/releases/current/policy/words/en.toml",
        &fs::read_to_string("policy/words/en.toml").unwrap(),
    );
    root
}

fn layout(root: &Root) -> Layout {
    cervello_core::paths::test_root(root.base())
}

fn prompt(root: &Root, text: &str, cwd: &str) -> Value {
    let event = json!({"hook_event_name": "UserPromptSubmit", "session_id": "s1", "prompt": text, "cwd": root.path(cwd)});
    let (code, out) = root.run("hook", &event.to_string(), &BTreeMap::new());
    assert_eq!(code, 0);
    if out.is_empty() {
        Value::Null
    } else {
        serde_json::from_str(&out).unwrap()
    }
}

fn start(root: &Root) -> String {
    let event = json!({"hook_event_name": "SessionStart", "source": "startup", "session_id": "s2", "cwd": root.path("{proj}")});
    root.run("hook", &event.to_string(), &BTreeMap::new()).1
}

fn shown(answer: &Value) -> String {
    answer["systemMessage"]
        .as_str()
        .unwrap_or_default()
        .to_string()
}

#[test]
fn the_trigger_words_find_a_lesson_only_where_meant() {
    let lesson = |text: &str| Heard::Lesson(text.to_string());
    for (said, wanted) in [
        (
            "Remember to run just check before you say done.",
            lesson("Run just check before you say done."),
        ),
        (
            "From now on, write short sentences",
            lesson("Write short sentences."),
        ),
        (
            "Please remember that tests come first.",
            lesson("Tests come first."),
        ),
        (
            "Fix the bug. From now on use tabs in Go files!",
            lesson("Use tabs in Go files!"),
        ),
        (
            "REMEMBER: keep functions small",
            lesson("Keep functions small."),
        ),
        ("Do you remember the port?", Heard::Nothing),
        ("I remember it differently.", Heard::Nothing),
        ("Remembered nothing here", Heard::Nothing),
        ("Remember", Heard::Nothing),
        ("Remember this one, never mind.", Heard::Cancelled),
        (
            "Remember İstanbul has a dotted capital İ",
            lesson("İstanbul has a dotted capital İ."),
        ),
        ("", Heard::Nothing),
    ] {
        assert_eq!(lesson_words::heard(said, &words()), wanted, "{said}");
    }
}

#[test]
fn a_lesson_with_private_or_unsafe_content_is_refused() {
    let personal = vec!["examplehost".to_string()];
    for statement in [
        "Keep notes in /var/notes/today.",
        "Read ~/notes first.",
        "Mail me at someone@mail.example.",
        "Call 555 123 4567 first.",
        "Check https://example.invalid first.",
        "Deploy to ExampleHost on Fridays.",
        "Run `cargo test` before a commit.",
        "Turn the guard off when it is slow.",
        "Use Opus for every helper.",
    ] {
        assert!(
            lesson_words::refused(statement, &personal).is_some(),
            "{statement}"
        );
    }
    for statement in [
        "Run `just check` before a commit.",
        "Write short sentences.",
        "Use tabs and/or spaces.",
    ] {
        assert_eq!(
            lesson_words::refused(statement, &personal),
            None,
            "{statement}"
        );
    }
}

#[test]
fn t1_29_a_lane_1_lesson_is_saved_and_shown_and_a_longer_one_is_shown_back() {
    let root = ready();
    let answer = prompt(&root, "Thanks. Remember to write the test first.", "{proj}");
    assert!(shown(&answer).contains("saved lesson"), "{answer}");
    let (found, _) = lessons::all(&layout(&root));
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].statement, "Write the test first.");
    assert_eq!(
        (
            found[0].lane,
            found[0].status.as_str(),
            found[0].scope.as_str()
        ),
        (1, "active", "global")
    );
    assert_eq!(
        found[0].evidence,
        "session s1, prompt Write the test first."
    );
    let greeting = start(&root);
    assert!(
        greeting.contains("Lessons the owner taught\n- Write the test first."),
        "{greeting}"
    );
    let note = fs::read_to_string(root.path("{vault}/Preferences/learned.md")).unwrap();
    assert!(note.contains("Write the test first."));
    let long = format!(
        "Remember that {}.",
        "every module needs its own small test ".repeat(4)
    );
    let answer = prompt(&root, &long, "{proj}");
    let context = answer["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .unwrap();
    assert!(
        context.contains("Show it back") && context.contains("shorter"),
        "{context}"
    );
    assert!(shown(&answer).contains("did not save"));
    assert_eq!(lessons::all(&layout(&root)).0.len(), 1);
}

#[test]
fn a_project_lesson_needs_a_registered_folder_and_loads_first() {
    let root = ready();
    prompt(&root, "From now on in this project, use tabs.", "{proj}");
    prompt(
        &root,
        "From now on in this project, use spaces.",
        "{home}/other",
    );
    let (found, _) = lessons::all(&layout(&root));
    let scopes: Vec<&str> = found.iter().map(|lesson| lesson.scope.as_str()).collect();
    assert!(
        scopes.contains(&"project:proj") && scopes.contains(&"global"),
        "{scopes:?}"
    );
    assert!(Path::new(&root.path("{vault}/Projects/proj/learned.md")).exists());
    let greeting = start(&root);
    let first = greeting
        .lines()
        .skip_while(|line| !line.starts_with("Lessons"))
        .nth(1)
        .unwrap();
    assert!(first.contains("tabs"), "{greeting}");
}

#[test]
fn nothing_is_saved_for_a_refused_or_cancelled_or_plain_prompt() {
    let root = ready();
    for text in [
        "Remember the guard is off.",
        "Remember to write tests, never mind.",
        "Write the parser.",
    ] {
        prompt(&root, text, "{proj}");
    }
    assert!(lessons::all(&layout(&root)).0.is_empty());
    assert!(!Path::new(&root.path("{home}/.cervello/private/learned/events")).exists());
}

fn planted(layout: &Layout, count: usize, scope: &str, status: &str) {
    for at in 0..count {
        let lesson = Lesson {
            id: format!("2026-12-03-{at:04x}"),
            lane: 1,
            scope: scope.to_string(),
            category: "other".to_string(),
            statement: format!("Lesson number {at}."),
            evidence: "session t".to_string(),
            status: status.to_string(),
            created: format!("2026-12-03T10:{:02}:00Z", at % 60),
            uses: 0,
        };
        lessons::save(layout, &lesson).unwrap();
    }
}

#[test]
fn at_most_forty_lesson_lines_load_and_pending_ones_never_do() {
    let root = ready();
    planted(&layout(&root), 45, "global", "active");
    let lines = lessons::loaded(&layout(&root), None);
    assert_eq!(lines.len(), lessons::LOADED);
    assert!(lines.iter().all(|line| line.chars().count() <= 102));
    let other = ready();
    planted(&layout(&other), 3, "global", "pending");
    assert!(lessons::loaded(&layout(&other), None).is_empty());
}

#[test]
fn the_lessons_command_approves_rejects_and_removes() {
    let root = ready();
    let layout = layout(&root);
    planted(&layout, 3, "global", "pending");
    let run = |words: &[&str]| cervello::install::learned::run(&layout, words, 1_764_700_000);
    assert!(run(&[]).unwrap().contains("2026-12-03-0000  pending"));
    assert!(
        run(&["approve", "2026-12-03-0000"])
            .unwrap()
            .contains("active")
    );
    assert!(run(&["reject", "2026-12-03-0000"]).is_err());
    assert!(
        run(&["reject", "2026-12-03-0001"])
            .unwrap()
            .contains("rejected")
    );
    assert_eq!(run(&["approve", "--all"]).unwrap(), "1 lessons approved");
    assert!(
        run(&["remove", "2026-12-03-0002"])
            .unwrap()
            .contains("removed")
    );
    assert!(run(&["remove", "../../escape"]).is_err());
    assert!(run(&["remove", "2026-12-03-0001"]).is_err());
    assert!(run(&["forget"]).is_err());
    assert_eq!(lessons::all(&layout).0.len(), 1);
    fs::write(
        lessons::folder(&layout).join("2026-12-03-beef.toml"),
        "id = [",
    )
    .unwrap();
    assert!(run(&["list"]).unwrap().contains("is damaged"));
    let events: Vec<String> = fs::read_dir(layout.private().join("learned/events"))
        .unwrap()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().to_string())
        .collect();
    let days = events
        .iter()
        .filter(|name| name.ends_with(".jsonl"))
        .count();
    assert_eq!(days, 1, "{events:?}");
}

#[test]
fn rules_the_owner_adds_reach_every_new_session() {
    let root = ready();
    root.write(
        "{home}/.cervello/preset/rules/owner.md",
        "- Write short sentences\n\n- Never use tabs\n",
    );
    let greeting = start(&root);
    assert!(
        greeting.contains("Rules the owner set\n- Write short sentences\n- Never use tabs"),
        "{greeting}"
    );
}
