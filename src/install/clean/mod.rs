pub mod archive;
pub mod import;
mod notes;
pub mod restore;
pub mod scan;
mod secrets;
mod steps;

use std::collections::BTreeMap;

use cervello_core::models::Layout;
use serde::Deserialize;

use super::probe::Probe;
use scan::{BUILT, Item, KEPT, LATER};

pub struct Asked<'a> {
    pub say: &'a dyn Fn(&str),
    pub ask: &'a dyn Fn(&str, &str) -> String,
    pub probe: &'a dyn Probe,
    pub machine: &'a str,
    pub now: u64,
}

#[derive(Deserialize, Default)]
struct Choices {
    #[serde(default)]
    archive: Vec<String>,
    #[serde(default)]
    import: Vec<String>,
    #[serde(default)]
    remove: Vec<String>,
}

const ACTIONS: [&str; 4] = ["archive", "import", "remove", "keep"];
const IMPORTS: [&str; 3] = ["memory", "project-rules", "agent-setup"];
const ASKS: usize = 3;

pub fn done(layout: &Layout) -> bool {
    layout.state().join("fresh-start.toml").is_file()
}

fn defaults(layout: &Layout) -> Result<Choices, String> {
    let path = layout.preset().join("fresh-start.toml");
    if path.is_file() {
        return cervello_core::files::read_toml(&path).map_err(|error| error.to_string());
    }
    Ok(Choices {
        archive: vec!["agent-setup".to_string()],
        import: vec!["memory".to_string()],
        remove: Vec::new(),
    })
}

fn default_for(choices: &Choices, group: &str) -> String {
    let mut found: Vec<&str> = Vec::new();
    for (name, list) in [
        ("archive", &choices.archive),
        ("import", &choices.import),
        ("remove", &choices.remove),
    ] {
        if list.iter().any(|item| item == group) && (name != "import" || IMPORTS.contains(&group)) {
            found.push(name);
        }
    }
    if found.is_empty() {
        "keep".to_string()
    } else {
        found.join(", ")
    }
}

fn parse(group: &str, answer: &str) -> Result<Vec<String>, String> {
    let words: Vec<String> = answer
        .split([',', ' '])
        .map(|word| word.trim().to_lowercase())
        .filter(|word| !word.is_empty())
        .collect();
    if words.is_empty() || words.iter().any(|word| !ACTIONS.contains(&word.as_str())) {
        return Err(format!(
            "for {group} answer with archive, import, remove or keep"
        ));
    }
    if words.contains(&"keep".to_string()) && words.len() > 1 {
        return Err(format!("for {group} keep cannot go with another choice"));
    }
    if words.contains(&"archive".to_string()) && group == "sessions" {
        return Err("sessions cannot be archived, since transcripts can hold secrets and the vault syncs, so only remove or keep".to_string());
    }
    if words.contains(&"import".to_string()) && !IMPORTS.contains(&group) {
        return Err(format!(
            "{group} cannot be imported, only archived, removed or kept"
        ));
    }
    Ok(words.into_iter().filter(|word| word != "keep").collect())
}

fn overview(items: &[Item]) -> String {
    let mut lines = vec!["The clean start found what agents set up before".to_string()];
    for group in BUILT {
        let chosen: Vec<&Item> = items.iter().filter(|item| item.group == group).collect();
        if !chosen.is_empty() {
            let bytes = chosen.iter().map(|item| item.bytes).sum();
            lines.push(format!(
                "  {group}, {} items, {}",
                chosen.len(),
                scan::shown_size(bytes)
            ));
        }
    }
    lines.push(format!(
        "  {} are not built yet and stay as they are",
        LATER.join(", ")
    ));
    lines.push(format!(
        "  {} and connector entries always stay",
        KEPT.join(", ")
    ));
    lines.push("Archive copies a group into your vault and then moves it away. Remove moves it to the Trash. Keep leaves it".to_string());
    lines.join("\n")
}

fn choose(
    layout: &Layout,
    items: &[Item],
    asked: &Asked,
) -> Result<BTreeMap<String, Vec<String>>, String> {
    let choices = defaults(layout)?;
    let mut chosen = BTreeMap::new();
    for group in BUILT {
        if !items.iter().any(|item| item.group == group) {
            continue;
        }
        let default = default_for(&choices, group);
        let mut picked = Vec::new();
        for _ in 0..ASKS {
            let answer = (asked.ask)(
                &format!(
                    "What happens to {group}, archive, import, remove or keep, separated by commas"
                ),
                &default,
            );
            match parse(group, &answer) {
                Ok(found) => {
                    picked = found;
                    break;
                }
                Err(error) => (asked.say)(&format!(
                    "{error}. {group} stays as it is unless you answer again"
                )),
            }
        }
        chosen.insert(group.to_string(), picked);
    }
    Ok(chosen)
}

pub fn busy(asked: &Asked) -> bool {
    matches!(asked.probe.run("pgrep", &["-x", "claude"]), Some((0, _)))
}

fn leaving<'a>(archive: &[&'a str], remove: &[&'a str], archived: &[String]) -> Vec<&'a str> {
    let written = |group: &&str| archived.iter().any(|done| done == group);
    let mut found: Vec<&str> = remove
        .iter()
        .copied()
        .filter(|group| !archive.contains(group) || written(group))
        .collect();
    found.extend(archive.iter().copied().filter(written));
    found.sort_unstable();
    found.dedup();
    found
}

pub fn run(layout: &Layout, asked: &Asked) -> Result<u8, String> {
    let items = scan::scan(layout);
    if items.is_empty() {
        (asked.say)("The clean start found nothing agents set up before");
        steps::finish(layout, asked, None)?;
        return Ok(0);
    }
    (asked.say)(&overview(&items));
    let chosen = choose(layout, &items, asked)?;
    let wants = |action: &str| -> Vec<&str> {
        chosen
            .iter()
            .filter(|(_, actions)| actions.iter().any(|item| item == action))
            .map(|(group, _)| group.as_str())
            .collect()
    };
    if (!wants("archive").is_empty() || !wants("remove").is_empty()) && busy(asked) {
        (asked.say)(
            "A Claude Code session is open, so the clean start changed nothing. Close every session, then run cervello init again to do it",
        );
        return Ok(1);
    }
    let archived = steps::archive(layout, &items, &wants("archive"), asked)?;
    let imported = steps::import(layout, &items, &wants("import"), asked)?;
    let leaving = leaving(&wants("archive"), &wants("remove"), &archived.groups);
    let removed = steps::remove(layout, &items, &leaving, &archived.held, asked)?;
    if archived.groups.is_empty() && !imported && removed == 0 {
        (asked.say)("The clean start changed nothing, so cervello init offers it again next time");
        return Ok(1);
    }
    steps::finish(layout, asked, archived.folder.as_deref())?;
    let groups = |count: usize| {
        if count == 1 {
            "1 group".to_string()
        } else {
            format!("{count} groups")
        }
    };
    (asked.say)(&format!(
        "The clean start is done. {} archived, {} moved away. cervello init --restore puts the archive back",
        groups(archived.groups.len()),
        groups(removed)
    ));
    Ok(0)
}

pub fn safe_machine<'a>(machine: &'a str, fallback: &'a str) -> &'a str {
    let bad = machine.is_empty()
        || machine.contains(['/', '\\', ':'])
        || machine.starts_with('.')
        || machine.chars().any(char::is_control);
    if bad { fallback } else { machine }
}

pub fn offer(layout: &Layout, machine: &str, options: &super::init::Options) -> Result<(), String> {
    if done(layout) {
        return Ok(());
    }
    let answer = (options.ask)(
        "Run the clean start now, which shows everything agents set up before and changes nothing without your yes, yes or later",
        "later",
    );
    if !matches!(answer.trim().to_lowercase().as_str(), "y" | "yes") {
        return Ok(());
    }
    let asked = Asked {
        say: options.say,
        ask: options.ask,
        probe: options.probe,
        machine: safe_machine(machine, super::first::nickname(options.system)),
        now: cervello_core::clock::now(),
    };
    if let Err(error) = run(layout, &asked) {
        (options.say)(&format!(
            "The clean start stopped, {error}. The install goes on, and cervello init offers the clean start again next time"
        ));
    }
    Ok(())
}
