mod load;
pub mod record;

use std::io::Read;

use cervello_core::models::Layout;
use serde_json::{Value, json};

use crate::context::Event;
use crate::decision::{Decision, Kind};

pub fn answer(input: &str, layout: &Layout, now: u64) -> Result<String, String> {
    let event: Event = serde_json::from_str(input)
        .map_err(|error| format!("the hook event is not JSON, {error}"))?;
    if record::guard_off(layout, now) {
        if let Ok(ctx) = load::context(layout, &event, now) {
            let decision = crate::decide(&event, &ctx);
            if logged(&decision) {
                record::log(layout, &event, &ctx, &decision, now, true)?;
            }
        }
        return Ok(String::new());
    }
    let ctx = load::context(layout, &event, now)?;
    let mut decision = crate::decide(&event, &ctx);
    if decision.kind == Kind::Pass
        && event.tool_name == "Agent"
        && !record::reserve_helper(layout, &event, ctx.policy.helpers.limit, now)?
    {
        decision = Decision::deny(
            "G10",
            format!(
                "{} helpers already run. Wait for one to finish",
                ctx.policy.helpers.limit
            ),
        );
    }
    if logged(&decision) {
        record::log(layout, &event, &ctx, &decision, now, false)?;
    }
    Ok(output(&event, &decision))
}

fn logged(decision: &Decision) -> bool {
    !matches!(decision.kind, Kind::Pass | Kind::Allow)
}

fn output(event: &Event, decision: &Decision) -> String {
    let mut fields = serde_json::Map::new();
    fields.insert("hookEventName".to_string(), json!("PreToolUse"));
    if matches!(decision.kind, Kind::Deny | Kind::Ask | Kind::Allow) {
        fields.insert(
            "permissionDecision".to_string(),
            json!(decision.kind.name()),
        );
        fields.insert(
            "permissionDecisionReason".to_string(),
            json!(decision.reason),
        );
    }
    if let (Some(command), Value::Object(input)) = (&decision.command, &event.tool_input)
        && decision.kind != Kind::Deny
    {
        let mut updated = input.clone();
        updated.insert("command".to_string(), json!(command));
        fields.insert("updatedInput".to_string(), Value::Object(updated));
    }
    if decision.kind == Kind::Pass {
        return String::new();
    }
    json!({ "hookSpecificOutput": fields }).to_string()
}

pub fn run() -> Result<String, String> {
    let mut input = String::new();
    std::io::stdin()
        .read_to_string(&mut input)
        .map_err(|error| format!("the hook event could not be read, {error}"))?;
    let layout = cervello_core::paths::resolve().map_err(|error| error.to_string())?;
    answer(&input, &layout, cervello_core::clock::now())
}
