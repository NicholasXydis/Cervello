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
fn shell_and_site_decisions_stay_inside_the_time_limit_on_this_machine() {
    if std::env::var_os("GITHUB_ACTIONS").is_some() {
        return;
    }
    let root = tempfile::tempdir().unwrap();
    install(root.path());
    let inputs = [
        json!({"command": "git log --oneline -5 && cargo test 2>&1 | tail -20"}),
        json!({"url": "https://docs.python.org/3/", "prompt": "x"}),
    ];
    for (tool, input) in ["Bash", "WebFetch"].into_iter().zip(inputs) {
        let call = event(root.path(), tool, input, "s");
        let time = slowest(root.path(), &call);
        assert!(
            time < limit(),
            "{tool}: the 99th of 100 calls took {time} ms"
        );
    }
}
