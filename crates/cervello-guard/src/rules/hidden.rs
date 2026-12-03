use super::git;
use crate::decision::Decision;
use crate::policy::GuardPolicy;
use crate::shell::{Part, basename};

pub(super) fn sets_git_env(parts: &[Part]) -> bool {
    parts.iter().any(|part| {
        matches!(
            part.name().as_str(),
            "export" | "declare" | "typeset" | "local" | "readonly"
        ) && part
            .argv
            .iter()
            .skip(1)
            .any(|arg| arg.starts_with("GIT_") && arg.contains('='))
    })
}

const NAMES_ONLY: [&str; 14] = [
    "echo", "printf", "man", "which", "type", "whereis", "help", "tldr", "info", "apropos", "grep",
    "rg", "ack", "ag",
];

const RUN_OPTIONS: [&str; 5] = [
    "--use-compress-program",
    "-I",
    "--to-command",
    "--checkpoint-action",
    "--info-script",
];

pub(super) fn hidden(part: &Part, policy: &GuardPolicy) -> Vec<Decision> {
    let name = part.name();
    let mut found = Vec::new();
    if name == "alias" && part.argv.iter().skip(1).any(|arg| arg.contains('=')) {
        found.push(Decision::deny(
            "G8",
            "an alias can hide which program runs. Run the program by its own name",
        ));
    }
    found.extend(runs_programs(part, policy, &name));
    if name == "git" || NAMES_ONLY.contains(&name.as_str()) {
        return found;
    }
    if let Some(at) = part
        .argv
        .iter()
        .skip(1)
        .position(|arg| basename(arg) == "git")
    {
        let inner = Part {
            argv: part.argv[at + 1..].to_vec(),
            ..Part::default()
        };
        if let Some(decision) = git::check(&inner, policy) {
            found.push(decision);
        }
    }
    found
}

fn runs_programs(part: &Part, policy: &GuardPolicy, name: &str) -> Vec<Decision> {
    let mut found = Vec::new();
    if matches!(name, "tar" | "gtar" | "bsdtar")
        && part
            .argv
            .iter()
            .enumerate()
            .skip(1)
            .any(|(at, arg)| tar_runs(arg, at == 1))
    {
        found.push(Decision::deny(
            "G8",
            "tar would run another program, which the guard cannot check. Run that program directly",
        ));
    }
    let looked_up = part.fed.iter().any(|feeder| {
        matches!(
            feeder.as_str(),
            "which" | "command" | "type" | "whereis" | "realpath" | "readlink"
        )
    });
    if matches!(name, "cp" | "ln" | "install" | "ditto")
        && part.argv.iter().skip(1).any(|arg| {
            let base = basename(arg);
            let pattern = classes_as_any(&base);
            let named = |tool: &str| {
                base == tool
                    || (base.contains(['*', '?', '[']) && crate::glob::matches(&pattern, tool))
            };
            named("git")
                || policy.blocked.tools.iter().any(|tool| named(tool))
                || (arg == "_" && looked_up)
        })
    {
        found.push(Decision::deny(
            "G5",
            "copying or linking git or a blocked program under another name hides it from the guard",
        ));
    }
    found
}

const TAR_PREFIXES: [&str; 7] = [
    "--use-compress",
    "--to-com",
    "--checkpoint-act",
    "--info-scr",
    "--new-volume",
    "--rsh-com",
    "--rmt-com",
];

fn tar_runs(arg: &str, first: bool) -> bool {
    let exact = RUN_OPTIONS
        .iter()
        .any(|option| arg == *option || arg.starts_with(&format!("{option}=")));
    let short = arg.starts_with("-I") && arg.len() > 2;
    let cluster = (first || arg.starts_with('-'))
        && !arg.starts_with("--")
        && arg
            .trim_start_matches('-')
            .chars()
            .all(|char| char.is_ascii_alphabetic())
        && arg.trim_start_matches('-').contains('I')
        && arg.len() > 2;
    exact || short || cluster || TAR_PREFIXES.iter().any(|prefix| arg.starts_with(prefix))
}

fn classes_as_any(text: &str) -> String {
    let mut found = String::new();
    let mut inside = false;
    for char in text.chars() {
        match char {
            '[' if !inside => {
                inside = true;
                found.push('?');
            }
            ']' if inside => inside = false,
            _ if inside => {}
            _ => found.push(char),
        }
    }
    found
}
