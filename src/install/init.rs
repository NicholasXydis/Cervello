use std::path::{Path, PathBuf};

use cervello_core::models::Layout;

use super::protected::{self, Sources};
use super::tools::{self, Tools};
use super::{generate, profile, release, user};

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
}

fn yes(answer: &str) -> bool {
    matches!(answer.trim().to_lowercase().as_str(), "y" | "yes")
}

fn located(given: &Option<PathBuf>, name: &str) -> Result<PathBuf, String> {
    given
        .clone()
        .or_else(|| release::which(name))
        .ok_or_else(|| {
            format!("the program {name} is missing. Install the Cervello wheel with uv first")
        })
}

fn values(layout: &Layout) -> generate::Values {
    [
        ("home", layout.home.clone()),
        ("vault", layout.vault.clone()),
        ("root", layout.cervello_root()),
        ("release", layout.current()),
    ]
    .iter()
    .map(|(key, path)| (key.to_string(), path.to_string_lossy().to_string()))
    .collect()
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
    let program = located(&options.program, "cervello")?;
    let guard = located(&options.guard, "cervello-guard")?;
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
    };
    let home = layout.home.to_string_lossy().to_string();
    let vault = layout.vault.to_string_lossy().to_string();
    let tree = protected::stage(
        &layout.base().join("staging"),
        &sources,
        (&home, &vault, &id),
        &rendered,
    )?;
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
    if !prepared.shown.is_empty()
        && let Err(error) = (options.privileged)(&protected::apply_script(
            &prepared.tree,
            &layout.managed,
            options.owner.as_deref(),
        ))
    {
        user::restore(&undo);
        return Err(error);
    }
    let finished = caches(layout).and_then(|()| release::activate(layout, &prepared.release));
    if let Err(error) = finished {
        if !prepared.shown.is_empty() {
            let _ = (options.privileged)(&protected::rollback_script(&layout.managed));
        }
        user::restore(&undo);
        return Err(error);
    }
    Ok(())
}

pub fn run(options: &Options) -> Result<u8, String> {
    let config = profile::setup(&options.home, options.ask)?;
    let layout = Layout::new(
        &options.home,
        profile::expand_home(&config.vault, &options.home),
        &options.managed,
    );
    let prepared = prepare(&layout, options)?;
    if !agreed(&layout, &prepared, options) {
        (options.say)("Nothing changed. The new release waits and the installed one stays live");
        return Ok(1);
    }
    commit(&layout, &prepared, options)?;
    let id = prepared
        .release
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().to_string());
    (options.say)(&format!(
        "Installed release {id}. Start a new Claude Code session, then run cervello doctor"
    ));
    Ok(0)
}
