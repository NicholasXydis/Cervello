use super::command::{ask, cwd, installed, keyboard, say};
use super::lock;
use crate::modules::{self, Asked};

pub fn list(words: &[&str]) -> (u8, String) {
    if !words.is_empty() {
        return (2, "cervello list takes no options yet".to_string());
    }
    let layout = match installed() {
        Ok(layout) => layout,
        Err(found) => return found,
    };
    match modules::list(&layout, &layout.current(), &cwd()) {
        Ok(text) => (0, text),
        Err(error) => (1, format!("cervello list stopped, {error}")),
    }
}

pub fn change(verb: &str, words: &[&str]) -> (u8, String) {
    let shown = if words.is_empty() {
        verb.to_string()
    } else {
        format!("{verb} {}", words.join(" "))
    };
    if let Err(found) = keyboard(&shown) {
        return found;
    }
    let layout = match installed() {
        Ok(layout) => layout,
        Err(found) => return found,
    };
    let release = layout.current();
    let stamp = format!("modules-{}", cervello_core::clock::now());
    let asked = Asked {
        say: &say,
        ask: &ask,
        stamp: &stamp,
    };
    let result = lock::exclusive(&layout.home, || match (verb, words) {
        ("add", [name]) => modules::add(&layout, &release, name, &asked),
        ("remove", [name]) => modules::remove(&layout, &release, name, &asked),
        ("update", []) => modules::update::run(&layout, &release, &asked),
        ("update", ["--undo"]) => modules::update::undo(&layout, &release, &asked),
        ("sync", []) => modules::sync(&layout, &release, &asked),
        _ => Err(format!(
            "cervello {shown} is not a form Cervello knows. Use add <name>, remove <name>, update, update --undo or sync"
        )),
    });
    match result {
        Ok(code) => (code, String::new()),
        Err(error) => (1, format!("cervello {verb} stopped, {error}")),
    }
}

struct System;

impl crate::setup::Runner for System {
    fn output(&self, program: &str, args: &[String]) -> Result<String, String> {
        let found = std::process::Command::new(program)
            .args(args)
            .stdin(std::process::Stdio::null())
            .output()
            .map_err(|error| format!("{program} did not start, {error}"))?;
        if found.status.success() {
            Ok(String::from_utf8_lossy(&found.stdout).to_string())
        } else {
            Err(format!(
                "{program} {} ended with {}, {}",
                args.join(" "),
                found.status,
                String::from_utf8_lossy(&found.stderr).trim()
            ))
        }
    }

    fn shown(&self, program: &str, args: &[String]) -> Result<(), String> {
        let status = std::process::Command::new(program)
            .args(args)
            .status()
            .map_err(|error| format!("{program} did not start, {error}"))?;
        if status.success() {
            Ok(())
        } else {
            Err(format!("{program} {} ended with {status}", args.join(" ")))
        }
    }
}

pub fn setup(words: &[&str]) -> (u8, String) {
    if let Err(found) = keyboard("setup") {
        return found;
    }
    let layout = match installed() {
        Ok(layout) => layout,
        Err(found) => return found,
    };
    let release = layout.current();
    let stamp = format!("{}", cervello_core::clock::now());
    let asked = crate::setup::Asked {
        say: &say,
        ask: &ask,
        stamp: &stamp,
        system: std::env::consts::OS,
    };
    let result = lock::exclusive(&layout.home, || {
        if words == ["--undo"] {
            return crate::setup::undo(&layout, &asked);
        }
        let chosen = crate::setup::plan::chosen(words, &release)?;
        crate::setup::run(&layout, &release, &chosen, &System, &asked)
    });
    match result {
        Ok(code) => (code, String::new()),
        Err(error) => (1, format!("cervello setup stopped, {error}")),
    }
}
