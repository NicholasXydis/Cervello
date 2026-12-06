#![allow(dead_code)]

use std::fs;
use std::io::Write;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::time::Instant;

use serde_json::{Value, json};

pub fn call(root: Option<&Path>, input: &str) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_cervello-guard"));
    command
        .env_clear()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(root) = root {
        command.env("CERVELLO_TEST_ROOT", root);
    }
    let mut child = command.spawn().unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

#[cfg(unix)]
pub fn install(root: &Path) {
    let managed = root.join("managed").join("cervello");
    fs::create_dir_all(managed.join("policy")).unwrap();
    fs::create_dir_all(managed.join("bin")).unwrap();
    for name in [
        "guard.toml",
        "settings.toml",
        "sites.toml",
        "sites-stacks.toml",
        "sites-languages.toml",
    ] {
        fs::copy(
            Path::new("policy").join(name),
            managed.join("policy").join(name),
        )
        .unwrap();
    }
    let home = root.join("home");
    fs::write(
        managed.join("install.toml"),
        format!("home = {:?}\nvault = {:?}\n", home, root.join("vault")),
    )
    .unwrap();
    let scanner = managed.join("bin").join("betterleaks");
    fs::write(
        &scanner,
        "#!/bin/sh\ngrep -q LEAK-CANARY && exit 1\nexit 0\n",
    )
    .unwrap();
    fs::set_permissions(&scanner, fs::Permissions::from_mode(0o755)).unwrap();
    fs::create_dir_all(home.join("proj")).unwrap();
    fs::create_dir_all(home.join(".cervello").join("private")).unwrap();
    fs::write(
        home.join(".cervello/private/registry.toml"),
        format!(
            "[repos.proj]\npath = {:?}\nclass = \"own\"\n",
            home.join("proj")
        ),
    )
    .unwrap();
    let health = json!({"kind": "health", "session": "s", "at": "2026-11-30T10:00:00Z", "floor": "ok", "sandbox": "ok", "login": "subscription", "version": "x"});
    fs::create_dir_all(home.join(".cervello/state/health")).unwrap();
    fs::write(
        home.join(".cervello/state/health/s.json"),
        health.to_string(),
    )
    .unwrap();
}

pub fn event(root: &Path, tool: &str, input: Value, session: &str) -> String {
    json!({"tool_name": tool, "tool_input": input, "cwd": root.join("home/proj"), "session_id": session, "tool_use_id": format!("t{}", rand_id())}).to_string()
}

pub fn rand_id() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos()
}

pub fn answer(output: &std::process::Output) -> Value {
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap_or(Value::Null)
}

pub fn decisions(root: &Path) -> String {
    let folder = root.join("home/.cervello/state/decisions");
    fs::read_dir(folder)
        .map(|entries| {
            entries
                .flatten()
                .map(|entry| fs::read_to_string(entry.path()).unwrap())
                .collect()
        })
        .unwrap_or_default()
}

pub fn slowest(root: &Path, input: &str) -> u128 {
    let mut times: Vec<u128> = (0..100)
        .map(|_| {
            let started = Instant::now();
            call(Some(root), input);
            started.elapsed().as_millis()
        })
        .collect();
    times.sort_unstable();
    times[98]
}

pub fn limit() -> u128 {
    let limits: toml::Table =
        toml::from_str(&fs::read_to_string("policy/limits.toml").unwrap()).unwrap();
    limits["guard"]["max_ms"].as_integer().unwrap() as u128
}
