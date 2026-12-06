use super::braces::{MOST_NAMES, braces, starred};
use crate::decision::Decision;
use crate::policy::GuardPolicy;
use crate::shell::{Part, basename};

fn plain_tool(base: &str) -> String {
    let lower = base.to_lowercase();
    lower.strip_suffix(".exe").unwrap_or(&lower).to_string()
}

fn gitlike(name: &str) -> bool {
    name == "git" || (name.starts_with("git-") && !name.contains('.'))
}

struct Names<'a> {
    tools: std::collections::HashSet<String>,
    policy: &'a GuardPolicy,
}

impl Names<'_> {
    fn blocked(&self, base: &str, source: bool) -> bool {
        let name = plain_tool(base);
        if !name.contains(['*', '?', '[']) {
            let git = if source {
                gitlike(&name)
            } else {
                name == "git"
            };
            return git || self.tools.contains(&name);
        }
        let pattern = classes_as_any(&name);
        ["git", "git-receive-pack", "git-upload-pack"]
            .into_iter()
            .chain(self.policy.blocked.tools.iter().map(String::as_str))
            .any(|tool| crate::glob::matches(&pattern, &tool.to_lowercase()))
    }
}

fn names(policy: &GuardPolicy) -> Names<'_> {
    Names {
        tools: policy
            .blocked
            .tools
            .iter()
            .map(|tool| plain_tool(tool))
            .collect(),
        policy,
    }
}

pub(super) fn inputs(part: &Part, policy: &GuardPolicy) -> Option<Decision> {
    if part.inputs.is_empty() {
        return None;
    }
    let names = names(policy);
    part.inputs
        .iter()
        .any(|file| names.blocked(&basename(file), true))
        .then(|| {
            Decision::deny(
                "G5",
                "reading git or a blocked program as input can copy it under another name, which hides it from the guard",
            )
        })
}

fn scan(part: &Part, names: &Names, source: &[bool]) -> (bool, bool) {
    let mut hides = false;
    let mut built = false;
    let mut budget = MOST_NAMES;
    for (at, arg) in part.argv.iter().enumerate().skip(1) {
        if hides {
            break;
        }
        match braces(arg, budget) {
            Some(all) => {
                budget -= all.len().min(budget);
                hides |= all
                    .iter()
                    .any(|one| names.blocked(&basename(one), source[at]));
            }
            None => {
                budget = 0;
                hides |= source[at] && names.blocked(&starred(&basename(arg)), true);
            }
        }
        let base = basename(arg);
        built |= source[at]
            && part.runtime.get(at).copied().unwrap_or(true)
            && (base.contains(['$', '`', '_']) || base.contains("{}"));
    }
    (hides, built)
}

pub(super) fn copies(
    part: &Part,
    policy: &GuardPolicy,
    looked_up: bool,
    name: &str,
) -> Option<Decision> {
    let mut source = vec![false; part.argv.len()];
    for at in sources(part, name) {
        source[at] = true;
    }
    let names = names(policy);
    let fed = part
        .heads
        .iter()
        .any(|head| head == "xargs" || head == "parallel");
    let (found, built) = scan(part, &names, &source);
    let hides = looked_up || found;
    let built = fed || built;
    if hides {
        return Some(Decision::deny(
            "G5",
            "copying or linking git or a blocked program under another name hides it from the guard",
        ));
    }
    built.then(|| {
        Decision::deny(
            "G5",
            "copying or linking a file whose name is built at run time can hide git or a blocked program from the guard. Name the file plainly",
        )
    })
}

fn valued(name: &str) -> &'static [&'static str] {
    match name {
        "install" => &[
            "-m",
            "-o",
            "-g",
            "-S",
            "-t",
            "--mode",
            "--owner",
            "--group",
            "--suffix",
            "--target-directory",
        ],
        "ditto" => &[],
        _ => &["-S", "-t", "--suffix", "--target-directory"],
    }
}

fn sources(part: &Part, name: &str) -> Vec<usize> {
    let valued = valued(name);
    let mut found = Vec::new();
    let mut target = false;
    let mut options = true;
    let mut at = 1;
    while let Some(arg) = part.argv.get(at) {
        at += 1;
        if options && arg == "--" {
            options = false;
            continue;
        }
        if options && arg.len() > 1 && arg.starts_with('-') {
            let short = !arg.starts_with("--");
            target |= arg.starts_with("--target-directory")
                || (short && name != "ditto" && arg.contains('t'));
            let last = format!("-{}", arg.chars().last().unwrap_or('-'));
            if valued.contains(&arg.as_str()) || (short && valued.contains(&last.as_str())) {
                at += 1;
            }
            continue;
        }
        found.push(at - 1);
    }
    if !target && found.len() > 1 {
        found.pop();
    }
    found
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
