use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;

use super::{Asked, Runner, yes};

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Apps {
    #[serde(default)]
    pub brew: Vec<String>,
    #[serde(default)]
    pub cask: Vec<String>,
    #[serde(default)]
    pub apt: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Source {
    Brew,
    Cask,
    Apt,
}

pub fn plain(name: &str) -> bool {
    name.chars()
        .next()
        .is_some_and(|first| first.is_ascii_alphanumeric())
        && name
            .chars()
            .all(|letter| letter.is_ascii_alphanumeric() || "-_.+@".contains(letter))
}

pub fn wanted(
    groups: &super::plan::Groups,
    chosen: &[String],
    system: &str,
) -> Result<BTreeSet<(Source, String)>, String> {
    let mut found = BTreeSet::new();
    for name in chosen {
        let Some(apps) = groups
            .groups
            .get(name)
            .and_then(|group| group.apps.get(system))
        else {
            continue;
        };
        let lists = [
            (Source::Brew, &apps.brew),
            (Source::Cask, &apps.cask),
            (Source::Apt, &apps.apt),
        ];
        for (source, list) in lists {
            for app in list {
                if !plain(app) {
                    return Err(format!(
                        "{app} in the {name} group is not a plain package name"
                    ));
                }
                found.insert((source.clone(), app.clone()));
            }
        }
    }
    Ok(found)
}

fn present(runner: &dyn Runner, source: &Source, app: &str) -> bool {
    let words = |items: &[&str]| -> Vec<String> { items.iter().map(ToString::to_string).collect() };
    match source {
        Source::Apt => runner
            .output(
                "dpkg-query",
                &words(&["--show", "--showformat=${Status}", app]),
            )
            .is_ok_and(|text| text.split_whitespace().eq(["install", "ok", "installed"])),
        Source::Brew | Source::Cask => {
            let kind = if *source == Source::Brew {
                "--formula"
            } else {
                "--cask"
            };
            runner
                .output("brew", &words(&["list", kind, "--versions", app]))
                .is_ok_and(|text| !text.trim().is_empty())
        }
    }
}

fn manager(source: &Source) -> (&'static str, &'static str) {
    match source {
        Source::Apt => ("apt-get", "apt"),
        _ => ("brew", "Homebrew"),
    }
}

fn missing(
    wanted: BTreeSet<(Source, String)>,
    runner: &dyn Runner,
    asked: &Asked,
) -> Vec<(Source, String)> {
    let mut found: BTreeMap<&str, bool> = BTreeMap::new();
    let mut missing: Vec<(Source, String)> = Vec::new();
    let mut skipped: Vec<String> = Vec::new();
    for (source, app) in wanted {
        let (program, label) = manager(&source);
        let there = *found
            .entry(program)
            .or_insert_with(|| runner.output(program, &["--version".to_string()]).is_ok());
        if !there {
            skipped.push(format!("{app}, since {label} was not found"));
        } else if !present(runner, &source, &app) {
            missing.push((source, app));
        }
    }
    if !skipped.is_empty() {
        (asked.say)(&format!(
            "These apps were skipped\n  {}\nInstall the missing package manager, then run cervello setup again.",
            skipped.join("\n  ")
        ));
    }
    missing
}

fn install(source: &Source, apps: &[String], runner: &dyn Runner) -> Result<(), String> {
    let mut args: Vec<String> = match source {
        Source::Brew => vec!["install".into()],
        Source::Cask => vec!["install".into(), "--cask".into()],
        Source::Apt => {
            runner.shown("sudo", &["apt-get".to_string(), "update".to_string()])?;
            vec!["apt-get".into(), "install".into(), "-y".into()]
        }
    };
    args.extend(apps.iter().cloned());
    let program = if *source == Source::Apt {
        "sudo"
    } else {
        "brew"
    };
    runner.shown(program, &args).map_err(|error| {
        if *source == Source::Cask {
            format!("{error}. Homebrew also stops when the app is already in Applications from a download, and then that app stays as it is")
        } else {
            error
        }
    })
}

fn describe(missing: &[(Source, String)]) -> String {
    missing
        .iter()
        .map(|(source, app)| match source {
            Source::Brew => format!("  {app} from Homebrew"),
            Source::Cask => format!("  {app}, an app from Homebrew"),
            Source::Apt => format!("  {app} from apt, which asks for your password"),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn run(
    wanted: BTreeSet<(Source, String)>,
    runner: &dyn Runner,
    asked: &Asked,
) -> Result<(), String> {
    let missing = missing(wanted, runner, asked);
    if missing.is_empty() {
        return Ok(());
    }
    (asked.say)(&format!(
        "These apps come from your system's package manager, which installs its latest version, so they cannot be pinned like the mise tools\n{}",
        describe(&missing)
    ));
    if !yes(&(asked.ask)("Install these apps?", "n")) {
        (asked.say)("No app was installed.");
        return Ok(());
    }
    let mut installed: Vec<String> = Vec::new();
    let mut failed: Vec<String> = Vec::new();
    for source in [Source::Brew, Source::Cask, Source::Apt] {
        let apps: Vec<String> = missing
            .iter()
            .filter(|(kind, _)| *kind == source)
            .map(|(_, app)| app.clone())
            .collect();
        if apps.is_empty() {
            continue;
        }
        match install(&source, &apps, runner) {
            Ok(()) => installed.extend(apps),
            Err(error) => failed.push(format!("{} did not install, {error}", apps.join(", "))),
        }
    }
    if failed.is_empty() {
        (asked.say)("The apps are installed. cervello setup --undo leaves them installed.");
        return Ok(());
    }
    let done = if installed.is_empty() {
        "No app was installed".to_string()
    } else {
        format!("{} installed", installed.join(", "))
    };
    Err(format!("{done}. {}", failed.join(". ")))
}
