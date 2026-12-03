use std::path::Path;

use crate::context::{Context, Event};
use crate::decision::Decision;
use crate::{glob, paths};

use super::web;

pub fn check(event: &Event, ctx: &Context, cwd: &Path) -> Vec<Decision> {
    let mut found = Vec::new();
    if ctx.job && ctx.policy.tools.web.contains(&event.tool_name) {
        found.push(Decision::deny(
            "G12",
            "unattended jobs take no outside action",
        ));
    }
    if event.tool_name == "WebFetch" {
        found.push(web::check(event, ctx));
    }
    if event.tool_name == "Read"
        && let Some(raw) = event.text("file_path")
    {
        found.extend(heavy(&ctx.resolve(raw, cwd), ctx, cwd));
    }
    found
}

fn heavy(path: &Path, ctx: &Context, cwd: &Path) -> Option<Decision> {
    let reads = &ctx.policy.reads;
    let name = path.file_name()?.to_string_lossy().to_string();
    let lower = name.to_lowercase();
    let lockfile = reads
        .lockfiles
        .iter()
        .find(|pair| pair.len() == 2 && pair[0].to_lowercase() == lower);
    let reason = if let Some(pair) = lockfile {
        format!("{name} is a lockfile. Run {} instead", pair[1])
    } else if reads
        .minified
        .iter()
        .any(|pattern| glob::matches(pattern, &lower))
    {
        format!("{name} is minified. Read the source files instead")
    } else if let Some(reason) = folder(path, cwd, &reads.folders) {
        reason
    } else if reads
        .binary
        .iter()
        .any(|pattern| glob::matches(pattern, &lower))
    {
        format!("{name} is a binary file. Use a tool made for it, such as unzip -l for an archive")
    } else {
        return None;
    };
    Some(Decision::deny("G15", reason))
}

fn folder(path: &Path, cwd: &Path, names: &[String]) -> Option<String> {
    let inside = paths::relative(path, cwd).unwrap_or_else(|| paths::text(path));
    let parts: Vec<&str> = inside.split('/').collect();
    let parents = &parts[..parts.len().saturating_sub(1)];
    let found = parents
        .iter()
        .find(|part| names.iter().any(|item| item.to_lowercase() == **part))?;
    if *found == "node_modules" {
        return Some("files in node_modules are installed packages. Read the package's own docs or use LSP instead".to_string());
    }
    Some(format!(
        "{found} holds build output. Read the source files instead"
    ))
}
