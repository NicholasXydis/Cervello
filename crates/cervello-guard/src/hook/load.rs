use std::collections::{BTreeMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use cervello_core::models::{Layout, Record};
use cervello_core::paths::expand;
use cervello_core::state::State;
use cervello_core::{clock, files};
use toml::{Table, Value};

use crate::context::{Class, Context, Event, Scanner};
use crate::paths;
use crate::policy::{GuardPolicy, Settings, Sites};

const SCAN_LIMIT: Duration = Duration::from_secs(5);

pub fn context(layout: &Layout, event: &Event, now: u64) -> Result<Context, String> {
    let root = layout.cervello_root();
    let policy: GuardPolicy = files::read_toml(&root.join("policy").join("guard.toml"))
        .map_err(|error| error.to_string())?;
    let settings: Settings = files::read_toml(&root.join("policy").join("settings.toml"))
        .map_err(|error| error.to_string())?;
    let (healthy, helpers) = session(layout, &event.session_id);
    let home = paths::real(&layout.home);
    let vault = paths::real(&layout.vault);
    if paths::text(&layout.vault).is_empty() || paths::under(&home, &vault) {
        return Err(format!(
            "the vault {} is empty or holds the home folder, so every folder would count as your own. Fix it with cervello config",
            layout.vault.display()
        ));
    }
    let mut folders = registry(
        &layout.private().join("registry.toml"),
        &layout.home,
        &clock::day(now),
    )?;
    folders.push((vault.clone(), Class::Own));
    folders.push((paths::real(&layout.cache()), Class::Own));
    let program = layout.current().join("bin").join(if cfg!(windows) {
        "cervello.exe"
    } else {
        "cervello"
    });
    Ok(Context {
        protected: protected(&home, &vault, &settings),
        sites: sites(&root, event)?,
        policy,
        home,
        vault,
        program: program.to_string_lossy().to_string(),
        healthy,
        folders,
        job: std::env::var("CERVELLO_JOB").is_ok_and(|value| value == "1"),
        job_dir: std::env::var_os("CERVELLO_JOB_DIR")
            .filter(|dir| !dir.is_empty())
            .map(|dir| paths::real(&PathBuf::from(dir))),
        helpers,
        tiers: tiers(&layout.preset().join("connectors.toml"))?,
        scanner: Some(scanner(root.join("bin").join("betterleaks"))),
    })
}

fn sites(root: &Path, event: &Event) -> Result<HashSet<String>, String> {
    if event.tool_name != "WebFetch" {
        return Ok(HashSet::new());
    }
    let sites: Sites = files::read_toml(&root.join("policy").join("sites.toml"))
        .map_err(|error| error.to_string())?;
    Ok(sites.into_values().flatten().collect())
}

fn protected(home: &Path, vault: &Path, settings: &Settings) -> Vec<String> {
    let values = vec![
        ("home".to_string(), home.to_string_lossy().to_string()),
        ("vault".to_string(), vault.to_string_lossy().to_string()),
    ];
    settings
        .lists
        .protected
        .iter()
        .map(|pattern| expand(pattern, &values))
        .collect()
}

fn session(layout: &Layout, session: &str) -> (bool, usize) {
    let state = State::new(layout.state());
    let healthy = matches!(state.read::<Record>("health", session),
        Some(Record::Health { floor, sandbox, .. }) if floor == "ok" && sandbox == "ok");
    let helpers = match state.read::<Record>("helpers", session) {
        Some(Record::Helpers {
            pending, running, ..
        }) => pending.len() + running.len(),
        _ => 0,
    };
    (healthy, helpers)
}

fn optional_table(path: &Path) -> Result<Table, String> {
    if !path.exists() {
        return Ok(Table::new());
    }
    files::read_toml::<Table>(path).map_err(|error| error.to_string())
}

fn registry(path: &Path, home: &Path, today: &str) -> Result<Vec<(PathBuf, Class)>, String> {
    let table = optional_table(path)?;
    let Some(Value::Table(repos)) = table.get("repos") else {
        return Ok(Vec::new());
    };
    let mut found = Vec::new();
    for entry in repos.values().filter_map(Value::as_table) {
        let Some(raw) = entry.get("path").and_then(Value::as_str) else {
            continue;
        };
        let path = raw
            .strip_prefix("~/")
            .map_or_else(|| PathBuf::from(raw), |rest| home.join(rest));
        let mut class = Class::parse(entry.get("class").and_then(Value::as_str).unwrap_or(""));
        let ends = entry.get("ends").map(|value| {
            value
                .as_str()
                .map_or_else(|| value.to_string(), str::to_string)
        });
        if class == Class::Hackathon && ends.is_some_and(|ends| ends.as_str() < today) {
            class = Class::Own;
        }
        found.push((paths::real(&path), class));
    }
    Ok(found)
}

fn tiers(path: &Path) -> Result<BTreeMap<String, String>, String> {
    let table = optional_table(path)?;
    let Some(Value::Table(tools)) = table.get("tools") else {
        return Ok(BTreeMap::new());
    };
    Ok(tools
        .iter()
        .filter_map(|(name, tier)| tier.as_str().map(|tier| (name.clone(), tier.to_string())))
        .collect())
}

fn scanner(binary: PathBuf) -> Scanner {
    Box::new(move |text: &str| {
        let mut child = Command::new(&binary)
            .arg("stdin")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| format!("{} did not start, {error}", binary.display()))?;
        if let Some(mut input) = child.stdin.take() {
            input
                .write_all(text.as_bytes())
                .map_err(|error| error.to_string())?;
        }
        let started = Instant::now();
        loop {
            if let Some(status) = child.try_wait().map_err(|error| error.to_string())? {
                return match status.code() {
                    Some(0) => Ok(false),
                    Some(1) => Ok(true),
                    other => Err(format!("it ended with {other:?}")),
                };
            }
            if started.elapsed() > SCAN_LIMIT {
                let _ = child.kill();
                return Err("it took longer than five seconds".to_string());
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    })
}
