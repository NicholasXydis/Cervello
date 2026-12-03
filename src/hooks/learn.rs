use std::fs;

use cervello_core::lesson_words::{self, Heard, LIMIT, Words};
use cervello_core::lessons::{self, Lesson};
use cervello_core::models::Layout;
use cervello_core::{clock, personal};
use serde_json::{Value, json};

use super::text;

const EVIDENCE: usize = 200;

pub fn words(layout: &Layout) -> Words {
    let folder = layout.current().join("policy").join("words");
    let mut found = Vec::new();
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        if let Ok(words) = cervello_core::files::read_toml::<Words>(&entry.path()) {
            found.push(words);
        }
    }
    lesson_words::merge(&found)
}

fn answer(shown: &str, context: &str) -> String {
    json!({
        "systemMessage": shown,
        "hookSpecificOutput": {
            "hookEventName": "UserPromptSubmit",
            "additionalContext": context,
        }
    })
    .to_string()
}

fn evidence(session: &str, prompt: &str) -> String {
    let short: String = prompt.chars().take(EVIDENCE).collect();
    format!("session {session}, prompt {short}")
}

fn refusal(statement: &str, layout: &Layout) -> Option<String> {
    let length = statement
        .strip_suffix('.')
        .unwrap_or(statement)
        .chars()
        .count();
    if length > LIMIT {
        return Some(answer(
            &format!(
                "Cervello did not save that lesson, it has {length} characters and the limit is {LIMIT}. Claude will ask you for a shorter one"
            ),
            &format!(
                "The owner asked Cervello to remember this, but it has {length} characters and a lesson holds at most {LIMIT}. Show it back to the owner and ask for a shorter version they can say with remember again: {statement}"
            ),
        ));
    }
    let values = personal::values(
        &layout.home,
        personal::login(&layout.home),
        &personal::files(layout),
    );
    if let Some(reason) = lesson_words::refused(statement, &values) {
        return Some(answer(
            &format!("Cervello did not save that lesson, {reason}"),
            &format!(
                "Cervello did not save the lesson the owner asked for, because {reason}. Tell the owner in one line. Settings change with cervello config and rules with cervello rules, which the owner runs."
            ),
        ));
    }
    None
}

fn scope(event: &Value, layout: &Layout, statement: &str, day: &str) -> String {
    if lesson_words::for_project(statement) {
        let (name, class) = super::start::project(layout, text(event, "cwd"), day);
        if class == "unknown" {
            "global".to_string()
        } else {
            format!("project:{name}")
        }
    } else {
        "global".to_string()
    }
}

pub fn run(event: &Value, layout: &Layout, now: u64) -> Result<String, String> {
    let prompt = text(event, "prompt");
    let Heard::Lesson(statement) = lesson_words::heard(prompt, &words(layout)) else {
        return Ok(String::new());
    };
    if let Some(refusal) = refusal(&statement, layout) {
        return Ok(refusal);
    }
    let day = clock::day(now);
    let scope = scope(event, layout, &statement, &day);
    let session = text(event, "session_id");
    let lesson = Lesson {
        id: lessons::new_id(layout, &day, &format!("{session}\0{statement}\0{now}")),
        lane: 1,
        scope,
        category: lesson_words::category(&statement).to_string(),
        statement: statement.clone(),
        evidence: evidence(session, &statement),
        status: "active".to_string(),
        created: clock::stamp(now),
        uses: 0,
    };
    lessons::save(layout, &lesson)?;
    lessons::event(
        layout,
        &day,
        &json!({"kind": "event", "session": session, "type": "lesson", "text": lesson.id, "at": lesson.created}),
    )?;
    let rendered = lessons::render(layout);
    let mut context = format!(
        "Cervello saved lesson {} for {}: {statement} It loads at the start of each new session.",
        lesson.id, lesson.scope
    );
    if let Err(error) = rendered {
        context.push_str(&format!(" The vault note was not updated, {error}."));
    }
    Ok(answer(
        &format!("Cervello saved lesson {}: {statement}", lesson.id),
        &context,
    ))
}
