#![cfg(all(unix, feature = "test-root"))]

mod hook_support;

use std::fs;

use hook_support::{answer, call, decisions, event, install, limit, slowest};
use serde_json::json;

#[test]
fn a_missing_site_list_blocks_web_reads_and_nothing_else() {
    let root = tempfile::tempdir().unwrap();
    install(root.path());
    fs::remove_file(root.path().join("managed/cervello/policy/sites.toml")).unwrap();
    let web = call(
        Some(root.path()),
        &event(
            root.path(),
            "WebFetch",
            json!({"url": "https://docs.python.org/3/", "prompt": "x"}),
            "s",
        ),
    );
    assert_eq!(web.status.code(), Some(2));
    let shell = call(
        Some(root.path()),
        &event(root.path(), "Bash", json!({"command": "ls"}), "s"),
    );
    assert_eq!(shell.status.code(), Some(0));
}

#[test]
fn a_listed_site_is_allowed_and_not_logged() {
    let root = tempfile::tempdir().unwrap();
    install(root.path());
    let found = answer(&call(
        Some(root.path()),
        &event(
            root.path(),
            "WebFetch",
            json!({"url": "https://docs.python.org/3/", "prompt": "x"}),
            "s",
        ),
    ));
    assert_eq!(found["hookSpecificOutput"]["permissionDecision"], "allow");
    assert!(decisions(root.path()).is_empty());
}

#[test]
fn a_site_off_the_list_asks_and_is_logged() {
    let root = tempfile::tempdir().unwrap();
    install(root.path());
    let found = answer(&call(
        Some(root.path()),
        &event(
            root.path(),
            "WebFetch",
            json!({"url": "https://example.com/", "prompt": "x"}),
            "s",
        ),
    ));
    assert_eq!(found["hookSpecificOutput"]["permissionDecision"], "ask");
    assert!(decisions(root.path()).contains("\"step\":\"G16\""));
}

#[test]
fn a_site_decision_stays_inside_the_time_limit() {
    let root = tempfile::tempdir().unwrap();
    install(root.path());
    let input = event(
        root.path(),
        "WebFetch",
        json!({"url": "https://docs.python.org/3/", "prompt": "x"}),
        "s",
    );
    let time = slowest(root.path(), &input);
    assert!(time < limit(), "the 99th of 100 calls took {time} ms");
}

#[test]
fn a_shell_decision_stays_inside_the_time_limit() {
    let root = tempfile::tempdir().unwrap();
    install(root.path());
    let input = event(
        root.path(),
        "Bash",
        json!({"command": "git log --oneline -5 && cargo test 2>&1 | tail -20"}),
        "s",
    );
    let time = slowest(root.path(), &input);
    assert!(time < limit(), "the 99th of 100 calls took {time} ms");
}
