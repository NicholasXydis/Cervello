use std::ffi::OsString;
use std::fs;
#[cfg(feature = "test-root")]
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
#[cfg(feature = "test-root")]
use std::process::Stdio;

use cervello_core::paths;
#[cfg(not(feature = "test-root"))]
use cervello_core::platform;

fn copied(program: &str, into: &Path) -> PathBuf {
    let source = PathBuf::from(program);
    let target = into.join(source.file_name().unwrap());
    fs::copy(&source, &target).unwrap();
    target
}

fn rust_sources(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.extend(rust_sources(&path));
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(path);
        }
    }
    found
}

#[test]
fn f07_layout_paths_come_only_from_the_install_record() {
    let managed = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let record = format!(
        "home = {:?}\nvault = {:?}\n",
        home.path(),
        home.path().join("vault")
    );
    fs::create_dir_all(managed.path().join("cervello")).unwrap();
    fs::write(managed.path().join("cervello/install.toml"), record).unwrap();
    let layout = paths::installed(managed.path()).unwrap();
    for path in layout.all() {
        assert!(
            path.starts_with(home.path()) || path.starts_with(managed.path()),
            "{}",
            path.display()
        );
    }
}

#[test]
fn f07_a_missing_install_record_is_an_error_and_not_a_guess() {
    let managed = tempfile::tempdir().unwrap();
    let error = paths::installed(managed.path()).unwrap_err().to_string();
    assert!(error.contains("install.toml"), "{error}");
}

#[test]
fn f07_programs_run_from_a_copy_outside_the_repository() {
    let outside = tempfile::tempdir().unwrap();
    for program in [
        env!("CARGO_BIN_EXE_cervello"),
        env!("CARGO_BIN_EXE_cervello-guard"),
    ] {
        let copy = copied(program, outside.path());
        let output = Command::new(&copy)
            .arg("--version")
            .current_dir(outside.path())
            .env_clear()
            .output()
            .unwrap();
        assert!(output.status.success(), "{}", copy.display());
        assert!(String::from_utf8_lossy(&output.stdout).contains(env!("CARGO_PKG_VERSION")));
    }
}

#[cfg(feature = "test-root")]
#[test]
fn f07_a_guard_with_no_install_blocks_every_hook_call() {
    let empty = tempfile::tempdir().unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_cervello-guard"))
        .env_clear()
        .env("CERVELLO_TEST_ROOT", empty.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(br#"{"tool_name": "Bash", "tool_input": {"command": "ls"}}"#)
        .unwrap();
    assert_eq!(child.wait().unwrap().code(), Some(2));
}

#[test]
fn f07_no_runtime_path_comes_from_the_source_folder_or_the_program() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let sources = [
        rust_sources(&root.join("src")),
        rust_sources(&root.join("crates")),
    ]
    .concat();
    assert!(sources.len() > 10);
    for path in sources {
        let text = fs::read_to_string(&path).unwrap();
        let installer = path.ends_with("src/install/release.rs");
        for banned in ["CARGO_MANIFEST_DIR", "current_exe", "file!("] {
            let allowed = usize::from(installer && banned == "current_exe");
            assert_eq!(
                text.matches(banned).count(),
                allowed,
                "{} uses {banned}",
                path.display()
            );
        }
    }
}

#[cfg(not(feature = "test-root"))]
#[test]
fn t1_26_a_release_build_ignores_cervello_test_root() {
    let root = tempfile::tempdir().unwrap();
    let lookup = |name: &str| (name == "CERVELLO_TEST_ROOT").then(|| OsString::from(root.path()));
    match paths::resolve_with(lookup) {
        Ok(layout) => assert!(!layout.home.starts_with(root.path())),
        Err(error) => {
            let text = error.to_string();
            let managed = platform::managed_dir(platform::System::current());
            assert!(!text.contains(&*root.path().to_string_lossy()), "{text}");
            assert!(text.contains(&*managed.to_string_lossy()), "{text}");
        }
    }
}

#[cfg(feature = "test-root")]
#[test]
fn t1_26_a_test_build_reads_cervello_test_root() {
    let root = tempfile::tempdir().unwrap();
    let lookup = |name: &str| (name == "CERVELLO_TEST_ROOT").then(|| OsString::from(root.path()));
    let layout = paths::resolve_with(lookup).unwrap();
    assert_eq!(layout.home, root.path().join("home"));
    assert_eq!(layout.managed, root.path().join("managed"));
    assert_eq!(layout.vault, root.path().join("vault"));
}
