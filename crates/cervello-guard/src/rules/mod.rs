mod agents;
mod braces;
mod cervello;
mod copies;
mod deps;
mod edit;
mod folders;
mod git;
mod hidden;
mod read;
mod shell;
mod tables;
mod web;

use std::path::PathBuf;

use crate::context::{Class, Context, Event};
use crate::decision::{Decision, combine};
use crate::paths;
use crate::shell as splitter;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolClass {
    Read,
    Edit,
    Shell,
    Helper,
    Connector,
}

pub fn class_of_tool(name: &str, ctx: &Context) -> Option<ToolClass> {
    let tools = &ctx.policy.tools;
    let has = |list: &[String]| list.iter().any(|item| item == name);
    if has(&tools.read) {
        return Some(ToolClass::Read);
    }
    if has(&tools.edit) {
        return Some(ToolClass::Edit);
    }
    if has(&tools.shell) {
        return Some(ToolClass::Shell);
    }
    if has(&tools.helper) {
        return Some(ToolClass::Helper);
    }
    let rest = name.strip_prefix(&tools.connector_prefix)?;
    let (server, tool) = rest.split_once("__")?;
    (!server.is_empty() && !tool.is_empty()).then_some(ToolClass::Connector)
}

pub fn decide(event: &Event, ctx: &Context) -> Decision {
    let Some(class) = class_of_tool(&event.tool_name, ctx) else {
        let shown = if event.tool_name.is_empty() {
            "a tool with no name"
        } else {
            event.tool_name.as_str()
        };
        return Decision::deny(
            "G0",
            format!(
                "{shown} is not a tool Cervello has classed, so it is refused until cervello upgrade classes it"
            ),
        );
    };
    if class == ToolClass::Helper
        && event.text("isolation").is_some_and(|value| {
            matches!(value.trim().to_lowercase().as_str(), "remote" | "worktree")
        })
    {
        return Decision::deny(
            "G0",
            "helpers run here in this folder, never remotely or in their own worktree",
        );
    }
    if !ctx.healthy && !health_allows(event, class, ctx) {
        return Decision::deny(
            "G1",
            "the session start check has not passed. Run cervello doctor, fix what it reports and start a new session",
        );
    }
    let cwd = paths::real(&PathBuf::from(&event.cwd));
    let found = match class {
        ToolClass::Shell => shell::check(event, ctx, &cwd),
        ToolClass::Edit => edit::check(event, ctx, &cwd),
        ToolClass::Read => read::check(event, ctx, &cwd),
        ToolClass::Helper => agents::helper(event, ctx),
        ToolClass::Connector => agents::connector(event, ctx),
    };
    combine(found)
}

fn health_allows(event: &Event, class: ToolClass, ctx: &Context) -> bool {
    match class {
        ToolClass::Read => !ctx.policy.tools.web.contains(&event.tool_name),
        ToolClass::Shell => {
            let Some(command) = event.text("command") else {
                return false;
            };
            let Ok(split) = splitter::split(command) else {
                return false;
            };
            matches!(split.parts.as_slice(), [only] if only.top_level()
                && only.argv.first().map(String::as_str) == Some("cervello")
                && only.argv.get(1).map(String::as_str) == Some("doctor"))
        }
        _ => false,
    }
}

fn unknown_reason() -> &'static str {
    "this folder is not in the registry, so only the file read tools run here. Ask the owner to run cervello repo"
}

fn unknown(ctx: &Context, dir: &std::path::Path) -> bool {
    ctx.class_of(dir) == Class::Unknown
}
