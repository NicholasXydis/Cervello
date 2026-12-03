use std::io::{BufRead, IsTerminal, Write};
use std::path::PathBuf;
use std::process::Command;

use cervello_core::models::Layout;
use cervello_core::platform::{self, System};

use super::probe::Real;
use super::repo::{self, Asked};
use super::{enforced, init, places, preflight, rollback, tools, uninstall, upgrade};

pub(super) fn ask(question: &str, default: &str) -> String {
    print!("{question} [{default}] ");
    let _ = std::io::stdout().flush();
    let mut line = String::new();
    let _ = std::io::stdin().lock().read_line(&mut line);
    let answer = line.trim();
    if answer.is_empty() {
        default.to_string()
    } else {
        answer.to_string()
    }
}

pub(super) fn say(text: &str) {
    println!("{text}");
}

fn sudo(script: &str) -> Result<(), String> {
    let status = Command::new("sudo")
        .args(["/bin/sh", "-c", script])
        .status()
        .map_err(|error| format!("sudo did not start, {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err("the admin step did not finish".to_string())
    }
}

fn test_copy() -> bool {
    cfg!(feature = "test-root") && std::env::var_os("CERVELLO_TEST_ROOT").is_some()
}

fn plain(script: &str) -> Result<(), String> {
    let status = Command::new("/bin/sh")
        .args(["-c", script])
        .status()
        .map_err(|error| format!("sh did not start, {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err("the admin step did not finish".to_string())
    }
}

pub(super) fn admin() -> &'static dyn Fn(&str) -> Result<(), String> {
    if test_copy() { &plain } else { &sudo }
}

fn places() -> Result<(PathBuf, PathBuf), String> {
    if cfg!(feature = "test-root")
        && let Some(root) = std::env::var_os("CERVELLO_TEST_ROOT")
    {
        let layout = cervello_core::paths::test_root(&PathBuf::from(root));
        return Ok((layout.home, layout.managed));
    }
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .filter(|home| PathBuf::from(home).is_absolute())
        .ok_or("no full home folder path is set in HOME")?;
    Ok((
        PathBuf::from(home),
        platform::managed_dir(System::current()),
    ))
}

fn owner() -> Option<String> {
    let group = if System::current() == System::MacOs {
        "wheel"
    } else {
        "root"
    };
    Some(format!("root:{group}"))
}

fn act(program: &str, args: &[&str]) -> Result<(), String> {
    let status = Command::new(program)
        .args(args)
        .status()
        .map_err(|error| format!("{program} did not start, {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{program} stopped with an error"))
    }
}

pub(super) fn cwd() -> PathBuf {
    std::env::current_dir().unwrap_or_default()
}

pub fn check() -> (u8, String) {
    match places() {
        Ok((home, _)) => {
            let lines = preflight::run(&Real, System::current(), &home);
            (
                u8::from(preflight::blocked(&lines)),
                preflight::show(&lines),
            )
        }
        Err(error) => (1, error),
    }
}

pub(super) fn keyboard(verb: &str) -> Result<(), (u8, String)> {
    if test_copy() {
        return Ok(());
    }
    if std::io::stdin().is_terminal() {
        Ok(())
    } else {
        Err((
            1,
            format!(
                "cervello {verb} asks for your typed yes. Run it yourself in your own terminal"
            ),
        ))
    }
}

pub fn init(preset: Option<&str>) -> (u8, String) {
    if let Err(found) = keyboard("init") {
        return found;
    }
    let (home, managed) = match places() {
        Ok(places) => places,
        Err(error) => return (1, error),
    };
    let preset = preset.map(|folder| cwd().join(folder));
    let options = init::Options {
        home,
        managed,
        program: None,
        guard: None,
        scanner: None,
        owner: if test_copy() { None } else { owner() },
        ask: &ask,
        say: &say,
        privileged: admin(),
        fetch: &tools::download,
        probe: &Real,
        system: System::current(),
        preset,
        act: &act,
        apps: !test_copy(),
    };
    match init::run(&options) {
        Ok(code) => (code, String::new()),
        Err(error) => (
            1,
            format!("cervello init stopped, {error}. The installed release stays live"),
        ),
    }
}

pub fn rollback(protected_too: bool) -> (u8, String) {
    if let Err(found) = keyboard("rollback") {
        return found;
    }
    let layout: Result<Layout, String> =
        cervello_core::paths::resolve().map_err(|error| error.to_string());
    let asked = rollback::Asked {
        privileged: admin(),
        say: &say,
        ask: &ask,
    };
    match layout.and_then(|layout| rollback::run(&layout, protected_too, &asked)) {
        Ok(code) => (code, String::new()),
        Err(error) => (1, format!("cervello rollback stopped, {error}")),
    }
}

pub(super) fn installed() -> Result<Layout, (u8, String)> {
    cervello_core::paths::resolve().map_err(|error| {
        (
            1,
            format!("cervello cannot find the install, {error}. Run cervello init first"),
        )
    })
}

pub fn repo(words: &[&str]) -> (u8, String) {
    if words != ["list"]
        && let Err(found) = keyboard("repo")
    {
        return found;
    }
    let layout = match installed() {
        Ok(layout) => layout,
        Err(found) => return found,
    };
    let comments =
        cervello_core::files::read_toml::<toml::Table>(&layout.preset().join("preset.toml"))
            .ok()
            .and_then(|table| {
                table
                    .get("comments")
                    .and_then(toml::Value::as_str)
                    .map(str::to_string)
            })
            .unwrap_or_else(|| "none".to_string());
    let here = cwd();
    let asked = Asked {
        ask: &ask,
        cwd: &here,
        comments,
    };
    match repo::run(&layout, words, &asked) {
        Ok(text) => (0, text),
        Err(error) => (2, error),
    }
}

pub fn places_now() -> (u8, String) {
    match installed() {
        Ok(layout) => places::show(&places::list(&layout)),
        Err(found) => found,
    }
}

pub fn status() -> (u8, String) {
    match installed() {
        Ok(layout) => (
            0,
            enforced::report(&layout, &cwd(), cervello_core::clock::now()),
        ),
        Err(found) => found,
    }
}

fn leftover() -> Option<cervello_core::models::Layout> {
    let (home, managed) = places().ok()?;
    let config: super::profile::Config =
        cervello_core::files::read_toml(&home.join(".cervello").join("config.toml")).ok()?;
    let vault = PathBuf::from(&config.vault);
    vault
        .is_absolute()
        .then(|| cervello_core::models::Layout::new(home, vault, managed))
}

pub fn uninstall() -> (u8, String) {
    if let Err(found) = keyboard("uninstall") {
        return found;
    }
    let layout = match installed().or_else(|found| leftover().ok_or(found)) {
        Ok(layout) => layout,
        Err(found) => return found,
    };
    let asked = uninstall::Asked {
        privileged: admin(),
        say: &say,
        ask: &ask,
    };
    match uninstall::run(&layout, &asked) {
        Ok(code) => (code, String::new()),
        Err(error) => (1, format!("cervello uninstall stopped, {error}")),
    }
}

pub fn upgrade(wheel: &str) -> (u8, String) {
    if let Err(found) = keyboard("upgrade") {
        return found;
    }
    match upgrade::run(&cwd().join(wheel), &ask, &say, &upgrade::launch) {
        Ok(code) => (code, String::new()),
        Err(error) => (1, format!("cervello upgrade stopped, {error}")),
    }
}
