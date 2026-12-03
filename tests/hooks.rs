#![cfg(feature = "test-root")]

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime};

use cervello_core::files::file_hash;
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
struct Cases {
    case: Vec<Case>,
    status: Vec<Status>,
}

#[derive(Deserialize)]
struct Written {
    file: String,
    text: String,
}

#[derive(Deserialize)]
struct Holds {
    file: String,
    has: String,
}

#[derive(Deserialize)]
struct Transcript {
    bytes: usize,
    days_old: u64,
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

struct Root {
    dir: tempfile::TempDir,
}

impl Root {
    fn new() -> Root {
        let root = Root {
            dir: tempfile::tempdir().unwrap(),
        };
        root.install();
        root
    }

    fn path(&self, text: &str) -> String {
        let base = self.dir.path().to_string_lossy().replace('\\', "/");
        let home = format!("{base}/home");
        text.replace("{state}", &format!("{home}/.cervello/state"))
            .replace("{proj}", &format!("{home}/proj"))
            .replace("{home}", &home)
            .replace("{vault}", &format!("{base}/vault"))
            .replace("{root}", &format!("{base}/managed/cervello"))
            .replace("{managed}", &format!("{base}/managed"))
    }

    fn write(&self, file: &str, text: &str) {
        let path = self.path(file);
        fs::create_dir_all(Path::new(&path).parent().unwrap()).unwrap();
        fs::write(&path, self.path(text)).unwrap();
    }

    fn install(&self) {
        for name in ["settings.toml", "sites.toml", "guard.toml"] {
            let text = fs::read_to_string(Path::new("policy").join(name)).unwrap();
            self.write(&format!("{{root}}/policy/{name}"), &text);
        }
        self.write(
            "{root}/install.toml",
            "home = \"{home}\"\nvault = \"{vault}\"\n",
        );
        self.write(
            "{managed}/managed-settings.json",
            "{\"sandbox\": {\"enabled\": true, \"failIfUnavailable\": true}}",
        );
        let root = self.path("{root}");
        let mut hashes = serde_json::Map::new();
        for name in [
            "policy/settings.toml",
            "policy/sites.toml",
            "policy/guard.toml",
            "install.toml",
        ] {
            let digest = file_hash(&Path::new(&root).join(name)).unwrap();
            hashes.insert(name.to_string(), json!(digest));
        }
        self.write("{root}/hashes.json", &Value::Object(hashes).to_string());
        self.write(
            "{home}/.cervello/private/registry.toml",
            "[repos.proj]\npath = \"{proj}\"\nclass = \"own\"\n",
        );
        self.write(
            "{vault}/Projects/proj/handoff.md",
            "Goal ship the parser\nNext write the tests\n",
        );
        fs::create_dir_all(self.path("{proj}")).unwrap();
        fs::create_dir_all(self.path("{home}/other")).unwrap();
    }

    fn fill(&self, value: &Value) -> Value {
        match value {
            Value::String(text) => Value::String(self.path(text)),
            Value::Array(items) => Value::Array(items.iter().map(|item| self.fill(item)).collect()),
            Value::Object(map) => Value::Object(
                map.iter()
                    .map(|(key, inner)| (key.clone(), self.fill(inner)))
                    .collect(),
            ),
            other => other.clone(),
        }
    }

    fn run(&self, verb: &str, input: &str, env: &BTreeMap<String, String>) -> (i32, String) {
        let mut child = Command::new(env!("CARGO_BIN_EXE_cervello"))
            .arg(verb)
            .env_clear()
            .env("CERVELLO_TEST_ROOT", self.dir.path())
            .envs(env)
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
        (
            output.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&output.stdout).trim().to_string(),
        )
    }

    fn helpers(&self) -> usize {
        let Ok(text) = fs::read_to_string(self.path("{state}/helpers/s1.json")) else {
            return 0;
        };
        let record: Value = serde_json::from_str(&text).unwrap();
        ["pending", "running"]
            .iter()
            .map(|key| record[key].as_array().map_or(0, Vec::len))
            .sum()
    }

    fn checks(&self, after: &[Holds], missing: &[String]) -> Vec<String> {
        let mut wrong = Vec::new();
        for holds in after {
            let text = fs::read_to_string(self.path(&holds.file)).unwrap_or_default();
            if !text.contains(&holds.has) {
                wrong.push(format!(
                    "{} lacks {:?}, it holds {text:?}",
                    holds.file, holds.has
                ));
            }
        }
        for file in missing {
            if Path::new(&self.path(file)).exists() {
                wrong.push(format!("{file} should not exist"));
            }
        }
        wrong
    }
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
        let old = SystemTime::now() - Duration::from_secs(transcript.days_old * 86_400);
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
    let mut failures = Vec::new();
    for case in cases().case {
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
    let mut failures = Vec::new();
    for case in cases().status {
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
