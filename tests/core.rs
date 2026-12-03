use std::fs;
use std::path::{Path, PathBuf};

use cervello_core::models::{Layout, Problem, Record};
use cervello_core::platform::{self, System};
use cervello_core::{files, paths, policy, state};
use proptest::prelude::*;
use toml::{Table, Value};

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn cases(kind: &str) -> Vec<Table> {
    let text = fs::read_to_string(repo().join("tests/fixtures/core/cases.toml")).unwrap();
    let all: Table = toml::from_str(&text).unwrap();
    all[kind]
        .as_array()
        .unwrap()
        .iter()
        .map(|case| case.as_table().unwrap().clone())
        .collect()
}

fn text(case: &Table, key: &str) -> String {
    case[key].as_str().unwrap().to_string()
}

fn slash(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

fn write_entries(root: &Path, entries: &[Value]) -> Vec<PathBuf> {
    let mut made = Vec::new();
    for entry in entries {
        let pair = entry.as_array().unwrap();
        let path = root.join(pair[0].as_str().unwrap());
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, pair[1].as_str().unwrap()).unwrap();
        made.push(path);
    }
    made
}

fn layout_value(layout: &Layout, key: &str) -> PathBuf {
    match key {
        "home" => layout.home.clone(),
        "vault" => layout.vault.clone(),
        "base" => layout.base(),
        "state" => layout.state(),
        "releases" => layout.releases(),
        "current" => layout.current(),
        "config" => layout.config(),
        "preset" => layout.preset(),
        "private" => layout.private(),
        "secrets" => layout.secrets(),
        "tools" => layout.tools(),
        "agents" => layout.agents(),
        "cache" => layout.cache(),
        "cervello_root" => layout.cervello_root(),
        other => panic!("no layout key {other}"),
    }
}

#[test]
fn core_cases_render() {
    for case in cases("render") {
        let line = case["line"].as_integer().unwrap() as usize;
        let problem = Problem::new(text(&case, "path"), line, text(&case, "message"));
        assert_eq!(problem.to_string(), text(&case, "expect"));
    }
}

#[test]
fn core_cases_expand() {
    for case in cases("expand") {
        let values: Vec<(String, String)> = case["values"]
            .as_table()
            .unwrap()
            .iter()
            .map(|(key, value)| (key.clone(), value.as_str().unwrap().to_string()))
            .collect();
        assert_eq!(
            paths::expand(&text(&case, "value"), &values),
            text(&case, "expect")
        );
    }
}

#[test]
fn core_cases_managed_folder() {
    for case in cases("managed") {
        let system = System::parse(&text(&case, "system")).unwrap();
        assert_eq!(
            platform::managed_dir(system),
            PathBuf::from(text(&case, "expect"))
        );
    }
}

#[test]
fn core_cases_layout() {
    for case in cases("layout") {
        let layout = Layout::new(
            text(&case, "home"),
            text(&case, "vault"),
            text(&case, "managed"),
        );
        for (key, value) in case["expect"].as_table().unwrap() {
            assert_eq!(
                slash(&layout_value(&layout, key)),
                value.as_str().unwrap(),
                "{key}"
            );
        }
    }
}

#[test]
fn core_cases_installed() {
    for case in cases("installed") {
        let managed = tempfile::tempdir().unwrap();
        fs::create_dir_all(managed.path().join("cervello")).unwrap();
        fs::write(
            managed.path().join("cervello/install.toml"),
            text(&case, "record"),
        )
        .unwrap();
        let layout = paths::installed(managed.path()).unwrap();
        assert_eq!(layout.managed, managed.path());
        for (key, value) in case["expect"].as_table().unwrap() {
            assert_eq!(
                slash(&layout_value(&layout, key)),
                value.as_str().unwrap(),
                "{key}"
            );
        }
    }
}

#[test]
fn core_cases_tree_hash() {
    for case in cases("tree_hash") {
        let root = tempfile::tempdir().unwrap();
        let mut made = write_entries(root.path(), case["files"].as_array().unwrap());
        made.reverse();
        assert_eq!(
            files::tree_hash(&made, root.path()).unwrap(),
            text(&case, "expect")
        );
    }
}

#[test]
fn core_cases_policy() {
    for case in cases("policy") {
        let folder = tempfile::tempdir().unwrap();
        for name in policy::FILES {
            fs::copy(
                repo().join(format!("policy/{name}.toml")),
                folder.path().join(format!("{name}.toml")),
            )
            .unwrap();
        }
        let missing = text(&case, "missing");
        if missing.is_empty() {
            let loaded = policy::load(folder.path()).unwrap();
            for name in case["expect"].as_array().unwrap() {
                assert!(loaded.get(name.as_str().unwrap()).is_some());
            }
        } else {
            fs::remove_file(folder.path().join(format!("{missing}.toml"))).unwrap();
            let error = policy::load(folder.path()).unwrap_err().to_string();
            assert!(error.ends_with(&text(&case, "error")), "{error}");
        }
    }
}

#[test]
fn core_cases_atomic_write() {
    for case in cases("atomic") {
        let root = tempfile::tempdir().unwrap();
        files::atomic_write(&root.path().join(text(&case, "path")), &text(&case, "text")).unwrap();
        let found: Vec<String> = all_files(root.path())
            .iter()
            .map(|path| slash(path.strip_prefix(root.path()).unwrap()))
            .collect();
        let expect: Vec<String> = case["expect"]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| item.as_str().unwrap().to_string())
            .collect();
        assert_eq!(found, expect);
        assert_eq!(
            fs::read_to_string(root.path().join(text(&case, "path"))).unwrap(),
            text(&case, "text")
        );
    }
}

#[test]
fn core_cases_project_files() {
    for case in cases("project_files") {
        let root = tempfile::tempdir().unwrap();
        let entries: Vec<Value> = case["files"]
            .as_array()
            .unwrap()
            .iter()
            .map(|name| Value::Array(vec![name.clone(), Value::String("x".into())]))
            .collect();
        write_entries(root.path(), &entries);
        let mut found: Vec<String> = files::project_files(root.path())
            .unwrap()
            .iter()
            .map(|path| slash(path.strip_prefix(root.path()).unwrap()))
            .collect();
        found.sort();
        let expect: Vec<String> = case["expect"]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| item.as_str().unwrap().to_string())
            .collect();
        assert_eq!(found, expect);
    }
}

#[test]
fn core_cases_safe_session_names() {
    for case in cases("safe") {
        assert_eq!(state::safe(&text(&case, "session")), text(&case, "expect"));
    }
}

#[test]
fn core_records_match_the_catalog_examples() {
    let lines = fs::read_to_string(repo().join("tests/fixtures/core/records.jsonl")).unwrap();
    for line in lines.lines() {
        let original: serde_json::Value = serde_json::from_str(line).unwrap();
        let record: Record = serde_json::from_str(line).unwrap();
        assert_eq!(record.kind(), original["kind"].as_str().unwrap());
        assert_eq!(serde_json::to_value(&record).unwrap(), original);
    }
}

fn all_files(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in fs::read_dir(root).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.extend(all_files(&path));
        } else {
            found.push(path);
        }
    }
    found.sort();
    found
}

proptest! {
    #[test]
    fn core_safe_names_never_leave_their_folder(session in ".{0,40}") {
        let name = state::safe(&session);
        prop_assert!(!name.is_empty());
        prop_assert!(name.chars().all(|char| char.is_alphanumeric() || char == '-'));
        prop_assert!(!name.contains(".."));
    }
}
