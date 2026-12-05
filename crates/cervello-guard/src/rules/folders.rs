use std::fs;
use std::path::{Path, PathBuf};

use super::{unknown, unknown_reason};
use crate::context::{Class, Context};
use crate::decision::Decision;
use crate::shell::Part;

pub(super) fn folders(command: &str, parts: &[Part], ctx: &Context, cwd: &Path) -> Vec<Decision> {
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
        if matches!(
            name.as_str(),
            "z" | "zi" | "j" | "autojump" | "fasd" | "zoxide"
        ) {
            return vec![Decision::deny(
                "G11",
                "a zoxide jump cannot be checked against the registry. Use cd with the folder written plainly",
            )];
        }
        if name != "cd" && name != "pushd" {
            if let Some(found) = foreign(part, ctx, &here) {
                return vec![outside(&found)];
            }
            continue;
        }
        let target = match cd_target(part) {
            Ok(target) => target,
            Err(decision) => return vec![decision],
        };
        here = ctx.resolve(target, &here);
        if unknown(ctx, &here) {
            return vec![Decision::deny("G11", unknown_reason())];
        }
    }
    foreign_in(tokens(command), ctx, cwd)
        .map(|found| vec![outside(&found)])
        .unwrap_or_default()
}

fn outside(found: &str) -> Decision {
    Decision::deny(
        "G11",
        format!(
            "{found} is inside a repository that is not in the registry, so its code does not run. Ask the owner to run cervello repo"
        ),
    )
}

fn plain_prefix(text: &str) -> &str {
    let end = text.find(['*', '?', '[', '{']).unwrap_or(text.len());
    &text[..end]
}

fn candidates(part: &Part) -> Vec<&str> {
    let mut found = Vec::new();
    if let Some(first) = part.argv.first().filter(|first| first.contains('/')) {
        found.push(first.as_str());
    }
    for arg in part.argv.iter().skip(1) {
        match arg.split_once('=') {
            Some((_, value)) if arg.starts_with('-') => found.push(value),
            Some((_, value)) => found.extend([arg.as_str(), value]),
            None if !arg.starts_with('-') => found.push(arg.as_str()),
            None if !arg.starts_with("--") => found.extend(after_two(arg)),
            None => {}
        }
    }
    found
        .into_iter()
        .map(plain_prefix)
        .filter(|text| !text.is_empty() && !text.contains(['$', '`', '\n']))
        .collect()
}

fn foreign(part: &Part, ctx: &Context, here: &Path) -> Option<String> {
    foreign_in(candidates(part), ctx, here)
}

fn tokens(command: &str) -> Vec<&str> {
    command
        .split_whitespace()
        .map(|token| token.trim_matches(['\'', '"', '(', ')', ';', '&', '|']))
        .filter_map(|token| match token.split_once('=') {
            Some((_, value)) => Some(value),
            _ if token.starts_with("--") => None,
            _ if token.starts_with('-') => after_two(token),
            _ => Some(token),
        })
        .flat_map(|value| value.split(':'))
        .map(plain_prefix)
        .filter(|text| !text.is_empty() && !text.contains(['$', '`']))
        .collect()
}

fn foreign_in(found: Vec<&str>, ctx: &Context, here: &Path) -> Option<String> {
    found.into_iter().find_map(|text| {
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

fn cd_target(part: &Part) -> Result<&str, Decision> {
    let target = part
        .argv
        .iter()
        .skip(1)
        .find(|arg| !arg.starts_with('-') || arg.as_str() == "-");
    let target = target.map_or("~", String::as_str);
    let other_home = target.starts_with('~') && target != "~" && !target.starts_with("~/");
    if target == "-"
        || target.contains(['$', '`'])
        || target == "_"
        || other_home
        || target.contains(['{', '*', '?', '['])
    {
        return Err(Decision::deny(
            "G11",
            "a cd to a folder built at run time cannot be checked against the registry. Write the folder plainly",
        ));
    }
    Ok(target)
}

fn after_two(text: &str) -> Option<&str> {
    text.char_indices()
        .nth(2)
        .map(|(at, _)| &text[at..])
        .filter(|rest| !rest.is_empty())
}
