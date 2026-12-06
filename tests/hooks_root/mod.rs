#![allow(dead_code)]

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use cervello_core::files::file_hash;
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
pub struct Written {
    pub file: String,
    pub text: String,
}

#[derive(Deserialize)]
pub struct Holds {
    pub file: String,
    pub has: String,
}

pub struct Root {
    dir: tempfile::TempDir,
}

impl Root {
    pub fn new() -> Root {
        let root = Root {
            dir: tempfile::tempdir().unwrap(),
        };
        root.install();
        root
    }

    pub fn base(&self) -> &Path {
        self.dir.path()
    }

    pub fn path(&self, text: &str) -> String {
        let base = self.dir.path().to_string_lossy().replace('\\', "/");
        let home = format!("{base}/home");
        text.replace("{state}", &format!("{home}/.cervello/state"))
            .replace("{proj}", &format!("{home}/proj"))
            .replace("{home}", &home)
            .replace("{vault}", &format!("{base}/vault"))
            .replace("{root}", &format!("{base}/managed/cervello"))
            .replace("{managed}", &format!("{base}/managed"))
            .replace(
                "{today}",
                &cervello_core::clock::day(cervello_core::clock::now()),
            )
    }

    pub fn write(&self, file: &str, text: &str) {
        let path = self.path(file);
        fs::create_dir_all(Path::new(&path).parent().unwrap()).unwrap();
        fs::write(&path, self.path(text)).unwrap();
    }

    pub fn install(&self) {
        for name in [
            "settings.toml",
            "sites.toml",
            "sites-stacks.toml",
            "sites-languages.toml",
            "guard.toml",
        ] {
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
            "policy/sites-stacks.toml",
            "policy/sites-languages.toml",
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

    pub fn fill(&self, value: &Value) -> Value {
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

    pub fn run(&self, verb: &str, input: &str, env: &BTreeMap<String, String>) -> (i32, String) {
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

    pub fn helpers(&self) -> usize {
        let Ok(text) = fs::read_to_string(self.path("{state}/helpers/s1.json")) else {
            return 0;
        };
        let record: Value = serde_json::from_str(&text).unwrap();
        ["pending", "running"]
            .iter()
            .map(|key| record[key].as_array().map_or(0, Vec::len))
            .sum()
    }

    pub fn checks(&self, after: &[Holds], missing: &[String]) -> Vec<String> {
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
