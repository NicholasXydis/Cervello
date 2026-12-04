#![cfg(all(unix, feature = "test-root"))]

mod hook_support;

use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

use hook_support::{answer, call, event, install};
use serde_json::json;

fn job_call(root: &Path, input: &str, env: &[(&str, &Path)]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_cervello-guard"));
    command
        .env_clear()
        .env("CERVELLO_TEST_ROOT", root)
        .env("CERVELLO_JOB", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (key, value) in env {
        command.env(key, value);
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

fn refused(output: &Output) -> String {
    let found = answer(output);
    assert_eq!(found["hookSpecificOutput"]["permissionDecision"], "deny");
    found["hookSpecificOutput"]["permissionDecisionReason"]
        .as_str()
        .unwrap_or_default()
        .to_string()
}

fn write(root: &Path, file: &Path) -> String {
    event(
        root,
        "Write",
        json!({"file_path": file, "content": "x = 1\n"}),
        "s",
    )
}

#[test]
fn a_vault_that_holds_the_home_folder_blocks_every_call() {
    let root = tempfile::tempdir().unwrap();
    install(root.path());
    std::os::unix::fs::symlink(root.path(), root.path().join("vault")).unwrap();
    let output = call(
        Some(root.path()),
        &event(root.path(), "Bash", json!({"command": "ls"}), "s"),
    );
    assert_eq!(output.status.code(), Some(2));
    let said = String::from_utf8_lossy(&output.stderr);
    assert!(said.contains("holds the home folder"), "{said}");
}

#[test]
fn a_clean_edit_passes_and_a_protected_file_is_refused() {
    let root = tempfile::tempdir().unwrap();
    install(root.path());
    let clean = call(
        Some(root.path()),
        &write(root.path(), &root.path().join("home/proj/app.py")),
    );
    assert_eq!(clean.status.code(), Some(0));
    assert!(
        clean.stdout.is_empty(),
        "{}",
        String::from_utf8_lossy(&clean.stdout)
    );
    let settings = root.path().join("home/proj/.obsidian/app.json");
    let reason = refused(&call(Some(root.path()), &write(root.path(), &settings)));
    assert!(
        reason.contains("is protected. The owner changes it"),
        "{reason}"
    );
}

#[test]
fn a_scanner_that_hangs_is_stopped_and_the_edit_refused() {
    let root = tempfile::tempdir().unwrap();
    install(root.path());
    let scanner = root.path().join("managed/cervello/bin/betterleaks");
    fs::write(&scanner, "#!/bin/sh\nsleep 30\n").unwrap();
    fs::set_permissions(&scanner, fs::Permissions::from_mode(0o755)).unwrap();
    let started = Instant::now();
    let output = call(
        Some(root.path()),
        &write(root.path(), &root.path().join("home/proj/app.py")),
    );
    refused(&output);
    assert!(started.elapsed() < Duration::from_secs(20));
}

#[test]
fn an_unattended_job_writes_only_to_its_output_folder() {
    let root = tempfile::tempdir().unwrap();
    install(root.path());
    let out = root.path().join("home/proj/out");
    fs::create_dir_all(&out).unwrap();
    let job = [("CERVELLO_JOB_DIR", out.as_path())];
    let inside = job_call(root.path(), &write(root.path(), &out.join("a.txt")), &job);
    assert_eq!(inside.status.code(), Some(0));
    assert!(
        inside.stdout.is_empty(),
        "{}",
        String::from_utf8_lossy(&inside.stdout)
    );
    let elsewhere = job_call(
        root.path(),
        &write(root.path(), &root.path().join("home/proj/app.py")),
        &job,
    );
    let reason = refused(&elsewhere);
    assert!(reason.contains("unattended jobs write only"), "{reason}");
}

#[test]
fn a_connector_tool_gets_the_tier_the_preset_gives_it() {
    let root = tempfile::tempdir().unwrap();
    install(root.path());
    let preset = root.path().join("home/.cervello/preset");
    fs::create_dir_all(&preset).unwrap();
    fs::write(
        preset.join("connectors.toml"),
        "[tools]\n\"mcp__notes__search\" = \"read\"\n\"mcp__notes__send\" = \"never\"\n",
    )
    .unwrap();
    let tool = |name: &str| call(Some(root.path()), &event(root.path(), name, json!({}), "s"));
    let read = tool("mcp__notes__search");
    assert_eq!(read.status.code(), Some(0));
    assert!(
        read.stdout.is_empty(),
        "{}",
        String::from_utf8_lossy(&read.stdout)
    );
    let reason = refused(&tool("mcp__notes__send"));
    assert!(reason.contains("never list"), "{reason}");
}
