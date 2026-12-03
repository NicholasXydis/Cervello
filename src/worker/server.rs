use std::collections::BTreeMap;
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

#[derive(Deserialize, Default)]
struct Machines {
    #[serde(default)]
    machines: BTreeMap<String, Machine>,
}

#[derive(Deserialize)]
struct Machine {
    #[serde(default)]
    kind: String,
    #[serde(default)]
    address: String,
    #[serde(default)]
    user: String,
}

pub fn allowed(layout: &Layout) -> Result<Vec<String>, String> {
    let path = layout.current().join("policy").join("guard.toml");
    let guard: Guard = cervello_core::files::read_toml(&path).map_err(|error| error.to_string())?;
    Ok(guard.server.checks)
}

fn plain(text: &str) -> bool {
    !text.is_empty()
        && !text.starts_with('-')
        && text
            .chars()
            .all(|char| char.is_ascii_alphanumeric() || ".-_:".contains(char))
}

pub fn target(layout: &Layout, name: Option<&str>) -> Result<String, String> {
    let path = layout.preset().join("machines.toml");
    let machines: Machines = match fs::read_to_string(&path) {
        Ok(text) => toml::from_str(&text)
            .map_err(|error| format!("{}:1 is not valid TOML, {error}", path.display()))?,
        Err(_) => Machines::default(),
    };
    let servers: Vec<(&String, &Machine)> = machines
        .machines
        .iter()
        .filter(|(_, machine)| machine.kind == "server")
        .collect();
    let names: Vec<&str> = servers.iter().map(|(name, _)| name.as_str()).collect();
    let chosen = match (name, servers.as_slice()) {
        (_, []) => {
            return Err(format!(
                "{}:1 lists no server. Add one with kind = \"server\", address and user",
                path.display()
            ));
        }
        (None, [only]) => only.1,
        (None, _) => {
            return Err(format!(
                "several servers are listed, name one: cervello server <name> <check>, from {}",
                names.join(", ")
            ));
        }
        (Some(wanted), _) => servers
            .iter()
            .find(|(name, _)| name.as_str() == wanted)
            .map(|(_, machine)| *machine)
            .ok_or_else(|| {
                format!(
                    "no server is named {wanted}. Choose one of {}",
                    names.join(", ")
                )
            })?,
    };
    if !plain(&chosen.address) || !plain(&chosen.user) {
        return Err(format!(
            "{}:1 needs a plain address and user, letters, digits, dots, dashes, underscores and colons only",
            path.display()
        ));
    }
    Ok(format!("{}@{}", chosen.user, chosen.address))
}

pub fn command(
    layout: &Layout,
    checks: &[String],
    name: Option<&str>,
    check: &str,
) -> Result<Vec<String>, String> {
    if !checks.iter().any(|item| item == check) {
        return Err(format!(
            "{check} is not a server check. Choose one of {}",
            checks.join(", ")
        ));
    }
    let mut argv: Vec<String> = [
        "ssh",
        "-o",
        "BatchMode=yes",
        "-o",
        "StrictHostKeyChecking=yes",
        "-o",
    ]
    .iter()
    .map(|item| (*item).to_string())
    .collect();
    argv.push(format!("ConnectTimeout={CONNECT_SECONDS}"));
    argv.push("--".to_string());
    argv.push(target(layout, name)?);
    argv.push(check.to_string());
    Ok(argv)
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

pub fn check(layout: &Layout, name: Option<&str>, check: &str) -> (u8, String) {
    let argv = match allowed(layout).and_then(|checks| command(layout, &checks, name, check)) {
        Ok(argv) => argv,
        Err(error) => return (2, error),
    };
    match run(&argv, LIMIT) {
        Ok(code) => (u8::try_from(code).unwrap_or(1), String::new()),
        Err(error) => (1, error),
    }
}
