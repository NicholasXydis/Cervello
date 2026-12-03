use std::path::PathBuf;

use cervello_core::models::Layout;
use cervello_core::platform::System;
use toml::{Table, Value};

use super::init::Options;
use super::preflight::{self, Mark};
use super::repos::{self, Entry};
use super::{preset, scan};

fn yes(answer: &str) -> bool {
    matches!(answer.trim().to_lowercase().as_str(), "y" | "yes")
}

pub fn nickname(system: System) -> &'static str {
    match system {
        System::MacOs => "mac",
        System::Linux => "linux",
        System::Windows => "windows",
    }
}

pub fn gate(options: &Options) -> bool {
    let lines = preflight::run(options.probe, options.system, &options.home);
    (options.say)(&preflight::show(&lines));
    if preflight::blocked(&lines) {
        return false;
    }
    if lines
        .iter()
        .any(|line| line.name == "Obsidian" && line.mark == Mark::Fail)
    {
        obsidian(options);
    }
    true
}

pub fn first_install(home: &std::path::Path) -> bool {
    !home.join(".cervello").join("config.toml").exists()
}

fn obsidian(options: &Options) {
    if !options.apps
        || !first_install(&options.home)
        || options.system != System::MacOs
        || !options.probe.found("brew")
    {
        (options.say)(
            "Install Obsidian from obsidian.md when you like. Your notes work without it until then",
        );
        return;
    }
    if !yes(&(options.ask)(
        "Install Obsidian with Homebrew now, yes or no",
        "yes",
    )) {
        return;
    }
    if let Err(error) = (options.act)("brew", &["install", "--cask", "obsidian"]) {
        (options.say)(&format!(
            "Obsidian did not install, {error}. Install it from obsidian.md later"
        ));
    }
}

fn ask_missing(table: &mut Table, options: &Options) -> Result<(), String> {
    if !table.contains_key("comments") {
        let answer = (options.ask)(
            "Comments in your own code, none, allowed or required",
            "none",
        );
        let value = repos::checked("comment policy", answer.trim(), &repos::COMMENTS)?;
        table.insert("comments".to_string(), Value::String(value));
    }
    if !table.contains_key("agents") {
        let answer = (options.ask)(
            "Add on agents you plan to use, from codex, opencode and gemini, separated by commas, leave empty for none",
            "",
        );
        let agents = repos::agent_list(&answer)?;
        table.insert(
            "agents".to_string(),
            Value::Array(agents.into_iter().map(Value::String).collect()),
        );
    }
    if !table.contains_key("agent_commits") {
        let answer = (options.ask)(
            "May agents commit in your own repositories, yes or no",
            "no",
        );
        table.insert("agent_commits".to_string(), Value::Boolean(yes(&answer)));
    }
    Ok(())
}

pub fn settle_preset(layout: &Layout, options: &Options) -> Result<Table, String> {
    let target = layout.preset();
    let mut table = match &options.preset {
        Some(folder) => {
            let had = target.join("preset.toml").exists();
            let table = preset::adopt(folder, &target)?;
            if had {
                (options.say)(&format!(
                    "Your preset now comes from {}. Your rules were carried over and the copy it replaced is kept in {}",
                    folder.display(),
                    target.with_file_name(".preset.old").display()
                ));
            }
            table
        }
        None if target.join("preset.toml").exists() => preset::check(&target.join("preset.toml"))?,
        None => Table::new(),
    };
    ask_missing(&mut table, options)?;
    preset::write(&target, &table)?;
    if table.get("agent_commits").and_then(Value::as_bool) == Some(true) {
        (options.say)(
            "Saved. The guard still refuses every agent commit in this version, so you commit as before",
        );
    }
    Ok(table)
}

fn accounts(options: &Options) -> Vec<String> {
    (options.ask)(
        "Your user names on GitHub or another Git host, separated by commas, so your own repositories start as own",
        "",
    )
    .split(',')
    .map(|name| name.trim().to_lowercase())
    .filter(|name| !name.is_empty())
    .collect()
}

fn extra(options: &Options) -> Vec<PathBuf> {
    (options.ask)(
        "Other folders that hold your projects, separated by commas, leave empty for none",
        "",
    )
    .split(',')
    .map(str::trim)
    .filter(|path| !path.is_empty())
    .map(|path| super::profile::expand_home(path, &options.home))
    .collect()
}

fn classes(found: &[PathBuf], proposed: &[&str], options: &Options) -> Result<Vec<String>, String> {
    let listing: Vec<String> = found
        .iter()
        .zip(proposed)
        .map(|(path, class)| format!("  {class:<8} {}", path.display()))
        .collect();
    (options.say)(&format!(
        "These repositories are not listed yet. own lets agents work there, unknown allows only file reads\n{}",
        listing.join("\n")
    ));
    if yes(&(options.ask)("Use these classes, yes or no", "yes")) {
        return Ok(proposed.iter().map(|class| (*class).to_string()).collect());
    }
    found
        .iter()
        .zip(proposed)
        .map(|(path, class)| {
            let answer = (options.ask)(
                &format!(
                    "Class of {}, own, shared, unknown or scratch",
                    path.display()
                ),
                class,
            );
            repos::checked(
                "class",
                answer.trim(),
                &["own", "shared", "unknown", "scratch"],
            )
        })
        .collect()
}

pub fn projects(layout: &Layout, options: &Options, comments: &str) -> Result<(), String> {
    let mut registry = repos::load(layout)?;
    let folders = scan::folders(&options.home, &extra(options));
    let found = scan::fresh(layout, &registry, &folders);
    if found.is_empty() {
        return Ok(());
    }
    let names = accounts(options);
    let proposed: Vec<&str> = found
        .iter()
        .map(|repo| scan::proposed(repo, &names))
        .collect();
    let chosen = classes(&found, &proposed, options)?;
    for (path, class) in found.iter().zip(chosen) {
        let name = repos::name_for(&registry, path);
        let entry = Entry {
            path: path.to_string_lossy().to_string(),
            class,
            comments: comments.to_string(),
            agents: Vec::new(),
            ends: None,
        };
        registry.repos.insert(name, entry);
    }
    repos::save(layout, &registry)
}
