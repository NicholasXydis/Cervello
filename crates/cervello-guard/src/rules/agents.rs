use crate::context::{Context, Event};
use crate::decision::Decision;

pub fn helper(event: &Event, ctx: &Context) -> Vec<Decision> {
    let rules = &ctx.policy.helpers;
    let kind = event.text("subagent_type").unwrap_or_default();
    let model = event.text("model").unwrap_or_default();
    let Some(pair) = rules
        .allowed
        .iter()
        .find(|pair| pair.len() == 2 && pair[0] == kind)
    else {
        return vec![Decision::deny(
            "G10",
            "only the helper on Sonnet, the checker on Fable and the Sonnet versions of Explore and Plan may start",
        )];
    };
    let required = &pair[1];
    let versioned = model
        .strip_prefix(&format!("claude-{required}-"))
        .map(|rest| rest.strip_suffix("[1m]").unwrap_or(rest))
        .is_some_and(|rest| {
            !rest.is_empty()
                && rest
                    .chars()
                    .all(|char| char.is_ascii_digit() || char == '-')
        });
    let fits = model.is_empty() || model == required || versioned;
    if !fits {
        return vec![Decision::deny(
            "G10",
            format!("the {kind} helper runs on {required}"),
        )];
    }
    if ctx.helpers >= rules.limit {
        return vec![Decision::deny(
            "G10",
            format!(
                "{} helpers already run. Wait for one to finish",
                rules.limit
            ),
        )];
    }
    Vec::new()
}

fn normal(server: &str) -> String {
    server.to_lowercase().replace(['_', ' '], "-")
}

fn split_name(name: &str) -> Option<(&str, &str)> {
    name.strip_prefix("mcp__")?.split_once("__")
}

fn servers(segment: &str) -> Vec<String> {
    let mut found = vec![normal(segment)];
    if let Some(rest) = segment.strip_prefix("claude_ai_") {
        found.push(normal(rest));
    }
    if let Some(rest) = segment.strip_prefix("plugin_") {
        found.extend(
            rest.match_indices('_')
                .map(|(at, _)| normal(&rest[at + 1..])),
        );
    }
    found
}

pub fn tier(name: &str, ctx: &Context) -> Option<String> {
    let (segment, tool) = split_name(name)?;
    let listed: Vec<(String, String, &String)> = ctx
        .tiers
        .iter()
        .filter_map(|(key, tier)| {
            split_name(key).map(|(server, tool)| (normal(server), tool.to_lowercase(), tier))
        })
        .collect();
    servers(segment).into_iter().find_map(|server| {
        listed
            .iter()
            .find(|(listed_server, listed_tool, _)| {
                *listed_server == server && *listed_tool == tool.to_lowercase()
            })
            .map(|(_, _, tier)| (*tier).clone())
    })
}

pub fn connector(event: &Event, ctx: &Context) -> Vec<Decision> {
    let name = &event.tool_name;
    if ctx.job {
        return vec![Decision::deny(
            "G12",
            "unattended jobs take no outside action",
        )];
    }
    match tier(name, ctx).as_deref() {
        Some("read" | "draft") => Vec::new(),
        Some("ask") => vec![Decision::ask(
            "G13",
            format!("{name} acts for you outside this computer, so it needs your yes"),
        )],
        Some("never") => vec![Decision::deny(
            "G13",
            format!("{name} is on the never list for agents"),
        )],
        Some(other) => vec![Decision::deny(
            "G13",
            format!("{name} has the unknown tier {other}, so it is refused"),
        )],
        None => vec![Decision::deny(
            "G13",
            format!(
                "{name} has no tier yet, so it is refused until the owner adds it to the connector list"
            ),
        )],
    }
}
