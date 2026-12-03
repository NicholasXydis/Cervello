use std::fs;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use cervello_core::models::Layout;
use serde::Deserialize;

pub const LIMIT: Duration = Duration::from_secs(60);
const CONNECT_SECONDS: u32 = 10;

#[derive(Deserialize)]
struct Guard {
    server: Checks,
}

#[derive(Deserialize)]
struct Checks {
    checks: Vec<String>,
}

pub fn allowed(layout: &Layout) -> Result<Vec<String>, String> {
    let path = layout.current().join("policy").join("guard.toml");
    let guard: Guard = cervello_core::files::read_toml(&path).map_err(|error| error.to_string())?;
    Ok(guard.server.checks)
}

fn host(layout: &Layout) -> Result<String, String> {
    let path = layout.private().join("registry.toml");
    let registry: toml::Table = fs::read_to_string(&path)
        .ok()
        .and_then(|text| toml::from_str(&text).ok())
        .unwrap_or_default();
    registry
        .get("server")
        .and_then(|server| server.get("host"))
        .and_then(toml::Value::as_str)
        .filter(|host| !host.is_empty())
        .map(str::to_string)
        .ok_or_else(|| {
            format!(
                "{}:1 has no server host, run cervello init to add one",
                path.display()
            )
        })
}

pub fn command(layout: &Layout, checks: &[String], check: &str) -> Result<Vec<String>, String> {
    if !checks.iter().any(|item| item == check) {
        return Err(format!(
            "{check} is not a server check. Choose one of {}",
            checks.join(", ")
        ));
    }
    let key = layout.secrets().join("server_ro");
    Ok(vec![
        "ssh".to_string(),
        "-i".to_string(),
        key.to_string_lossy().to_string(),
        "-o".to_string(),
        "IdentitiesOnly=yes".to_string(),
        "-o".to_string(),
        "BatchMode=yes".to_string(),
        "-o".to_string(),
        "StrictHostKeyChecking=yes".to_string(),
        "-o".to_string(),
        format!("ConnectTimeout={CONNECT_SECONDS}"),
        host(layout)?,
        check.to_string(),
    ])
}

pub fn run(argv: &[String], limit: Duration) -> Result<i32, String> {
    let (program, rest) = argv
        .split_first()
        .ok_or("the server check has no command")?;
    let mut child = Command::new(program)
        .args(rest)
        .stdin(Stdio::null())
        .spawn()
        .map_err(|error| format!("{program} did not start, {error}"))?;
    let started = Instant::now();
    loop {
        if let Some(status) = child.try_wait().map_err(|error| error.to_string())? {
            return Ok(status.code().unwrap_or(1));
        }
        if started.elapsed() > limit {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!(
                "the server did not answer within {} seconds, try again later",
                limit.as_secs()
            ));
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

pub fn check(layout: &Layout, check: &str) -> (u8, String) {
    let argv = match allowed(layout).and_then(|checks| command(layout, &checks, check)) {
        Ok(argv) => argv,
        Err(error) => return (2, error),
    };
    match run(&argv, LIMIT) {
        Ok(code) => (u8::try_from(code).unwrap_or(1), String::new()),
        Err(error) => (1, error),
    }
}
