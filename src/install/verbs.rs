use super::command::{admin, ask, cwd, installed, keyboard, say};
use super::{options, rules, switch};

fn changing(words: &[&str]) -> bool {
    !matches!(words, [] | ["list"] | ["explain", _])
}

pub fn config(words: &[&str]) -> (u8, String) {
    if changing(words)
        && let Err(found) = keyboard("config")
    {
        return found;
    }
    let layout = match installed() {
        Ok(layout) => layout,
        Err(found) => return found,
    };
    let here = cwd();
    let asked = options::Asked {
        privileged: admin(),
        say: &say,
        ask: &ask,
        cwd: &here,
    };
    match options::config(&layout, words, &asked) {
        Ok(text) => (0, text),
        Err(error) => (2, error),
    }
}

pub fn rules(words: &[&str]) -> (u8, String) {
    if changing(words)
        && let Err(found) = keyboard("rules")
    {
        return found;
    }
    match installed() {
        Ok(layout) => match rules::run(&layout, words) {
            Ok(text) => (0, text),
            Err(error) => (2, error),
        },
        Err(found) => found,
    }
}

pub fn preset_use(name: &str) -> (u8, String) {
    if let Err(found) = keyboard("preset use") {
        return found;
    }
    let layout = match installed() {
        Ok(layout) => layout,
        Err(found) => return found,
    };
    let here = cwd();
    let asked = options::Asked {
        privileged: admin(),
        say: &say,
        ask: &ask,
        cwd: &here,
    };
    match switch::preset_use(&layout, name, &asked) {
        Ok(code) => (code, String::new()),
        Err(error) => (1, format!("cervello preset use stopped, {error}")),
    }
}

pub fn lessons(words: &[&str]) -> (u8, String) {
    if !matches!(words, [] | ["list"])
        && let Err(found) = keyboard("lessons")
    {
        return found;
    }
    match installed() {
        Ok(layout) => match super::learned::run(&layout, words, cervello_core::clock::now()) {
            Ok(text) => (0, text),
            Err(error) => (2, error),
        },
        Err(found) => found,
    }
}

pub fn doctor_fix() -> (u8, String) {
    if let Err(found) = keyboard("doctor --fix") {
        return found;
    }
    let layout = match installed() {
        Ok(layout) => layout,
        Err(found) => return found,
    };
    let asked = super::repair::Asked {
        say: &say,
        ask: &ask,
    };
    match super::repair::run(&layout, &asked) {
        Ok(code) => (code, String::new()),
        Err(error) => (1, format!("cervello doctor --fix stopped, {error}")),
    }
}

pub fn machine_name(layout: &cervello_core::models::Layout) -> Result<String, String> {
    let name = options::machine(layout)?
        .get("machine")
        .and_then(toml::Value::as_str)
        .unwrap_or_default()
        .to_string();
    let fallback = super::first::nickname(cervello_core::platform::System::current());
    Ok(super::clean::safe_machine(&name, fallback).to_string())
}

pub fn restore(date: Option<&str>) -> (u8, String) {
    if let Err(found) = keyboard("init --restore") {
        return found;
    }
    let layout = match installed() {
        Ok(layout) => layout,
        Err(found) => return found,
    };
    let machine = match machine_name(&layout) {
        Ok(name) => name,
        Err(error) => return (1, format!("cervello init --restore stopped, {error}")),
    };
    let asked = super::clean::restore::Asked {
        say: &say,
        ask: &ask,
        machine: &machine,
        now: cervello_core::clock::now(),
    };
    let result = super::lock::exclusive(&layout.home, || {
        super::clean::restore::run(&layout, date, &asked)
    });
    match result {
        Ok(code) => (code, String::new()),
        Err(error) => (1, format!("cervello init --restore stopped, {error}")),
    }
}
