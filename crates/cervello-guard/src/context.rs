use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::Value;

use crate::paths;
use crate::policy::GuardPolicy;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    Own,
    Shared,
    Unknown,
    Hackathon,
    Scratch,
}

impl Class {
    pub fn parse(name: &str) -> Class {
        match name {
            "own" => Class::Own,
            "shared" => Class::Shared,
            "hackathon" => Class::Hackathon,
            "scratch" => Class::Scratch,
            _ => Class::Unknown,
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Event {
    #[serde(default)]
    pub tool_name: String,
    #[serde(default)]
    pub tool_input: Value,
    #[serde(default)]
    pub cwd: String,
    #[serde(default)]
    pub session_id: String,
    #[serde(default)]
    pub tool_use_id: String,
}

impl Event {
    pub fn text(&self, key: &str) -> Option<&str> {
        self.tool_input.get(key).and_then(Value::as_str)
    }

    pub fn flag(&self, key: &str) -> bool {
        match self.tool_input.get(key) {
            Some(Value::Bool(value)) => *value,
            Some(Value::String(text)) => {
                matches!(text.trim().to_lowercase().as_str(), "true" | "1" | "yes")
            }
            Some(Value::Number(number)) => number.as_i64().is_some_and(|value| value != 0),
            _ => false,
        }
    }
}

pub type Scanner = Box<dyn Fn(&str) -> Result<bool, String>>;

pub struct Context {
    pub policy: GuardPolicy,
    pub protected: Vec<String>,
    pub sites: HashSet<String>,
    pub home: PathBuf,
    pub vault: PathBuf,
    pub program: String,
    pub healthy: bool,
    pub folders: Vec<(PathBuf, Class)>,
    pub job: bool,
    pub job_dir: Option<PathBuf>,
    pub helpers: usize,
    pub tiers: BTreeMap<String, String>,
    pub scanner: Option<Scanner>,
}

impl Context {
    pub fn class_of(&self, dir: &Path) -> Class {
        self.folders
            .iter()
            .filter(|(path, _)| paths::under(dir, path))
            .max_by_key(|(path, _)| paths::text(path).len())
            .map_or(Class::Unknown, |(_, class)| *class)
    }

    pub fn listed(&self, dir: &Path) -> bool {
        self.folders.iter().any(|(path, _)| paths::under(dir, path))
    }

    pub fn resolve(&self, raw: &str, cwd: &Path) -> PathBuf {
        paths::resolve(raw, cwd, &self.home)
    }

    pub fn scan(&self, text: &str) -> Result<bool, String> {
        match &self.scanner {
            Some(scanner) => scanner(text),
            None => Ok(false),
        }
    }
}
