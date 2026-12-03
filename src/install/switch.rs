use cervello_core::models::Layout;
use cervello_core::options;
use toml::Value;

use super::options::{
    Asked, declared, machine, on_starter, owner_layers, owner_resolved, preset_file, save, starter,
    table,
};

type Change = (String, Value, Value, bool);

pub fn changes(layout: &Layout, starter_on: bool) -> Result<Vec<Change>, String> {
    let items = declared()?;
    let before = owner_resolved(layout)?;
    let mut machine = machine(layout)?;
    if starter_on {
        machine.insert("preset".to_string(), Value::String("starter".to_string()));
    } else {
        machine.remove("preset");
    }
    let preset = if starter_on {
        starter()?
    } else {
        table(&preset_file(layout))?.unwrap_or_default()
    };
    let mut layered = owner_layers(layout)?;
    for (source, found) in &mut layered {
        match source {
            options::Source::Preset => *found = preset.clone(),
            options::Source::Machine => *found = machine.clone(),
            _ => {}
        }
    }
    let after = options::resolve(&items, &layered);
    Ok(items
        .iter()
        .filter_map(|item| {
            let old = &before.values[&item.key].0;
            let new = &after.values[&item.key].0;
            (old != new).then(|| {
                (
                    item.key.clone(),
                    old.clone(),
                    new.clone(),
                    options::looser(item, old, new),
                )
            })
        })
        .collect())
}

fn preview(name: &str, found: &[Change]) -> String {
    let mut lines = vec![format!("Switching to the {name} preset changes")];
    if found.is_empty() {
        lines.push("  no setting".to_string());
    }
    for (key, old, new, looser) in found {
        let mark = if *looser { ", a loosening" } else { "" };
        lines.push(format!(
            "  {key} from {} to {}{mark}",
            options::shown(old),
            options::shown(new)
        ));
    }
    lines.push("Your own preset stays on disk either way".to_string());
    lines.join("\n")
}

pub fn preset_use(layout: &Layout, name: &str, asked: &Asked) -> Result<u8, String> {
    let starter_on = match name {
        "starter" => true,
        "mine" => false,
        _ => {
            return Err(
                "Use cervello preset use starter, or preset use mine for your own preset"
                    .to_string(),
            );
        }
    };
    if !starter_on {
        super::preset::check(&preset_file(layout))?;
    }
    if on_starter(layout)? == starter_on {
        (asked.say)(&format!(
            "The {name} preset is already in use, nothing changed"
        ));
        return Ok(0);
    }
    let found = changes(layout, starter_on)?;
    (asked.say)(&preview(name, &found));
    let answer = (asked.ask)(&format!("Use the {name} preset, yes or no"), "no");
    if !matches!(answer.trim().to_lowercase().as_str(), "y" | "yes") {
        (asked.say)("Nothing changed");
        return Ok(1);
    }
    if found.iter().any(|(_, _, _, looser)| *looser) {
        (asked.say)("This loosens a setting, so your admin password confirms it");
        (asked.privileged)("true")
            .map_err(|error| format!("the preset did not change, {error}"))?;
    }
    let mut machine = machine(layout)?;
    if starter_on {
        machine.insert("preset".to_string(), Value::String("starter".to_string()));
    } else {
        machine.remove("preset");
    }
    save(&layout.config(), &machine)?;
    (asked.say)(&format!("The {name} preset is in use"));
    Ok(0)
}
