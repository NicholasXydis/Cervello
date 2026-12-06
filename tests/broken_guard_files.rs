#![cfg(all(unix, feature = "test-root"))]

mod broken_support;
mod hook_support;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use broken_support::{broken, huge};
use hook_support::{call, event, install};
use serde_json::json;

fn refused(root: &Path, tool: &str, input: serde_json::Value) -> bool {
    let output = call(Some(root), &event(root, tool, input, "s"));
    let text = String::from_utf8_lossy(&output.stdout);
    output.status.code() == Some(2) || text.contains("\"deny\"")
}

fn files(root: &Path) -> Vec<(PathBuf, bool)> {
    let policy = root.join("managed/cervello/policy");
    vec![
        (policy.join("guard.toml"), true),
        (policy.join("settings.toml"), true),
        (root.join("home/.cervello/private/registry.toml"), true),
        (root.join("home/.cervello/state/health/s.json"), false),
    ]
}

#[test]
fn every_damaged_file_the_guard_reads_makes_it_refuse() {
    let names: Vec<usize> = (0..files(Path::new("/")).len()).collect();
    for index in names {
        let first = tempfile::tempdir().unwrap();
        install(first.path());
        let (path, toml) = files(first.path())[index].clone();
        let valid = fs::read(&path).unwrap();
        for (how, bytes) in broken(&valid, toml) {
            let root = tempfile::tempdir().unwrap();
            install(root.path());
            let (target, _) = files(root.path())[index].clone();
            assert!(!refused(root.path(), "Bash", json!({"command": "ls -la"})));
            fs::write(&target, &bytes).unwrap();
            assert!(
                refused(root.path(), "Bash", json!({"command": "ls -la"})),
                "{} {how} let a call through",
                path.display()
            );
        }
    }
}

#[test]
fn a_damaged_site_list_blocks_web_reads() {
    let lists = [
        ("sites.toml", "https://pypi.org/project/serde"),
        ("sites-stacks.toml", "https://pytorch.org/docs"),
        ("sites-languages.toml", "https://docs.rs/serde"),
    ];
    for (name, url) in lists {
        let first = tempfile::tempdir().unwrap();
        install(first.path());
        let sites = |root: &Path| root.join("managed/cervello/policy").join(name);
        let valid = fs::read(sites(first.path())).unwrap();
        for (how, bytes) in broken(&valid, true) {
            let root = tempfile::tempdir().unwrap();
            install(root.path());
            fs::write(sites(root.path()), &bytes).unwrap();
            let fetch = json!({"url": url, "prompt": "read"});
            let output = call(
                Some(root.path()),
                &event(root.path(), "WebFetch", fetch, "s"),
            );
            let text = String::from_utf8_lossy(&output.stdout);
            assert!(
                output.status.code() == Some(2) || !text.contains("\"allow\""),
                "{name} {how} allowed a web read"
            );
        }
    }
}

#[test]
fn huge_but_whole_files_still_let_a_plain_call_through_quickly() {
    for index in 0..files(Path::new("/")).len() {
        let root = tempfile::tempdir().unwrap();
        install(root.path());
        let (path, toml) = files(root.path())[index].clone();
        fs::write(&path, huge(&fs::read(&path).unwrap(), toml)).unwrap();
        let started = Instant::now();
        assert!(
            !refused(root.path(), "Bash", json!({"command": "ls -la"})),
            "{}",
            path.display()
        );
        assert!(started.elapsed().as_secs() < 5, "{}", path.display());
    }
}

#[test]
fn a_damaged_install_record_is_an_error_that_names_the_file() {
    let first = tempfile::tempdir().unwrap();
    install(first.path());
    let record = |root: &Path| root.join("managed/cervello/install.toml");
    let valid = fs::read(record(first.path())).unwrap();
    for (how, bytes) in broken(&valid, true) {
        let root = tempfile::tempdir().unwrap();
        install(root.path());
        fs::write(record(root.path()), &bytes).unwrap();
        let error = cervello_core::paths::installed(&root.path().join("managed"))
            .map(|_| ())
            .unwrap_err()
            .to_string();
        assert!(error.contains("install.toml"), "{how} {error}");
    }
}
