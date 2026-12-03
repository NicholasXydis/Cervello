use std::fs;
use std::time::{Duration, Instant};

use cervello::worker::server;
use cervello_core::models::Layout;

fn layout(registry: &str) -> (tempfile::TempDir, Layout) {
    let folder = tempfile::tempdir().unwrap();
    let base = folder.path().to_path_buf();
    let layout = Layout::new(base.join("home"), base.join("vault"), base.join("managed"));
    fs::create_dir_all(layout.private()).unwrap();
    fs::write(layout.private().join("registry.toml"), registry).unwrap();
    (folder, layout)
}

fn checks() -> Vec<String> {
    let guard: toml::Table =
        toml::from_str(&fs::read_to_string("policy/guard.toml").unwrap()).unwrap();
    guard["server"]["checks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item.as_str().unwrap().to_string())
        .collect()
}

#[test]
fn t1_6_the_server_check_runs_only_a_listed_check_with_the_read_only_key() {
    let (_folder, layout) = layout("[server]\nhost = \"box.example\"\n");
    let argv = server::command(&layout, &checks(), "uptime").unwrap();
    assert_eq!(argv[0], "ssh");
    assert!(
        argv.contains(
            &layout
                .secrets()
                .join("server_ro")
                .to_string_lossy()
                .to_string()
        )
    );
    assert!(argv.iter().any(|item| item.starts_with("ConnectTimeout=")));
    assert_eq!(
        argv[argv.len() - 2..],
        ["box.example".to_string(), "uptime".to_string()]
    );
    assert!(server::command(&layout, &checks(), "rm -rf /").is_err());
}

#[test]
fn t1_6_the_server_check_needs_a_host() {
    let (_folder, layout) = layout("[repos]\n");
    let error = server::command(&layout, &checks(), "disk").unwrap_err();
    assert!(error.contains("has no server host"), "{error}");
}

#[cfg(unix)]
#[test]
fn f20_a_server_that_never_answers_is_stopped_with_a_plain_message() {
    let started = Instant::now();
    let error = server::run(
        &["sleep".to_string(), "30".to_string()],
        Duration::from_secs(1),
    )
    .unwrap_err();
    assert!(started.elapsed() < Duration::from_secs(10));
    assert!(error.contains("did not answer within 1 seconds"), "{error}");
}

#[cfg(unix)]
#[test]
fn the_server_check_passes_on_the_exit_code() {
    assert_eq!(
        server::run(
            &["sh".to_string(), "-c".to_string(), "exit 3".to_string()],
            server::LIMIT
        )
        .unwrap(),
        3
    );
}
