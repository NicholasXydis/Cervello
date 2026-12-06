use std::path::Path;

use cervello_core::models::Layout;

use super::{Asked, commit, entry, gather, record};

pub fn changes(layout: &Layout, release: &Path) -> Result<(record::Record, Vec<String>), String> {
    let mut record = record::read(layout)?;
    let gathered = gather(layout, release);
    let modules = gathered.modules;
    let mut lines = Vec::new();
    for (name, current) in record.modules.iter_mut() {
        if let Some(problem) = gathered.broken.get(name) {
            return Err(format!(
                "{problem}. {name} is on, so fix its manifest or run cervello remove {name}"
            ));
        }
        let Some(module) = modules.iter().find(|module| &module.manifest.name == name) else {
            lines.push(format!(
                "{name} no longer ships. cervello remove {name} takes it off the list"
            ));
            continue;
        };
        let fresh = entry(module);
        if &fresh != current {
            lines.push(format!(
                "{name} {} from {} becomes {} from {}",
                current.version, current.source, fresh.version, fresh.source
            ));
            *current = fresh;
        }
    }
    Ok((record, lines))
}

pub fn run(layout: &Layout, release: &Path, asked: &Asked) -> Result<u8, String> {
    let (fresh, lines) = changes(layout, release)?;
    if fresh == record::read(layout)? {
        (asked.say)(&if lines.is_empty() {
            "Every module is up to date. Nothing changed.".to_string()
        } else {
            lines.join("\n")
        });
        return Ok(0);
    }
    (asked.say)(&lines.join("\n"));
    if !commit(layout, release, &fresh, "Apply these updates?", asked)? {
        return Ok(1);
    }
    (asked.say)("Done. cervello update --undo puts the list back as it was.");
    Ok(0)
}

pub fn undo(layout: &Layout, release: &Path, asked: &Asked) -> Result<u8, String> {
    let old = record::previous(layout);
    if !old.exists() {
        return Err("there is no earlier module list to put back".to_string());
    }
    let earlier = record::read_from(&old)?;
    let now = record::read(layout)?;
    if earlier == now {
        (asked.say)("The module list already matches the earlier one. Nothing changed.");
        return Ok(0);
    }
    let names = |list: &record::Record| {
        list.modules
            .iter()
            .map(|(name, entry)| format!("{name} {}", entry.version))
            .collect::<Vec<_>>()
            .join(", ")
    };
    (asked.say)(&format!("Now {}\nEarlier {}", names(&now), names(&earlier)));
    if !commit(
        layout,
        release,
        &earlier,
        "Put the earlier list back?",
        asked,
    )? {
        return Ok(1);
    }
    (asked.say)("Done.");
    Ok(0)
}
