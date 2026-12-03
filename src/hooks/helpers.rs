use cervello_core::clock;
use cervello_core::models::{Layout, Record};
use cervello_core::state::State;
use serde_json::Value;

use super::text;

struct Slots {
    pending: Vec<String>,
    running: Vec<String>,
}

fn change(
    layout: &Layout,
    session: &str,
    now: u64,
    edit: impl FnOnce(&mut Slots),
) -> Result<(), String> {
    State::new(layout.state())
        .update::<Record, _>("helpers", session, |previous| {
            let mut slots = match previous {
                Some(Record::Helpers {
                    pending, running, ..
                }) => Slots { pending, running },
                _ => Slots {
                    pending: Vec::new(),
                    running: Vec::new(),
                },
            };
            edit(&mut slots);
            Record::Helpers {
                session: session.to_string(),
                pending: slots.pending,
                running: slots.running,
                at: clock::stamp(now),
            }
        })
        .map(|_| ())
        .map_err(|error| error.to_string())
}

pub fn reset(layout: &Layout, session: &str, now: u64) -> Result<(), String> {
    change(layout, session, now, |slots| {
        slots.pending.clear();
        slots.running.clear();
    })
}

pub fn clear_pending(layout: &Layout, session: &str, now: u64) -> Result<(), String> {
    change(layout, session, now, |slots| slots.pending.clear())
}

pub fn release(layout: &Layout, session: &str, task: &str, now: u64) -> Result<(), String> {
    change(layout, session, now, |slots| {
        slots.running.retain(|id| id != task)
    })
}

pub fn unreserve(layout: &Layout, session: &str, call: &str, now: u64) -> Result<(), String> {
    change(layout, session, now, |slots| {
        slots.pending.retain(|id| id != call)
    })
}

fn still_running(tasks: &[Value]) -> Vec<String> {
    tasks
        .iter()
        .filter(|task| text(task, "type") == "subagent" && text(task, "status") == "running")
        .map(|task| text(task, "id").to_string())
        .collect()
}

pub fn run(event: &Value, layout: &Layout, now: u64) -> Result<(), String> {
    let session = text(event, "session_id");
    let agent = text(event, "agent_id").to_string();
    let named = !text(event, "agent_type").is_empty();
    match text(event, "hook_event_name") {
        "SubagentStart" if named => change(layout, session, now, |slots| {
            if !slots.running.contains(&agent) {
                if !slots.pending.is_empty() {
                    slots.pending.remove(0);
                }
                slots.running.push(agent);
            }
        }),
        "SubagentStop" if named => change(layout, session, now, |slots| {
            slots.running.retain(|id| *id != agent);
        }),
        "Stop" => match event.get("background_tasks").and_then(Value::as_array) {
            Some(tasks) => change(layout, session, now, |slots| {
                slots.pending.clear();
                slots.running = still_running(tasks);
            }),
            None => Ok(()),
        },
        _ => Ok(()),
    }
}
