use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use cervello_core::models::Layout;
use serde::Deserialize;

use crate::modules::{self, record};

pub const DEFAULT_GROUPS: [&str; 2] = ["core", "terminal"];

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Groups {
    pub groups: BTreeMap<String, Group>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Group {
    #[serde(default)]
    pub about: String,
    #[serde(default)]
    pub mise: BTreeMap<String, String>,
    #[serde(default)]
    pub apps: BTreeMap<String, super::apps::Apps>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub tool: String,
    pub from: Option<String>,
    pub to: String,
    pub reason: String,
}

pub fn groups(release: &Path) -> Result<Groups, String> {
    let path = release.join("policy").join("setup.toml");
    let text = fs::read_to_string(&path)
        .map_err(|error| format!("{}:1 cannot be read, {error}", path.display()))?;
    toml::from_str(&text).map_err(|error| format!("{}:1 is not valid, {error}", path.display()))
}

pub fn mise_config(home: &Path) -> PathBuf {
    home.join(".config").join("mise").join("config.toml")
}

pub fn current(home: &Path) -> Result<BTreeMap<String, String>, String> {
    let path = mise_config(home);
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(BTreeMap::new());
        }
        Err(error) => return Err(format!("{}:1 cannot be read, {error}", path.display())),
    };
    let table: toml::Table = toml::from_str(&text)
        .map_err(|error| format!("{}:1 is not valid TOML, {error}", path.display()))?;
    let tools = table.get("tools").and_then(toml::Value::as_table);
    Ok(tools
        .into_iter()
        .flatten()
        .map(|(name, value)| {
            let pin = match value {
                toml::Value::String(text) => text.clone(),
                toml::Value::Array(items) => items
                    .iter()
                    .filter_map(toml::Value::as_str)
                    .collect::<Vec<_>>()
                    .join(" "),
                toml::Value::Table(inner) => inner
                    .get("version")
                    .and_then(toml::Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
                other => other.to_string(),
            };
            (name.clone(), pin)
        })
        .collect())
}

fn insert(
    found: &mut BTreeMap<String, (String, String)>,
    tool: &str,
    pin: &str,
    reason: &str,
) -> Result<(), String> {
    match found.get(tool) {
        Some((other, said)) if other != pin => Err(format!(
            "{tool} is pinned to {other} by {said} and to {pin} by {reason}. Keep one pin"
        )),
        Some(_) => Ok(()),
        None => {
            found.insert(tool.to_string(), (pin.to_string(), reason.to_string()));
            Ok(())
        }
    }
}

pub fn wanted(
    layout: &Layout,
    release: &Path,
    chosen: &[String],
) -> Result<BTreeMap<String, (String, String)>, String> {
    let all = groups(release)?;
    let mut found = BTreeMap::new();
    for name in chosen {
        let group = all.groups.get(name).ok_or_else(|| {
            format!(
                "{name} is not a setup group. The groups are {}",
                all.groups.keys().cloned().collect::<Vec<_>>().join(", ")
            )
        })?;
        for (tool, pin) in &group.mise {
            insert(&mut found, tool, pin, &format!("the {name} group"))?;
        }
    }
    let on = record::read(layout)?;
    for module in modules::available(layout, release, &on)? {
        if !on.modules.contains_key(&module.manifest.name) {
            continue;
        }
        for (tool, pin) in &module.manifest.tools.mise {
            insert(
                &mut found,
                tool,
                pin,
                &format!("the {} stack", module.manifest.name),
            )?;
        }
    }
    Ok(found)
}

pub fn steps(
    wanted: &BTreeMap<String, (String, String)>,
    current: &BTreeMap<String, String>,
) -> Vec<Step> {
    wanted
        .iter()
        .filter(|(tool, (pin, _))| current.get(*tool) != Some(pin))
        .map(|(tool, (pin, reason))| Step {
            tool: tool.clone(),
            from: current.get(tool).cloned(),
            to: pin.clone(),
            reason: reason.clone(),
        })
        .collect()
}

pub fn chosen(words: &[&str], release: &Path) -> Result<Vec<String>, String> {
    match words {
        [] => Ok(DEFAULT_GROUPS.iter().map(ToString::to_string).collect()),
        ["--everything"] => Ok(groups(release)?.groups.into_keys().collect()),
        ["--groups", list] => {
            let names: Vec<String> = list
                .split(',')
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .map(ToString::to_string)
                .collect();
            if names.is_empty() {
                Err("--groups needs at least one group name".to_string())
            } else {
                Ok(names)
            }
        }
        _ => Err(
            "cervello setup takes no option, --everything, --groups <names> or --undo".to_string(),
        ),
    }
}
