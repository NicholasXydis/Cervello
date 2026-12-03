#![cfg(all(unix, feature = "test-root"))]

mod broken_support;
mod hooks_root;

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use broken_support::broken;
use hooks_root::Root;
use serde_json::json;

fn start(root: &Root) -> (i32, String) {
    let event = json!({
        "hook_event_name": "SessionStart",
        "source": "startup",
        "session_id": "s1",
        "cwd": root.path("{proj}"),
    });
    root.run("hook", &event.to_string(), &BTreeMap::new())
}

fn damaged(file: &str, toml: bool, check: impl Fn(&str, &Root, i32, String)) {
    let first = Root::new();
    let valid = fs::read(first.path(file)).unwrap_or_else(|_| b"{\"kind\":\"health\"}".to_vec());
    for (how, bytes) in broken(&valid, toml) {
        let root = Root::new();
        let path = root.path(file);
        fs::create_dir_all(Path::new(&path).parent().unwrap()).unwrap();
        fs::write(&path, &bytes).unwrap();
        let (code, said) = start(&root);
        check(how, &root, code, said);
    }
}

#[test]
fn a_damaged_floor_file_fails_the_start_check_and_records_no_health() {
    for (file, toml) in [
        ("{root}/hashes.json", false),
        ("{managed}/managed-settings.json", false),
        ("{root}/policy/guard.toml", true),
        ("{root}/policy/settings.toml", true),
        ("{root}/install.toml", true),
    ] {
        damaged(file, toml, |how, root, code, said| {
            assert_eq!(code, 0, "{file} {how}");
            assert!(said.contains("start check failed"), "{file} {how} {said}");
            assert!(
                !Path::new(&root.path("{state}/health/s1.json")).exists(),
                "{file} {how}"
            );
        });
    }
}

#[test]
fn a_damaged_project_list_never_stops_the_session_start() {
    damaged(
        "{home}/.cervello/private/registry.toml",
        true,
        |how, _root, code, said| {
            assert_eq!(code, 0, "{how}");
            assert!(said.contains("Cervello"), "{how} {said}");
            assert!(said.contains("class unknown"), "{how} {said}");
        },
    );
}

#[test]
fn a_damaged_health_record_never_shows_guard_on() {
    for file in ["{state}/health/s1.json"] {
        for (how, bytes) in broken(
            b"{\"kind\":\"health\",\"session\":\"s1\",\"floor\":\"ok\",\"sandbox\":\"ok\"}",
            false,
        ) {
            let root = Root::new();
            let path = root.path(file);
            fs::create_dir_all(Path::new(&path).parent().unwrap()).unwrap();
            fs::write(&path, &bytes).unwrap();
            let input = json!({"session_id": "s1"}).to_string();
            let (code, line) = root.run("status-line", &input, &BTreeMap::new());
            assert_eq!(code, 0, "{file} {how}");
            assert!(line.ends_with("start check failed"), "{file} {how} {line}");
        }
    }
}
