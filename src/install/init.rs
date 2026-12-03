use std::path::{Path, PathBuf};

use cervello_core::models::Layout;
use cervello_core::platform::System;
use toml::Value;

use super::probe::Probe;
use super::protected::{self, Sources};
use super::tools::{self, Tools};
use super::{first, generate, profile, release, scripts, user};

pub type Act<'a> = &'a dyn Fn(&str, &[&str]) -> Result<(), String>;

pub struct Options<'a> {
    pub home: PathBuf,
    pub managed: PathBuf,
    pub program: Option<PathBuf>,
    pub guard: Option<PathBuf>,
    pub scanner: Option<PathBuf>,
    pub owner: Option<String>,
    pub ask: &'a dyn Fn(&str, &str) -> String,
    pub say: &'a dyn Fn(&str),
    pub privileged: &'a dyn Fn(&str) -> Result<(), String>,
    pub fetch: &'a dyn Fn(&str, &Path) -> Result<(), String>,
    pub probe: &'a dyn Probe,
    pub system: System,
    pub preset: Option<PathBuf>,
    pub act: Act<'a>,
    pub apps: bool,
}

fn yes(answer: &str) -> bool {
    matches!(answer.trim().to_lowercase().as_str(), "y" | "yes")
}

pub fn pieces(program: Option<&Path>, guard: Option<&Path>) -> Result<(PathBuf, PathBuf), String> {
    let program = match program {
        Some(path) => path.to_path_buf(),
        None => release::running()?,
    };
    let guard = guard.map_or_else(
        || release::beside(&program, "cervello-guard"),
        Path::to_path_buf,
    );
    if !release::runnable(&guard) {
        return Err(format!(
            "{} is missing or cannot run, so this install of Cervello is incomplete. Reinstall the Cervello wheel with uv",
            guard.display()
        ));
    }
    Ok((program, guard))
}

fn pair(options: &Options) -> Result<(PathBuf, PathBuf), String> {
    pieces(options.program.as_deref(), options.guard.as_deref())
}

fn values(layout: &Layout) -> generate::Values {
    let mut found: generate::Values = [
        ("home", layout.home.clone()),
        ("vault", layout.vault.clone()),
        ("root", layout.cervello_root()),
        ("release", layout.current()),
    ]
    .iter()
    .map(|(key, path)| (key.to_string(), path.to_string_lossy().to_string()))
    .collect();
    let fresh = if super::clean::done(layout) {
        "yes"
    } else {
        "no"
    };
    found.push(("fresh".to_string(), fresh.to_string()));
    found
}

fn caches(layout: &Layout) -> Result<(), String> {
    let cache = layout.cache();
    std::fs::create_dir_all(cache.join("npm")).map_err(|error| error.to_string())?;
    let uv = cache.join("uv");
    std::fs::create_dir_all(&uv).map_err(|error| error.to_string())?;
    std::fs::write(uv.join("gitmarker"), b"").map_err(|error| error.to_string())?;
    let mut buckets: Vec<PathBuf> = std::fs::read_dir(&uv)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with("sdists-v"))
        })
        .collect();
    if buckets.is_empty() {
        buckets.push(uv.join("sdists-v9"));
    }
    for bucket in buckets {
        std::fs::create_dir_all(&bucket).map_err(|error| error.to_string())?;
        let link = bucket.join(".git");
        if !link.is_symlink() {
            let _ = std::fs::remove_file(&link);
            link_to(&link)?;
        }
    }
    Ok(())
}

#[cfg(unix)]
fn link_to(link: &Path) -> Result<(), String> {
    std::os::unix::fs::symlink("../gitmarker", link).map_err(|error| error.to_string())
}

#[cfg(not(unix))]
fn link_to(_link: &Path) -> Result<(), String> {
    Ok(())
}

struct Prepared {
    release: PathBuf,
    tree: PathBuf,
    shown: Vec<String>,
    changes: user::Changes,
}

fn prepare(layout: &Layout, options: &Options) -> Result<Prepared, String> {
    let (program, guard) = pair(options)?;
    let release = release::place(layout, &program)?;
    let id = release
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().to_string());
    let values = values(layout);
    let rendered = generate::render(&release, &values)?;
    let scanner = match &options.scanner {
        Some(path) => path.clone(),
        None => {
            let tools: Tools =
                cervello_core::files::read_toml(&release.join("policy").join("tools.toml"))
                    .map_err(|error| error.to_string())?;
            tools::betterleaks(&tools, &layout.base(), options.fetch)?
        }
    };
    let sources = Sources {
        guard: &guard,
        policy: &release.join("policy"),
        scanner: &scanner,
        agents: &release.join("agents"),
    };
    let home = layout.home.to_string_lossy().to_string();
    let vault = layout.vault.to_string_lossy().to_string();
    let tree = protected::stage(
        &layout.base().join("staging"),
        &sources,
        (&home, &vault, &id),
        &rendered,
    )?;
    super::smoke::rules(&tree.join("cervello").join("policy"), layout)?;
    if layout
        .managed
        .join("cervello")
        .join("install.toml")
        .exists()
    {
        super::smoke::check(&guard, layout)?;
    }
    let shown = protected::changes(&tree, &layout.managed);
    let changes = user::plan(layout, &release, &rendered["user-CLAUDE.md"]);
    Ok(Prepared {
        release,
        tree,
        shown,
        changes,
    })
}

fn agreed(layout: &Layout, prepared: &Prepared, options: &Options) -> bool {
    if !prepared.changes.writes.is_empty() || !prepared.changes.removes.is_empty() {
        (options.say)(&format!(
            "These files in your home folder change and apply to every Claude Code session\n{}",
            user::describe(&prepared.changes, &layout.home)
        ));
        if !yes(&(options.ask)(
            "Apply these changes to your Claude Code setup, yes or no",
            "no",
        )) {
            return false;
        }
    }
    if !prepared.shown.is_empty() {
        (options.say)(&prepared.shown.join("\n"));
        if !yes(&(options.ask)(
            "Install these protected changes with sudo, yes or no",
            "no",
        )) {
            return false;
        }
    }
    true
}

fn commit(layout: &Layout, prepared: &Prepared, options: &Options) -> Result<(), String> {
    let id = prepared
        .release
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().to_string());
    let undo = user::apply(layout, &prepared.changes, &id)?;
    let floor = !prepared.shown.is_empty();
    let finished = if floor {
        (options.privileged)(&scripts::apply_script(
            &prepared.tree,
            &layout.managed,
            options.owner.as_deref(),
        ))
    } else {
        Ok(())
    }
    .and_then(|()| caches(layout))
    .and_then(|()| release::activate(layout, &prepared.release));
    if let Err(error) = finished {
        let mut said = error;
        if floor
            && let Err(undo_error) =
                (options.privileged)(&scripts::undo_script(&layout.managed, &id))
        {
            said = format!(
                "{said}. Putting the protected files back also failed, {undo_error}. Run cervello doctor"
            );
        }
        user::restore(&undo);
        return Err(said);
    }
    Ok(())
}

pub fn run(options: &Options) -> Result<u8, String> {
    if !first::gate(options) {
        (options.say)(
            "cervello init stopped before changing anything. Fix the lines marked fail, then run it again",
        );
        return Ok(1);
    }
    if let Some(folder) = &options.preset {
        super::preset::check(&folder.join("preset.toml"))?;
    }
    super::lock::exclusive(&options.home, || locked(options))
}

fn locked(options: &Options) -> Result<u8, String> {
    user::owned_list(&Layout::new(
        &options.home,
        PathBuf::new(),
        &options.managed,
    ))?;
    let config = profile::setup(&options.home, options.ask, first::nickname(options.system))?;
    let layout = Layout::new(
        &options.home,
        profile::expand_home(&config.vault, &options.home),
        &options.managed,
    );
    let preset = first::settle_preset(&layout, options)?;
    let comments = preset
        .get("comments")
        .and_then(Value::as_str)
        .unwrap_or("none");
    first::projects(&layout, options, comments)?;
    profile::folders(&layout)?;
    super::clean::offer(&layout, &config.machine, options)?;
    let prepared = prepare(&layout, options)?;
    if !agreed(&layout, &prepared, options) {
        (options.say)(
            "Your answers are saved in ~/.cervello. The protected files, the live release and your Claude Code setup did not change",
        );
        return Ok(1);
    }
    commit(&layout, &prepared, options)?;
    let id = prepared
        .release
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().to_string());
    (options.say)(&format!(
        "Installed release {id}. Start a new Claude Code session, then run cervello doctor. In Obsidian, add the Spaced Repetition plugin yourself, since agents cannot touch .obsidian"
    ));
    Ok(0)
}
