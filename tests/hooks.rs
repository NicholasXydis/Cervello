#![cfg(feature = "test-root")]

mod hooks_root;

use std::collections::BTreeMap;
use std::fs;
use std::time::{Duration, SystemTime};

use hooks_root::{Holds, Root, Written};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
struct Cases {
    case: Vec<Case>,
    status: Vec<Status>,
}

#[derive(Deserialize)]
struct Transcript {
    bytes: usize,
    days_old: u64,
    #[serde(default)]
    hours_old: u64,
}

#[derive(Deserialize)]
struct Case {
    name: String,
    #[serde(default)]
    event: Value,
    raw: Option<String>,
    #[serde(default)]
    env: BTreeMap<String, String>,
    #[serde(default)]
    before: Vec<Written>,
    #[serde(default)]
    remove: Vec<String>,
    transcript: Option<Transcript>,
    #[serde(default)]
    says: Vec<String>,
    #[serde(default)]
    hides: Vec<String>,
    #[serde(default)]
    silent: bool,
    #[serde(default)]
    after: Vec<Holds>,
    #[serde(default)]
    missing: Vec<String>,
    helpers: Option<usize>,
}

#[derive(Deserialize)]
struct Status {
    name: String,
    #[serde(default)]
    input: Value,
    raw: Option<String>,
    #[serde(default)]
    healthy: bool,
    #[serde(default)]
    before: Vec<Written>,
    line: String,
    #[serde(default)]
    after: Vec<Holds>,
    #[serde(default)]
    missing: Vec<String>,
}

fn cases() -> Cases {
    toml::from_str(&fs::read_to_string("tests/fixtures/hooks/cases.toml").unwrap()).unwrap()
}

fn event(root: &Root, case: &Case) -> String {
    if let Some(raw) = &case.raw {
        return raw.clone();
    }
    let mut event = json!({"session_id": "s1", "cwd": "{proj}"});
    if let (Value::Object(base), Value::Object(extra)) = (&mut event, &case.event) {
        base.extend(extra.clone());
    }
    root.fill(&event).to_string()
}

fn prepare(root: &Root, case: &Case) {
    for written in &case.before {
        root.write(&written.file, &written.text);
    }
    for file in &case.remove {
        fs::remove_file(root.path(file)).unwrap();
    }
    if let Some(transcript) = &case.transcript {
        let path = root.path("{home}/transcript.jsonl");
        fs::write(&path, vec![b'x'; transcript.bytes]).unwrap();
        let old = SystemTime::now()
            - Duration::from_secs(transcript.days_old * 86_400 + transcript.hours_old * 3_600);
        fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(old)
            .unwrap();
    }
}

#[test]
fn every_hook_case_holds() {
    hook_cases(|_| true);
}

#[test]
fn t1_7_a_new_session_is_shown_the_handoff() {
    hook_cases(|name| name.starts_with("T1.7 "));
}

#[test]
fn f23_one_session_never_reads_another_sessions_usage() {
    hook_cases(|name| name.starts_with("F23 "));
    status_cases(|name| name.starts_with("F23 "));
}

fn hook_cases(wanted: impl Fn(&str) -> bool) {
    let mut failures = Vec::new();
    let chosen: Vec<Case> = cases()
        .case
        .into_iter()
        .filter(|case| wanted(&case.name))
        .collect();
    assert!(!chosen.is_empty(), "no hook case was chosen");
    for case in chosen {
        let root = Root::new();
        prepare(&root, &case);
        let (code, output) = root.run("hook", &event(&root, &case), &case.env);
        let mut wrong = root.checks(&case.after, &case.missing);
        if code != 0 {
            wrong.push(format!("exit {code}"));
        }
        for text in &case.says {
            if !output.contains(text.as_str()) {
                wrong.push(format!("output lacks {text:?}"));
            }
        }
        for text in &case.hides {
            if output.contains(text.as_str()) {
                wrong.push(format!("output shows {text:?}"));
            }
        }
        if case.silent && !output.is_empty() {
            wrong.push("output should be empty".to_string());
        }
        if let Some(count) = case.helpers
            && root.helpers() != count
        {
            wrong.push(format!("{} helpers, wanted {count}", root.helpers()));
        }
        if !wrong.is_empty() {
            failures.push(format!(
                "{}: {} | output {output:?}",
                case.name,
                wrong.join("; ")
            ));
        }
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

#[test]
fn every_status_line_case_holds() {
    status_cases(|_| true);
}

fn status_cases(wanted: impl Fn(&str) -> bool) {
    let mut failures = Vec::new();
    let chosen: Vec<Status> = cases()
        .status
        .into_iter()
        .filter(|case| wanted(&case.name))
        .collect();
    assert!(!chosen.is_empty(), "no status line case was chosen");
    for case in chosen {
        let root = Root::new();
        for written in &case.before {
            root.write(&written.file, &written.text);
        }
        if case.healthy {
            root.write(
                "{state}/health/s1.json",
                "{\"kind\":\"health\",\"session\":\"s1\",\"at\":\"2026-12-01T10:00:00Z\",\"floor\":\"ok\",\"sandbox\":\"ok\",\"login\":\"subscription\",\"version\":\"x\"}",
            );
        }
        let input = match &case.raw {
            Some(raw) => raw.clone(),
            None => {
                let mut input = json!({"session_id": "s1"});
                if let (Value::Object(base), Value::Object(extra)) = (&mut input, &case.input) {
                    base.extend(extra.clone());
                }
                input.to_string()
            }
        };
        let (code, line) = root.run("status-line", &input, &BTreeMap::new());
        let mut wrong = root.checks(&case.after, &case.missing);
        if code != 0 {
            wrong.push(format!("exit {code}"));
        }
        if line != case.line {
            wrong.push(format!("line {line:?}, wanted {:?}", case.line));
        }
        if !wrong.is_empty() {
            failures.push(format!("{}: {}", case.name, wrong.join("; ")));
        }
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

fn hook_stderr(root: &std::path::Path, input: &str) -> String {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let mut child = Command::new(env!("CARGO_BIN_EXE_cervello"))
        .arg("hook")
        .env_clear()
        .env("CERVELLO_TEST_ROOT", root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    String::from_utf8_lossy(&output.stderr).to_string()
}

#[test]
fn a_hook_error_goes_to_the_log_and_to_the_screen_only_without_one() {
    let root = Root::new();
    assert_eq!(hook_stderr(root.base(), "not json"), "");
    let folder = tempfile::tempdir().unwrap();
    let blocked = folder.path().join("a file, not a folder");
    fs::write(&blocked, "x").unwrap();
    assert!(hook_stderr(&blocked, "not json").contains("cervello hook error"));
}
