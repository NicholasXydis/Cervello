use std::path::Path;

use super::{tables, unknown, unknown_reason};
use crate::context::{Context, Event};
use crate::decision::Decision;
use crate::{glob, paths};

pub fn target(event: &Event) -> Option<&str> {
    let (first, second) = if event.tool_name == "NotebookEdit" {
        ("notebook_path", "file_path")
    } else {
        ("file_path", "notebook_path")
    };
    event
        .text(first)
        .filter(|path| !path.is_empty())
        .or_else(|| event.text(second))
        .filter(|path| !path.is_empty())
}

pub fn check(event: &Event, ctx: &Context, cwd: &Path) -> Vec<Decision> {
    let Some(raw) = target(event) else {
        return vec![Decision::deny("G9", "an edit needs a file path")];
    };
    let path = ctx.resolve(raw, cwd);
    let mut found = Vec::new();
    if let Some(reason) = protected(&path, ctx) {
        found.push(Decision::deny("G9", format!("{raw} {reason}")));
    }
    if ctx.job
        && !ctx
            .job_dir
            .as_ref()
            .is_some_and(|dir| paths::under(&path, dir) && path != *dir)
    {
        found.push(Decision::deny(
            "G12",
            "unattended jobs write only to their output folder",
        ));
    }
    let folder = path
        .parent()
        .map_or_else(|| path.clone(), Path::to_path_buf);
    if unknown(ctx, cwd) || unknown(ctx, &folder) {
        found.push(Decision::deny("G11", unknown_reason()));
    }
    if !found.is_empty() {
        return found;
    }
    let text = tables::resulting_text(event, &path);
    found.extend(run_later(&path, &text, ctx));
    match ctx.scan(tables::new_text(event)) {
        Ok(true) => found.push(Decision::deny(
            "G9",
            "the new text holds a secret. Remove it and keep secrets in the secrets folder",
        )),
        Ok(false) => {}
        Err(error) => found.push(Decision::deny(
            "G9",
            format!("the secret scanner failed, {error}, so the edit is refused"),
        )),
    }
    found
}

fn protected(path: &Path, ctx: &Context) -> Option<&'static str> {
    let text = paths::text(path);
    if text.split('/').any(|part| part == ".git") {
        return Some("is inside git's own folder, which is protected. The owner changes it");
    }
    let covers = |pattern: &String| {
        glob::matches(pattern, &text)
            || pattern
                .strip_suffix("/**")
                .is_some_and(|folder| glob::matches(folder, &text))
    };
    if ctx.protected.iter().any(covers) {
        return Some("is protected. The owner changes it");
    }
    let relative = paths::relative(path, &ctx.vault)?;
    let note = ctx
        .policy
        .vault
        .notes
        .iter()
        .any(|pattern| glob::matches(pattern, &relative));
    (!note).then_some("is in the vault outside the note folders, which agents do not edit")
}

fn run_later(path: &Path, text: &str, ctx: &Context) -> Option<Decision> {
    let full = paths::text(path);
    let shown = path
        .file_name()
        .map_or_else(|| full.clone(), |name| name.to_string_lossy().to_string());
    if ctx
        .policy
        .run_later
        .paths
        .iter()
        .any(|pattern| glob::matches(pattern, &full))
    {
        return Some(Decision::ask(
            "G9",
            format!(
                "{shown} runs later outside the sandbox when the owner acts, so an edit needs your yes"
            ),
        ));
    }
    if tables::changes_run_later_table(path, text, &ctx.policy.run_later.tables) {
        return Some(Decision::ask(
            "G9",
            format!(
                "this edit changes a table of {shown} that runs commands, so it needs your yes"
            ),
        ));
    }
    None
}
