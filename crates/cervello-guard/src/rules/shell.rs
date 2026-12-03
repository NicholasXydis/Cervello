use std::fs;
use std::path::{Path, PathBuf};

use super::{cervello, git, unknown, unknown_reason};
use crate::context::{Class, Context, Event};
use crate::decision::Decision;
use crate::policy::GuardPolicy;
use crate::shell::{self, Part, basename};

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
    for part in &split.parts {
        found.extend(built(part));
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
    if script.is_some_and(|script| script != "-")
        || part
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

fn package_name(name: &str) -> &str {
    match name.rfind('@') {
        Some(at) if at > 0 => &name[..at],
        _ => name,
    }
}

fn built(part: &Part) -> Option<Decision> {
    let first = part.argv.first()?;
    if part.dynamic_name && first != "[" && first != "[[" {
        return Some(Decision::deny(
            "G8",
            format!("the command name {first} is built at run time. Write the command plainly"),
        ));
    }
    None
}

fn blocked(part: &Part, policy: &GuardPolicy) -> Option<Decision> {
    let name = package_name(&part.name().to_lowercase()).to_string();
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

fn packages(args: &[String]) -> bool {
    let mut skip = false;
    for arg in args {
        if skip {
            skip = false;
        } else if matches!(
            arg.as_str(),
            "-r" | "-e" | "-c" | "--requirement" | "--constraint" | "--editable"
        ) {
            skip = true;
        } else if !arg.starts_with('-') {
            return true;
        }
    }
    false
}

fn subsequence(wanted: &[String], args: &[String]) -> bool {
    let mut rest = args.iter();
    wanted.iter().all(|item| rest.any(|arg| arg == item))
}

fn installer(part: &Part) -> (String, &[String]) {
    let module = part.argv.get(2).filter(|_| {
        part.name().starts_with("python") && part.argv.get(1).map(String::as_str) == Some("-m")
    });
    match module {
        Some(module) => (basename(module), &part.argv[2..]),
        None => (part.name(), &part.argv[..]),
    }
}

fn dependency(part: &Part, policy: &GuardPolicy) -> Option<Decision> {
    let (tool, argv) = installer(part);
    let verb = argv
        .iter()
        .skip(1)
        .position(|arg| !arg.starts_with('-'))
        .map_or(argv.len(), |at| at + 1);
    let second = argv.get(verb).map(String::as_str).unwrap_or_default();
    let adds = policy
        .ask
        .dependency
        .iter()
        .any(|pair| pair.len() == 2 && pair[0] == tool && pair[1] == second);
    let skip = if tool == "uv" && second == "pip" {
        2
    } else {
        1
    };
    let rest = argv.get(verb + skip..).unwrap_or_default();
    (adds && packages(rest)).then(|| {
        Decision::ask(
            "G7",
            format!("{tool} {second} adds a dependency, which needs your yes"),
        )
    })
}

fn asks(part: &Part, policy: &GuardPolicy) -> Vec<Decision> {
    let ask = &policy.ask;
    let name = part.name();
    let mut found: Vec<Decision> = dependency(part, policy).into_iter().collect();
    let uploads = ask.upload.iter().any(|entry| {
        entry.first() == Some(&name)
            && subsequence(&entry[1..], part.argv.get(1..).unwrap_or_default())
    });
    if uploads {
        found.push(Decision::ask(
            "G7",
            format!("{name} writes to a board, which needs your yes"),
        ));
    }
    let shell =
        ask.shells.contains(&name) || part.heads.iter().any(|head| ask.shells.contains(head));
    if shell && part.fed.iter().any(|feeder| ask.fetchers.contains(feeder)) {
        found.push(Decision::ask(
            "G7",
            "a download fed into a shell needs your yes",
        ));
    }
    found
}

fn folders(command: &str, parts: &[Part], ctx: &Context, cwd: &Path) -> Vec<Decision> {
    if unknown(ctx, cwd) {
        return vec![Decision::deny("G11", unknown_reason())];
    }
    if command.contains("CDPATH") {
        return vec![Decision::deny(
            "G11",
            "CDPATH changes where cd goes, so the folder cannot be checked against the registry. Write the folder plainly",
        )];
    }
    let mut here: PathBuf = cwd.to_path_buf();
    for part in parts {
        let name = part.name();
        if name == "z" || name == "zi" {
            return vec![Decision::deny(
                "G11",
                "a zoxide jump cannot be checked against the registry. Use cd with the folder written plainly",
            )];
        }
        if name != "cd" && name != "pushd" {
            if let Some(found) = foreign(part, ctx, &here) {
                return vec![Decision::deny(
                    "G11",
                    format!(
                        "{found} is inside a repository that is not in the registry, so its code does not run. Ask the owner to run cervello repo"
                    ),
                )];
            }
            continue;
        }
        let target = part
            .argv
            .iter()
            .skip(1)
            .find(|arg| !arg.starts_with('-') || arg.as_str() == "-");
        let target = target.map_or("~", String::as_str);
        if target == "-" || target.contains(['$', '`']) || target == "_" {
            return vec![Decision::deny(
                "G11",
                "a cd to a folder built at run time cannot be checked against the registry. Write the folder plainly",
            )];
        }
        here = ctx.resolve(target, &here);
        if unknown(ctx, &here) {
            return vec![Decision::deny("G11", unknown_reason())];
        }
    }
    Vec::new()
}

fn candidates(part: &Part) -> Vec<&str> {
    let mut found = Vec::new();
    if let Some(first) = part.argv.first().filter(|first| first.contains('/')) {
        found.push(first.as_str());
    }
    for arg in part.argv.iter().skip(1) {
        match arg.split_once('=') {
            Some((_, value)) if arg.starts_with('-') => found.push(value),
            _ if !arg.starts_with('-') => found.push(arg.as_str()),
            _ => {}
        }
    }
    found
        .into_iter()
        .filter(|text| !text.is_empty() && !text.contains(['$', '`', '*', '?', '\n']))
        .collect()
}

fn foreign(part: &Part, ctx: &Context, here: &Path) -> Option<String> {
    candidates(part).into_iter().find_map(|text| {
        let path = ctx.resolve(text, here);
        let meta = fs::metadata(&path).ok()?;
        let folder = if meta.is_dir() {
            path.clone()
        } else {
            path.parent()
                .map_or_else(|| path.clone(), Path::to_path_buf)
        };
        let outside = ctx.class_of(&folder) == Class::Unknown
            && (ctx.listed(&folder) || folder.ancestors().any(|dir| dir.join(".git").exists()));
        outside.then(|| text.to_string())
    })
}
