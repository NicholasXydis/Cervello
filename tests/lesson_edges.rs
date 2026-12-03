#![cfg(all(unix, feature = "test-root"))]

mod hooks_root;

use std::collections::BTreeMap;
use std::fs;

use cervello_core::lesson_words::{self, Heard, Words};
use cervello_core::lessons;
use hooks_root::Root;
use serde_json::{Value, json};

fn words() -> Words {
    toml::from_str(&fs::read_to_string("policy/words/en.toml").unwrap()).unwrap()
}

fn said(root: &Root, text: &str) -> Value {
    let event = json!({"hook_event_name": "UserPromptSubmit", "session_id": "s1", "prompt": text, "cwd": root.path("{proj}")});
    let (_, out) = root.run("hook", &event.to_string(), &BTreeMap::new());
    serde_json::from_str(&out).unwrap_or(Value::Null)
}

fn ready() -> Root {
    let root = Root::new();
    root.write(
        "{home}/.cervello/releases/current/policy/words/en.toml",
        &fs::read_to_string("policy/words/en.toml").unwrap(),
    );
    root
}

#[test]
fn a_lesson_of_exactly_one_hundred_characters_typed_without_a_stop_is_saved() {
    let root = ready();
    let body = format!("Keep {}", "x".repeat(95));
    assert_eq!(body.chars().count(), 100);
    let answer = said(&root, &format!("Remember {body}"));
    assert!(
        answer["systemMessage"]
            .as_str()
            .unwrap()
            .contains("saved lesson"),
        "{answer}"
    );
    let longer = said(&root, &format!("Remember {body}y"));
    assert!(
        longer["systemMessage"]
            .as_str()
            .unwrap()
            .contains("did not save"),
        "{longer}"
    );
}

#[test]
fn a_trigger_deep_in_a_pasted_text_or_a_code_block_is_not_a_lesson() {
    for prompt in [
        "Here is the log. It failed. Then it retried. Remember to check the cache.",
        "Look at this:\n```\nRemember to rotate the keys\n```",
        "> Remember to rotate the keys\nwhat does that mean",
    ] {
        assert_eq!(
            lesson_words::heard(prompt, &words()),
            Heard::Nothing,
            "{prompt}"
        );
    }
    assert_eq!(
        lesson_words::heard("Remember to edit config/app.toml first", &words()),
        Heard::Lesson("Edit config/app.toml first.".to_string())
    );
    assert!(lesson_words::refused("Edit config/app.toml first.", &[]).is_some());
}

#[test]
fn a_lesson_file_whose_name_is_not_its_id_is_treated_as_damaged() {
    let root = ready();
    said(&root, "Remember to write the test first.");
    let layout = cervello_core::paths::test_root(root.base());
    let (found, _) = lessons::all(&layout);
    let original = lessons::folder(&layout).join(format!("{}.toml", found[0].id));
    fs::copy(
        &original,
        lessons::folder(&layout).join("2026-01-01-aaaa.toml"),
    )
    .unwrap();
    let (found, damaged) = lessons::all(&layout);
    assert_eq!((found.len(), damaged.len()), (1, 1));
}
