use std::fs;
use std::path::Path;

use serde_json::Value;

use crate::context::Event;
use crate::policy::TableRule;

pub fn new_text(event: &Event) -> &str {
    let key = match event.tool_name.as_str() {
        "Write" => "content",
        "NotebookEdit" => "new_source",
        _ => "new_string",
    };
    event.text(key).unwrap_or_default()
}

pub fn resulting_text(event: &Event, path: &Path) -> String {
    match event.tool_name.as_str() {
        "Write" => event.text("content").unwrap_or_default().to_string(),
        "NotebookEdit" => event.text("new_source").unwrap_or_default().to_string(),
        _ => {
            let before = fs::read_to_string(path).unwrap_or_default();
            let old = event.text("old_string").unwrap_or_default();
            let new = event.text("new_string").unwrap_or_default();
            if old.is_empty() {
                format!("{before}{new}")
            } else if event.flag("replace_all") {
                before.replace(old, new)
            } else {
                before.replacen(old, new, 1)
            }
        }
    }
}

fn parse(name: &str, text: &str) -> Option<Value> {
    if text.trim().is_empty() {
        return Some(Value::Object(serde_json::Map::new()));
    }
    if name.ends_with(".toml") {
        let table: toml::Table = toml::from_str(text).ok()?;
        return serde_json::to_value(table).ok();
    }
    serde_json::from_str(text).ok()
}

fn lookup<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    key.split('.')
        .try_fold(value, |inner, part| inner.get(part))
}

pub fn changes_run_later_table(path: &Path, after: &str, rules: &[TableRule]) -> bool {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let Some(rule) = rules.iter().find(|rule| rule.file.to_lowercase() == name) else {
        return false;
    };
    let before = fs::read_to_string(path).unwrap_or_default();
    let old = parse(&name, &before).unwrap_or(Value::Null);
    let Some(new) = parse(&name, after) else {
        return true;
    };
    rule.keys
        .iter()
        .any(|key| lookup(&old, key) != lookup(&new, key))
}
