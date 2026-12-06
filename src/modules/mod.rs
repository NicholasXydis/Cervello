pub mod detect;
pub mod gather;
pub mod manifest;
pub mod record;
pub mod sync;
pub mod update;

use std::path::Path;

use cervello_core::models::Layout;

use manifest::Module;
use record::{Entry, Record};

pub struct Asked<'a> {
    pub say: &'a dyn Fn(&str),
    pub ask: &'a dyn Fn(&str, &str) -> String,
    pub stamp: &'a str,
}

pub(crate) fn yes(answer: &str) -> bool {
    matches!(answer.trim().to_lowercase().as_str(), "y" | "yes")
}

fn source(module: &Module) -> &'static str {
    if module.from_preset {
        "your preset"
    } else {
        "built in"
    }
}

pub(crate) fn entry(module: &Module) -> Entry {
    Entry {
        version: module.manifest.version.clone(),
        kind: module.manifest.kind.clone(),
        source: source(module).to_string(),
    }
}

pub fn summary(module: &Module) -> String {
    let manifest = &module.manifest;
    let mut lines = vec![format!(
        "{} {} {}, from {}",
        manifest.kind,
        manifest.name,
        manifest.version,
        source(module)
    )];
    if !manifest.paths.is_empty() {
        lines.push(format!(
            "  its rule sheet loads with {}",
            manifest.paths.join(", ")
        ));
    }
    if let Some(check) = &manifest.check {
        lines.push(format!("  its check is {check}"));
    }
    let tools: Vec<String> = manifest
        .tools
        .mise
        .iter()
        .chain(&manifest.tools.uv)
        .map(|(tool, pin)| format!("{tool} {pin}"))
        .collect();
    if !tools.is_empty() {
        lines.push(format!("  cervello setup installs {}", tools.join(", ")));
    }
    lines.join("\n")
}

pub fn gather(layout: &Layout, release: &Path) -> manifest::Gathered {
    manifest::gather(release, &layout.preset())
}

pub fn available(layout: &Layout, release: &Path, on: &Record) -> Result<Vec<Module>, String> {
    let gathered = gather(layout, release);
    for (name, problem) in &gathered.broken {
        if on.modules.contains_key(name) {
            return Err(format!(
                "{problem}. {name} is on, so fix its manifest or run cervello remove {name}"
            ));
        }
    }
    Ok(gathered.modules)
}

pub(crate) fn commit(
    layout: &Layout,
    release: &Path,
    record: &Record,
    question: &str,
    asked: &Asked,
) -> Result<bool, String> {
    let modules = available(layout, release, record)?;
    let plan = sync::plan(layout, release, record, &modules)?;
    let described = sync::describe(layout, &plan);
    if !described.is_empty() {
        (asked.say)(&format!("These files change\n{described}"));
    }
    if !yes(&(asked.ask)(question, "n")) {
        (asked.say)("Nothing changed.");
        return Ok(false);
    }
    sync::apply(layout, &plan, asked.stamp)?;
    record::keep_previous(layout)
        .and_then(|()| record::write(layout, record))
        .map_err(|error| {
            format!("{error}. The rule files were already written, so run cervello sync once this is fixed")
        })?;
    Ok(true)
}

pub fn list(layout: &Layout, release: &Path, here: &Path) -> Result<String, String> {
    let record = record::read(layout)?;
    let gathered = gather(layout, release);
    let modules = gathered.modules;
    let mut lines = vec!["On".to_string()];
    for (name, entry) in &record.modules {
        let shipped = modules.iter().any(|module| &module.manifest.name == name);
        let note = if gathered.broken.contains_key(name) {
            ", broken"
        } else if shipped {
            ""
        } else {
            ", no longer ships"
        };
        lines.push(format!("  {name} {} {}{note}", entry.kind, entry.version));
    }
    if record.modules.is_empty() {
        lines.push("  nothing yet".to_string());
    }
    lines.push("Available".to_string());
    for module in modules
        .iter()
        .filter(|module| !record.modules.contains_key(&module.manifest.name))
    {
        let manifest = &module.manifest;
        lines.push(format!(
            "  {} {} {}",
            manifest.name, manifest.kind, manifest.version
        ));
    }
    for (name, problem) in &gathered.broken {
        lines.push(format!("Broken {name}, {problem}"));
    }
    let fitting: Vec<&str> = detect::found(here, &modules)
        .iter()
        .map(|module| module.manifest.name.as_str())
        .collect();
    if !fitting.is_empty() {
        lines.push(format!("This folder fits {}", fitting.join(", ")));
    }
    Ok(lines.join("\n"))
}

pub fn sync(layout: &Layout, release: &Path, asked: &Asked) -> Result<u8, String> {
    let record = record::read(layout)?;
    let modules = available(layout, release, &record)?;
    let plan = sync::plan(layout, release, &record, &modules)?;
    let described = sync::describe(layout, &plan);
    if plan.changes.writes.is_empty() && plan.changes.removes.is_empty() {
        (asked.say)(if described.is_empty() {
            "Every agent's rules and rule sheets already match. Nothing changed."
        } else {
            &described
        });
        return Ok(0);
    }
    (asked.say)(&described);
    if !yes(&(asked.ask)("Apply these changes?", "n")) {
        (asked.say)("Nothing changed.");
        return Ok(1);
    }
    sync::apply(layout, &plan, asked.stamp)?;
    (asked.say)("Done.");
    Ok(0)
}

pub fn add(layout: &Layout, release: &Path, name: &str, asked: &Asked) -> Result<u8, String> {
    if name.contains('/') || name.contains(':') {
        return Err(format!(
            "adding from a link arrives in a later step. For now cervello add takes a name from cervello list, not {name}"
        ));
    }
    let gathered = gather(layout, release);
    if let Some(problem) = gathered.broken.get(name) {
        return Err(format!("{problem}. Fix its manifest, then add it again"));
    }
    let modules = gathered.modules;
    let Some(module) = modules.iter().find(|module| module.manifest.name == name) else {
        return Err(format!(
            "{name} is not a module Cervello knows. Run cervello list to see them"
        ));
    };
    let mut record = record::read(layout)?;
    if record.modules.contains_key(name) {
        (asked.say)(&format!("{name} is already on. Nothing changed."));
        return Ok(0);
    }
    (asked.say)(&summary(module));
    let doubles: Vec<&String> = record
        .modules
        .keys()
        .filter(|other| module.manifest.overlaps.contains(other))
        .collect();
    for other in &doubles {
        (asked.say)(&format!(
            "{name} does the same job as {other}, which is on. Keep one of them"
        ));
    }
    record.modules.insert(name.to_string(), entry(module));
    if !commit(layout, release, &record, &format!("Add {name}?"), asked)? {
        return Ok(1);
    }
    (asked.say)(&format!("{name} is on."));
    Ok(0)
}

pub fn remove(layout: &Layout, release: &Path, name: &str, asked: &Asked) -> Result<u8, String> {
    let mut record = record::read(layout)?;
    if !record.modules.contains_key(name) {
        return Err(format!(
            "{name} is not on. Run cervello list to see what is on"
        ));
    }
    (asked.say)(&format!(
        "This takes {name} off the list and removes its rule sheet. Your notes and projects stay as they are."
    ));
    record.modules.remove(name);
    if !commit(layout, release, &record, &format!("Remove {name}?"), asked)? {
        return Ok(1);
    }
    (asked.say)(&format!("{name} is off."));
    Ok(0)
}
