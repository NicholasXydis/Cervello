use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::process::Command;

use cervello_core::models::Layout;
use cervello_core::platform::{self, System};

use super::{init, rollback, tools};

fn ask(question: &str, default: &str) -> String {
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

fn say(text: &str) {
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
        Err("the admin step did not finish, nothing more was changed".to_string())
    }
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
        .ok_or("no home folder is set")?;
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

pub fn init() -> (u8, String) {
    let (home, managed) = match places() {
        Ok(places) => places,
        Err(error) => return (1, error),
    };
    let options = init::Options {
        home,
        managed,
        program: None,
        guard: None,
        scanner: None,
        owner: owner(),
        ask: &ask,
        say: &say,
        privileged: &sudo,
        fetch: &tools::download,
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
    let layout: Result<Layout, String> =
        cervello_core::paths::resolve().map_err(|error| error.to_string());
    match layout.and_then(|layout| rollback::run(&layout, protected_too, &sudo, &say)) {
        Ok(code) => (code, String::new()),
        Err(error) => (1, format!("cervello rollback stopped, {error}")),
    }
}
