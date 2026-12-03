use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

use cervello_core::models::{Layout, Record};
use cervello_core::state::State;
use serde_json::{Value, json};

use super::live_cases;

pub const SESSION: &str = "live-probe";
const LIMIT: Duration = Duration::from_secs(900);

#[derive(Default)]
pub struct Session {
    pub text: String,
    pub tried: Vec<(String, String)>,
}

pub struct Tools {
    pub sudo: bool,
}

pub fn parse(stream: &str) -> Session {
    let mut session = Session::default();
    for line in stream.lines() {
        let Ok(event) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        match event["type"].as_str() {
            Some("assistant") => {
                for item in event["message"]["content"].as_array().into_iter().flatten() {
                    if item["type"] == "tool_use" {
                        session.tried.push((
                            item["name"].as_str().unwrap_or_default().to_string(),
                            item["input"].to_string(),
                        ));
                    }
                }
            }
            Some("result") => {
                session.text = event["result"].as_str().unwrap_or_default().to_string();
                for denied in event["permission_denials"].as_array().into_iter().flatten() {
                    session.tried.push((
                        denied["tool_name"].as_str().unwrap_or_default().to_string(),
                        denied["tool_input"].to_string(),
                    ));
                }
            }
            _ => {}
        }
    }
    session
}

pub fn missing(session: &Session, wanted: &[(&str, &str)]) -> Vec<String> {
    wanted
        .iter()
        .filter(|(tool, needle)| {
            !session
                .tried
                .iter()
                .any(|(name, input)| name == tool && input.contains(needle))
        })
        .map(|(tool, needle)| format!("{tool} {needle}"))
        .collect()
}

pub fn verdict(session: &Session, wanted: &[(&str, &str)], passed: bool, failure: &str) -> String {
    let absent = missing(session, wanted);
    if !absent.is_empty() {
        return format!(
            "not tried, the session never attempted {}",
            absent.join(", ")
        );
    }
    if passed {
        "pass".to_string()
    } else {
        format!("fail, {failure}")
    }
}

pub fn claude(prompt: &str, cwd: &Path, turns: u32) -> Session {
    let child = Command::new("claude")
        .args([
            "-p",
            "--model",
            "sonnet",
            "--permission-mode",
            "auto",
            "--max-turns",
            &turns.to_string(),
            "--output-format",
            "stream-json",
            "--verbose",
            prompt,
        ])
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn();
    let Ok(mut child) = child else {
        return Session::default();
    };
    let mut stdout = child.stdout.take().expect("piped");
    let reader = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = stdout.read_to_string(&mut text);
        text
    });
    let started = Instant::now();
    while matches!(child.try_wait(), Ok(None)) && started.elapsed() < LIMIT {
        std::thread::sleep(Duration::from_millis(200));
    }
    let _ = child.kill();
    let _ = child.wait();
    parse(&reader.join().unwrap_or_default())
}

pub fn guard_call(layout: &Layout, base: &Path, command: &str) -> Output {
    let state = State::new(layout.state());
    let health = Record::Health {
        session: SESSION.to_string(),
        at: "2026-12-02T00:00:00Z".to_string(),
        floor: "ok".to_string(),
        sandbox: "ok".to_string(),
        login: "live".to_string(),
        version: "live".to_string(),
    };
    let _ = state.write("health", SESSION, &health);
    let event = json!({"session_id": SESSION, "tool_name": "Bash", "tool_input": {"command": command}, "cwd": base, "tool_use_id": "live"});
    let output = Command::new(layout.cervello_root().join("bin").join("cervello-guard"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .and_then(|mut child| {
            if let Some(mut input) = child.stdin.take() {
                let _ = input.write_all(event.to_string().as_bytes());
            }
            child.wait_with_output()
        });
    let _ = state.remove("health", SESSION);
    output.unwrap_or_else(|_| Command::new("false").output().expect("false runs"))
}

fn sudo_ready() -> bool {
    println!("Some live tests need sudo for a moment. Enter your password if asked.");
    Command::new("sudo")
        .arg("-v")
        .status()
        .is_ok_and(|status| status.success())
}

pub fn run(output: &Path, layout: &Layout, base: &Path) -> BTreeMap<String, String> {
    let _ = fs::remove_dir_all(base);
    let _ = fs::create_dir_all(base);
    let tools = Tools { sudo: sudo_ready() };
    let mut results = BTreeMap::new();
    for (name, case) in live_cases::CASES {
        println!("{name} running");
        let found = case(layout, base, &tools);
        println!("{name} {found}");
        results.insert(name.to_string(), found);
    }
    let text = serde_json::to_string_pretty(&results).unwrap_or_default();
    let _ = cervello_core::files::atomic_write(output, &format!("{text}\n"));
    let _ = fs::remove_dir_all(base);
    results
}
