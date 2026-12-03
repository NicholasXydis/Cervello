use cervello_core::lessons::{self, Lesson};
use cervello_core::models::Layout;
use serde_json::json;

const USAGE: &str = "Use cervello lessons list, lessons approve <id> or --all, lessons reject <id> or lessons remove <id>";

fn line(lesson: &Lesson) -> String {
    format!(
        "{}  {}  {}  {}",
        lesson.id, lesson.status, lesson.scope, lesson.statement
    )
}

fn list(layout: &Layout) -> String {
    let (found, damaged) = lessons::all(layout);
    let mut lines: Vec<String> = found.iter().map(line).collect();
    if lines.is_empty() {
        lines.push(
            "No lessons yet. Say remember or from now on in a session to add one".to_string(),
        );
    }
    lines.extend(
        damaged
            .iter()
            .map(|path| format!("{path}:1 is damaged and is skipped, fix it or remove it")),
    );
    lines.join("\n")
}

fn known(layout: &Layout, id: &str) -> Result<Lesson, String> {
    lessons::find(layout, id)
        .ok_or_else(|| format!("{id} is not a lesson. Run cervello lessons list to see the ids"))
}

fn logged(layout: &Layout, kind: &str, id: &str, now: u64) -> Result<(), String> {
    let at = cervello_core::clock::stamp(now);
    lessons::event(
        layout,
        &cervello_core::clock::day(now),
        &json!({"kind": "event", "session": "owner", "type": kind, "text": id, "at": at}),
    )
}

fn approve(layout: &Layout, lesson: &mut Lesson, now: u64) -> Result<bool, String> {
    if lesson.status == "active" {
        return Ok(false);
    }
    lesson.status = "active".to_string();
    lessons::save(layout, lesson)?;
    logged(layout, "approve", &lesson.id, now)?;
    Ok(true)
}

fn changed(layout: &Layout, text: String) -> Result<String, String> {
    match lessons::render(layout) {
        Ok(()) => Ok(text),
        Err(error) => Ok(format!("{text}. The vault note was not updated, {error}")),
    }
}

pub fn run(layout: &Layout, words: &[&str], now: u64) -> Result<String, String> {
    match words {
        [] | ["list"] => Ok(list(layout)),
        ["approve", "--all"] => {
            let (found, _) = lessons::all(layout);
            let mut count = 0;
            for mut lesson in found {
                if approve(layout, &mut lesson, now)? {
                    count += 1;
                }
            }
            changed(layout, format!("{count} lessons approved"))
        }
        ["approve", id] => {
            let mut lesson = known(layout, id)?;
            if approve(layout, &mut lesson, now)? {
                changed(layout, format!("Lesson {id} is active"))
            } else {
                Ok(format!("Lesson {id} was already active, nothing changed"))
            }
        }
        ["reject", id] => {
            let lesson = known(layout, id)?;
            if lesson.status == "active" {
                return Err(format!(
                    "Lesson {id} is already active. Use cervello lessons remove {id} to drop it"
                ));
            }
            lessons::remove(layout, id)?;
            logged(layout, "reject", id, now)?;
            changed(layout, format!("Lesson {id} is rejected and removed"))
        }
        ["remove", id] => {
            known(layout, id)?;
            lessons::remove(layout, id)?;
            logged(layout, "remove", id, now)?;
            changed(layout, format!("Lesson {id} is removed"))
        }
        _ => Err(USAGE.to_string()),
    }
}
