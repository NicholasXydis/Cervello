use cervello_core::clock;
use cervello_core::files;
use cervello_core::models::{Layout, Record};
use cervello_core::state::State;

use crate::context::{Context, Event};
use crate::decision::Decision;
use crate::off::root_owned_text;

const INPUT_LIMIT: usize = 200;

pub fn guard_off(layout: &Layout, now: u64) -> bool {
    let state = State::new(layout.state());
    let path = state.path("guard-off", "");
    let Some(text) = root_owned_text(&path) else {
        return false;
    };
    match serde_json::from_str::<Record>(&text) {
        Ok(Record::GuardOff { until, .. }) => clock::parse(&until).is_some_and(|until| until > now),
        _ => false,
    }
}

pub fn reserve_helper(
    layout: &Layout,
    event: &Event,
    limit: usize,
    now: u64,
) -> Result<bool, String> {
    let state = State::new(layout.state());
    if state.path("helpers", &event.session_id).exists()
        && state.read::<Record>("helpers", &event.session_id).is_none()
    {
        return Ok(false);
    }
    let mut granted = false;
    state
        .update::<Record, _>("helpers", &event.session_id, |previous| {
            let (mut pending, running) = match previous {
                Some(Record::Helpers {
                    pending, running, ..
                }) => (pending, running),
                _ => (Vec::new(), Vec::new()),
            };
            if pending.len() + running.len() < limit {
                pending.push(event.tool_use_id.clone());
                granted = true;
            }
            Record::Helpers {
                session: event.session_id.clone(),
                pending,
                running,
                at: clock::stamp(now),
            }
        })
        .map_err(|error| error.to_string())?;
    Ok(granted)
}

fn shown(event: &Event, ctx: &Context, decision: &Decision) -> (String, String, String) {
    let input = event.tool_input.to_string();
    let rewrite = decision.command.clone().unwrap_or_default();
    let all = format!("{input}\n{rewrite}\n{}", decision.reason);
    if !matches!(ctx.scan(&all), Ok(false)) {
        let masked = "<masked>".to_string();
        return (masked.clone(), masked.clone(), masked);
    }
    let cut = |text: &str| text.chars().take(INPUT_LIMIT).collect::<String>();
    (cut(&input), cut(&rewrite), cut(&decision.reason))
}

pub fn log(
    layout: &Layout,
    event: &Event,
    ctx: &Context,
    decision: &Decision,
    now: u64,
    off: bool,
) -> Result<(), String> {
    let kind = decision.kind.name();
    let (input, rewrite, reason) = shown(event, ctx, decision);
    let record = Record::Decision {
        session: event.session_id.clone(),
        tool: event.tool_name.clone(),
        step: decision.step.to_string(),
        decision: if off {
            format!("off {kind}")
        } else {
            kind.to_string()
        },
        reason,
        input,
        rewrite,
        at: clock::stamp(now),
    };
    let line = serde_json::to_string(&record).map_err(|error| error.to_string())?;
    let path = layout
        .state()
        .join("decisions")
        .join(format!("{}.jsonl", clock::day(now)));
    files::append_line(&path, &line).map_err(|error| error.to_string())
}
