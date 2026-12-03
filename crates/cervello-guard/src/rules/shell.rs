use std::path::Path;

use super::deps::{asks, installer};
use super::folders::folders;
use super::hidden::{hidden, sets_git_env};
use super::{cervello, git};
use crate::context::{Context, Event};
use crate::decision::Decision;
use crate::policy::GuardPolicy;
use crate::shell::{self, Part};

pub fn check(event: &Event, ctx: &Context, cwd: &Path) -> Vec<Decision> {
    let Some(command) = event.text("command") else {
        return vec![Decision::deny("G8", "a shell call needs a command")];
    };
    if event.tool_name == "PowerShell" {
        return vec![Decision::deny(
            "G8",
            "the guard cannot read PowerShell yet, so PowerShell commands are refused. Use the Bash tool",
        )];
    }
    let mut found = Vec::new();
    if event.flag("dangerouslyDisableSandbox") {
        found.push(Decision::deny(
            "G2",
            "commands run inside the sandbox. Ask the owner to run this one in their own terminal",
        ));
    }
    let split = match shell::split(command) {
        Ok(split) => split,
        Err(error) => {
            found.push(Decision::deny(
                "G8",
                format!("this command cannot be parsed, {error}. Split it into plain commands"),
            ));
            return found;
        }
    };
    let policy = &ctx.policy;
    let git_env = sets_git_env(&split.parts);
    for part in &split.parts {
        if git_env && part.name() == "git" {
            found.push(Decision::deny(
                "G4",
                "a GIT_ variable set in this command changes what git runs. Run git without it",
            ));
        }
        found.extend(built(part, policy));
        found.extend(hidden(part, policy));
        found.extend(piped_shell(part, policy));
        found.extend(blocked(part, policy));
        found.extend(git::check(part, policy));
        found.extend(asks(part, policy));
    }
    found.extend(cervello::check(event, ctx, command, &split));
    found.extend(folders(command, &split.parts, ctx, cwd));
    found
}

fn piped_shell(part: &Part, policy: &GuardPolicy) -> Option<Decision> {
    let name = part.name();
    if !part.piped || !policy.blocked.stdin_shells.contains(&name) {
        return None;
    }
    let script = part
        .argv
        .iter()
        .skip(1)
        .find(|arg| !arg.starts_with('-') && !arg.starts_with('+'));
    if script.is_some_and(|script| {
        !matches!(
            script.as_str(),
            "-" | "/dev/stdin" | "/dev/fd/0" | "/proc/self/fd/0"
        )
    }) || part
        .fed
        .iter()
        .any(|feeder| policy.ask.fetchers.contains(feeder))
    {
        return None;
    }
    Some(Decision::deny(
        "G8",
        format!(
            "{name} would read its commands from a pipe, which the guard cannot check. Run the commands directly"
        ),
    ))
}

pub(super) fn package_name(name: &str) -> &str {
    match name.rfind('@') {
        Some(at) if at > 0 => &name[..at],
        _ => name,
    }
}

pub(super) fn fetched(part: &Part, policy: &GuardPolicy) -> bool {
    part.fed
        .iter()
        .any(|feeder| policy.ask.fetchers.contains(feeder))
}

fn built(part: &Part, policy: &GuardPolicy) -> Option<Decision> {
    let first = part.argv.first()?;
    let shell = policy.blocked.stdin_shells.contains(&part.name());
    let script = part
        .argv
        .iter()
        .skip(1)
        .find(|arg| !arg.starts_with('-') && !arg.starts_with('+'));
    if shell && script.is_some_and(|script| script == "_") && !fetched(part, policy) {
        return Some(Decision::deny(
            "G8",
            format!(
                "{} would run commands built at run time, which the guard cannot check. Run the commands directly",
                part.name()
            ),
        ));
    }
    if first == "_" && !part.dynamic_name && fetched(part, policy) {
        return None;
    }
    if shell && script.is_none() && !part.piped && !part.fed.is_empty() && !fetched(part, policy) {
        return Some(Decision::deny(
            "G8",
            format!(
                "{} would read commands made at run time from its input. Run the commands directly",
                part.name()
            ),
        ));
    }
    if (part.dynamic_name || first == "_") && first != "[" && first != "[[" {
        return Some(Decision::deny(
            "G8",
            format!("the command name {first} is built at run time. Write the command plainly"),
        ));
    }
    None
}

fn blocked(part: &Part, policy: &GuardPolicy) -> Option<Decision> {
    let name = package_name(&installer(part).0.to_lowercase()).to_string();
    if policy.blocked.tools.contains(&name) {
        return Some(Decision::deny(
            "G5",
            format!("{name} is blocked for agents. Give the owner the command to run"),
        ));
    }
    let second = part.argv.get(1).map(String::as_str).unwrap_or_default();
    let pair = policy
        .blocked
        .pairs
        .iter()
        .find(|pair| pair.len() == 2 && pair[0] == name && pair[1] == second)?;
    Some(Decision::deny(
        "G5",
        format!(
            "{} {} publishes or deploys, which is the owner's to do",
            pair[0], pair[1]
        ),
    ))
}
