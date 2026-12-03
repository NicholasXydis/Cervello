use std::collections::BTreeMap;

use serde::Deserialize;
use toml::{Table, Value};

#[derive(Debug, Clone, Deserialize)]
pub struct Declaration {
    pub key: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub default: Value,
    #[serde(default)]
    pub range: Vec<Value>,
    pub explain: String,
    #[serde(default)]
    pub safer: Option<String>,
    #[serde(default)]
    pub model: bool,
}

#[derive(Deserialize)]
struct File {
    option: Vec<Declaration>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Source {
    Default,
    Preset,
    Machine,
    Project,
    Flag,
}

impl Source {
    pub fn name(self) -> &'static str {
        match self {
            Source::Default => "default",
            Source::Preset => "preset",
            Source::Machine => "this machine",
            Source::Project => "project",
            Source::Flag => "flag",
        }
    }
}

pub const MACHINE_ONLY: [&str; 3] = ["vault", "machine", "preset"];

const KINDS: [&str; 5] = ["text", "choice", "switch", "number", "list"];

#[derive(Debug)]
pub struct Resolved {
    pub values: BTreeMap<String, (Value, Source)>,
    pub notes: Vec<String>,
}

pub fn declarations(text: &str) -> Result<Vec<Declaration>, String> {
    let file: File = toml::from_str(text).map_err(|error| format!("options.toml {error}"))?;
    let mut seen = Vec::new();
    for item in &file.option {
        if !KINDS.contains(&item.kind.as_str()) {
            return Err(format!("{} has an unknown type {}", item.key, item.kind));
        }
        if seen.contains(&item.key) || MACHINE_ONLY.contains(&item.key.as_str()) {
            return Err(format!("{} is declared twice or is reserved", item.key));
        }
        if let Some(safer) = &item.safer
            && safer != "lower"
            && safer != "higher"
        {
            return Err(format!("{} safer must be lower or higher", item.key));
        }
        check(item, &item.default).map_err(|error| format!("its default breaks it, {error}"))?;
        seen.push(item.key.clone());
    }
    Ok(file.option)
}

fn listed(range: &[Value]) -> String {
    range
        .iter()
        .map(|value| {
            value
                .as_str()
                .map_or_else(|| value.to_string(), str::to_string)
        })
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn check(item: &Declaration, value: &Value) -> Result<(), String> {
    let key = &item.key;
    match item.kind.as_str() {
        "text" if value.is_str() => Ok(()),
        "text" => Err(format!("{key} must be text")),
        "choice" if item.range.contains(value) => Ok(()),
        "choice" => Err(format!("{key} must be one of {}", listed(&item.range))),
        "switch" if value.is_bool() => Ok(()),
        "switch" => Err(format!("{key} must be true or false")),
        "number" => {
            let number = value
                .as_integer()
                .ok_or_else(|| format!("{key} must be a whole number"))?;
            match (
                item.range.first().and_then(Value::as_integer),
                item.range.get(1).and_then(Value::as_integer),
            ) {
                (Some(low), Some(high)) if number < low || number > high => {
                    Err(format!("{key} must be from {low} to {high}"))
                }
                _ => Ok(()),
            }
        }
        _ => {
            let items = value
                .as_array()
                .ok_or_else(|| format!("{key} must be a list"))?;
            for entry in items {
                if !entry.is_str() {
                    return Err(format!("{key} must be a list of names"));
                }
                if !item.range.is_empty() && !item.range.contains(entry) {
                    return Err(format!("{key} may hold only {}", listed(&item.range)));
                }
            }
            Ok(())
        }
    }
}

pub fn find<'a>(items: &'a [Declaration], key: &str) -> Option<&'a Declaration> {
    items.iter().find(|item| item.key == key)
}

pub fn parse(item: &Declaration, text: &str) -> Result<Value, String> {
    let text = text.trim();
    let value = match item.kind.as_str() {
        "switch" => match text.to_lowercase().as_str() {
            "true" | "yes" | "on" => Value::Boolean(true),
            "false" | "no" | "off" => Value::Boolean(false),
            _ => return Err(format!("{} must be true or false", item.key)),
        },
        "number" => Value::Integer(
            text.parse()
                .map_err(|_| format!("{} must be a whole number", item.key))?,
        ),
        "list" => Value::Array(
            text.split(',')
                .map(str::trim)
                .filter(|part| !part.is_empty())
                .map(|part| Value::String(part.to_string()))
                .collect(),
        ),
        _ => Value::String(text.to_string()),
    };
    check(item, &value)?;
    Ok(value)
}

fn rank(item: &Declaration, value: &Value) -> Option<i64> {
    match item.kind.as_str() {
        "switch" => value.as_bool().map(i64::from),
        "number" => value.as_integer(),
        "choice" => item
            .range
            .iter()
            .position(|entry| entry == value)
            .and_then(|at| i64::try_from(at).ok()),
        _ => None,
    }
}

pub fn looser(item: &Declaration, before: &Value, after: &Value) -> bool {
    let Some(safer) = item.safer.as_deref() else {
        return false;
    };
    if item.kind == "list" {
        let old = before.as_array().cloned().unwrap_or_default();
        let new = after.as_array().cloned().unwrap_or_default();
        return if safer == "lower" {
            new.iter().any(|entry| !old.contains(entry))
        } else {
            old.iter().any(|entry| !new.contains(entry))
        };
    }
    match (rank(item, before), rank(item, after)) {
        (Some(old), Some(new)) if safer == "lower" => new > old,
        (Some(old), Some(new)) => new < old,
        _ => false,
    }
}

fn haiku_banned(values: &BTreeMap<String, (Value, Source)>) -> bool {
    values.get("haiku").and_then(|(value, _)| value.as_str()) == Some("never")
}

pub fn resolve(items: &[Declaration], layers: &[(Source, Table)]) -> Resolved {
    let mut values: BTreeMap<String, (Value, Source)> = items
        .iter()
        .map(|item| (item.key.clone(), (item.default.clone(), Source::Default)))
        .collect();
    let mut notes = Vec::new();
    for (source, table) in layers {
        for (key, value) in table {
            if MACHINE_ONLY.contains(&key.as_str()) {
                continue;
            }
            let Some(item) = find(items, key) else {
                notes.push(format!(
                    "{} sets {key}, which Cervello does not know, so it is skipped",
                    source.name()
                ));
                continue;
            };
            if let Err(error) = check(item, value) {
                notes.push(format!("{} is skipped, {error}", source.name()));
                continue;
            }
            if item.model
                && haiku_banned(&values)
                && value
                    .as_str()
                    .is_some_and(|text| text.to_lowercase().contains("haiku"))
            {
                notes.push(format!(
                    "{} sets {key} to a Haiku model while haiku is never, so it is skipped",
                    source.name()
                ));
                continue;
            }
            let before = &values[key].0;
            if *source == Source::Project && looser(item, before, value) {
                notes.push(format!(
                    "the project file would loosen {key}, so it is skipped. Only you can loosen it, with cervello config set"
                ));
                continue;
            }
            values.insert(key.clone(), (value.clone(), *source));
        }
    }
    Resolved { values, notes }
}

pub fn shown(value: &Value) -> String {
    match value {
        Value::String(text) if text.is_empty() => "not set".to_string(),
        Value::String(text) => text.clone(),
        Value::Array(items) if items.is_empty() => "none".to_string(),
        Value::Array(items) => listed(items),
        other => other.to_string(),
    }
}
