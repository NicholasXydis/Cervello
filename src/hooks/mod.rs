mod helpers;
mod learn;
mod shell;
mod start;
mod status;

use std::io::Read;

use cervello_core::models::Layout;
use cervello_core::{clock, files};
use serde_json::Value;

pub use status::status_line;

pub fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or_default()
}

pub fn hook() -> String {
    let layout = cervello_core::paths::resolve().map_err(|error| error.to_string());
    let now = clock::now();
    let result = layout.as_ref().map_err(Clone::clone).and_then(|layout| {
        let mut input = String::new();
        std::io::stdin()
            .read_to_string(&mut input)
            .map_err(|error| format!("the hook event could not be read, {error}"))?;
        let event: Value = serde_json::from_str(&input)
            .map_err(|error| format!("the hook event is not JSON, {error}"))?;
        dispatch(&event, layout, now)
    });
    match result {
        Ok(text) => text,
        Err(message) => {
            report(layout.ok().as_ref(), now, &message);
            String::new()
        }
    }
}

fn dispatch(event: &Value, layout: &Layout, now: u64) -> Result<String, String> {
    let session = text(event, "session_id");
    match text(event, "hook_event_name") {
        "SessionStart" => start::run(event, layout, now),
        "UserPromptSubmit" => {
            helpers::clear_pending(layout, session, now)?;
            learn::run(event, layout, now)
        }
        "PostToolUse" | "PostToolUseFailure" => after_tool(event, layout, now),
        "SubagentStart" | "SubagentStop" | "Stop" => {
            helpers::run(event, layout, now).map(|()| String::new())
        }
        _ => Ok(String::new()),
    }
}

fn after_tool(event: &Value, layout: &Layout, now: u64) -> Result<String, String> {
    let session = text(event, "session_id");
    let failed = text(event, "hook_event_name") == "PostToolUseFailure";
    let input = event.get("tool_input").cloned().unwrap_or_default();
    match text(event, "tool_name") {
        "TaskStop" if !failed => {
            helpers::release(layout, session, text(&input, "task_id"), now)?;
            Ok(String::new())
        }
        "Agent" if failed => {
            helpers::unreserve(layout, session, text(event, "tool_use_id"), now)?;
            Ok(String::new())
        }
        "Bash" if failed => shell::named(event, layout),
        _ => Ok(String::new()),
    }
}

fn report(layout: Option<&Layout>, now: u64, message: &str) {
    let line = format!("{} {message}", clock::stamp(now));
    let logged =
        layout.map(|layout| files::append_line(&layout.state().join("dispatcher.log"), &line));
    if !matches!(logged, Some(Ok(()))) {
        eprintln!("cervello hook error, {message}");
    }
}
