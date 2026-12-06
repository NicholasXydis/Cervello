pub mod apps;
pub mod dotfiles;
pub mod plan;

use std::fs;
use std::path::{Path, PathBuf};

use cervello_core::models::Layout;

pub trait Runner {
    fn output(&self, program: &str, args: &[String]) -> Result<String, String>;
    fn shown(&self, program: &str, args: &[String]) -> Result<(), String>;
}

pub struct Asked<'a> {
    pub say: &'a dyn Fn(&str),
    pub ask: &'a dyn Fn(&str, &str) -> String,
    pub stamp: &'a str,
    pub system: &'a str,
}

const ABSENT: &str = "absent";

fn backups(layout: &Layout) -> PathBuf {
    layout.state().join("backups").join("setup")
}

pub(crate) fn keep(layout: &Layout, stamp: &str) -> Result<(), String> {
    let folder = backups(layout).join(stamp);
    if folder.exists() {
        return Ok(());
    }
    fs::create_dir_all(&folder)
        .map_err(|error| format!("{}:1 cannot be made, {error}", folder.display()))?;
    let config = plan::mise_config(&layout.home);
    let copy = folder.join("mise-config.toml");
    let kept = match fs::read(&config) {
        Ok(bytes) => fs::write(&copy, bytes),
        Err(_) => fs::write(folder.join(ABSENT), ""),
    };
    kept.map_err(|error| {
        let _ = fs::remove_dir_all(&folder);
        format!("{}:1 cannot be written, {error}", copy.display())
    })
}

fn put_back(layout: &Layout, folder: &Path) -> Result<(), String> {
    let config = plan::mise_config(&layout.home);
    if folder.join(ABSENT).exists() {
        return match fs::remove_file(&config) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                Err(format!("{}:1 cannot be removed, {error}", config.display()))
            }
            _ => Ok(()),
        };
    }
    let copy = folder.join("mise-config.toml");
    if !copy.exists() {
        return Ok(());
    }
    let bytes =
        fs::read(&copy).map_err(|error| format!("{}:1 cannot be read, {error}", copy.display()))?;
    fs::write(&config, bytes)
        .map_err(|error| format!("{}:1 cannot be written, {error}", config.display()))
}

pub(crate) fn yes(answer: &str) -> bool {
    matches!(answer.trim().to_lowercase().as_str(), "y" | "yes")
}

fn describe(steps: &[plan::Step]) -> String {
    steps
        .iter()
        .map(|step| match &step.from {
            Some(from) => format!(
                "  {} {from} becomes {}, for {}",
                step.tool, step.to, step.reason
            ),
            None => format!("  {} {}, for {}", step.tool, step.to, step.reason),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn install(
    layout: &Layout,
    steps: &[plan::Step],
    runner: &dyn Runner,
    stamp: &str,
) -> Result<(), String> {
    keep(layout, stamp)?;
    let mut args = vec!["use".to_string(), "--global".to_string()];
    args.extend(
        steps
            .iter()
            .map(|step| format!("{}@{}", step.tool, step.to)),
    );
    if let Err(error) = runner.shown("mise", &args) {
        let folder = backups(layout).join(stamp);
        put_back(layout, &folder)?;
        fs::remove_dir_all(&folder)
            .map_err(|error| format!("{}:1 cannot be removed, {error}", folder.display()))?;
        return Err(format!(
            "mise stopped, so your mise settings were put back. {error}"
        ));
    }
    Ok(())
}

pub fn run(
    layout: &Layout,
    release: &Path,
    chosen: &[String],
    runner: &dyn Runner,
    asked: &Asked,
) -> Result<u8, String> {
    let wanted = plan::wanted(layout, release, chosen)?;
    let apps = apps::wanted(&plan::groups(release)?, chosen, asked.system)?;
    let steps = plan::steps(&wanted, &plan::current(&layout.home)?);
    if runner.output("mise", &["--version".to_string()]).is_err() {
        (asked.say)(
            "mise is not installed. Install it with brew install mise on macOS or from https://mise.jdx.dev on Linux, then run cervello setup again.",
        );
        return Ok(1);
    }
    if steps.is_empty() {
        (asked.say)(&format!(
            "Every tool of {} is already pinned. Nothing changed in mise.",
            chosen.join(", ")
        ));
    } else {
        (asked.say)(&format!(
            "cervello setup pins these tools in your global mise settings and installs them\n{}",
            describe(&steps)
        ));
        if !yes(&(asked.ask)("Install these tools?", "n")) {
            (asked.say)("Nothing changed.");
            return Ok(1);
        }
        install(layout, &steps, runner, asked.stamp)?;
        (asked.say)("The tools are installed. cervello setup --undo puts your mise settings back.");
    }
    apps::run(apps, runner, asked)?;
    dotfiles::run(layout, runner, asked)
}

pub fn undo(layout: &Layout, asked: &Asked) -> Result<u8, String> {
    let mut stamps: Vec<String> = fs::read_dir(backups(layout))
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().to_string())
        .collect();
    stamps.sort();
    let Some(latest) = stamps.pop() else {
        return Err("there is no earlier setup to put back".to_string());
    };
    (asked.say)(
        "This puts your global mise settings and every dotfile chezmoi replaced back as they were before the last cervello setup, even if you changed them since. Installed tools stay on disk and mise stops using them. Apps from Homebrew or apt stay installed. Files chezmoi made new stay.",
    );
    if !yes(&(asked.ask)("Put them back?", "n")) {
        (asked.say)("Nothing changed.");
        return Ok(1);
    }
    let folder = backups(layout).join(&latest);
    put_back(layout, &folder)?;
    dotfiles::undo(layout, &folder)?;
    fs::remove_dir_all(&folder)
        .map_err(|error| format!("{}:1 cannot be removed, {error}", folder.display()))?;
    (asked.say)("Done.");
    Ok(0)
}
