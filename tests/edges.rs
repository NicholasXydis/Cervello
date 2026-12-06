use std::path::Path;

use cervello::install::diff;
use cervello::install::probe::{Probe, free_bytes};
use cervello_core::paths::expand;

struct Disk(&'static str);

impl Probe for Disk {
    fn run(&self, _program: &str, _args: &[&str]) -> Option<(i32, String)> {
        Some((0, self.0.to_string()))
    }
    fn read(&self, _path: &Path) -> Option<String> {
        None
    }
    fn exists(&self, _path: &Path) -> bool {
        false
    }
    fn found(&self, _program: &str) -> bool {
        false
    }
}

#[test]
fn r18_free_space_is_read_even_when_the_disk_name_has_spaces() {
    let plain = Disk(
        "Filesystem 1024-blocks Used Available Capacity Mounted on\n/dev/disk3s5 100 1 2048 1% /System/Volumes/Data\n",
    );
    assert_eq!(free_bytes(&plain, Path::new("/")), Some(2048 * 1024));
    let spaced = Disk(
        "Filesystem 1024-blocks Used Available Capacity Mounted on\nmap auto_home 100 1 4096 1% /System/Volumes/Data/home\n",
    );
    assert_eq!(free_bytes(&spaced, Path::new("/")), Some(4096 * 1024));
    assert_eq!(free_bytes(&Disk("nonsense"), Path::new("/")), None);
}

#[test]
fn r19_a_change_in_the_last_line_break_is_still_shown() {
    let found = diff::lines("a\nb", "a\nb\n", "CLAUDE.md");
    assert_eq!(found.len(), 3);
    assert!(found[2].contains("line endings"));
    assert!(diff::lines("same\n", "same\n", "x").is_empty());
}

#[test]
fn r22_a_value_is_expanded_once_and_never_again() {
    let values = vec![
        ("home".to_string(), "/Users/example".to_string()),
        ("vault".to_string(), "/Users/example/{release}".to_string()),
        ("release".to_string(), "/wrong".to_string()),
    ];
    assert_eq!(
        expand("{vault}/Archive", &values),
        "/Users/example/{release}/Archive"
    );
    assert_eq!(expand("~/.ssh", &values), "/Users/example/.ssh");
    assert_eq!(expand("{other}/x", &values), "{other}/x");
    assert_eq!(expand("plain é {", &values), "plain é {");
}

#[cfg(unix)]
#[test]
fn r4_init_takes_the_guard_from_beside_the_running_program() {
    use std::os::unix::fs::PermissionsExt;
    let folder = tempfile::tempdir().unwrap();
    let program = folder.path().join("cervello");
    let guard = folder.path().join("cervello-guard");
    for file in [&program, &guard] {
        std::fs::write(file, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let (found, beside) = cervello::install::init::pieces(Some(&program), None).unwrap();
    assert_eq!((found, beside), (program.clone(), guard.clone()));
    std::fs::set_permissions(&guard, std::fs::Permissions::from_mode(0o644)).unwrap();
    let error = cervello::install::init::pieces(Some(&program), None).unwrap_err();
    assert!(error.contains("Reinstall"), "{error}");
    std::fs::remove_file(&guard).unwrap();
    assert!(cervello::install::init::pieces(Some(&program), None).is_err());
    let running = cervello::install::release::running().unwrap();
    assert_eq!(
        running,
        std::env::current_exe().unwrap().canonicalize().unwrap()
    );
}

#[test]
fn a_change_shows_only_the_lines_added_and_removed() {
    let cases: [(&str, &str, &[&str]); 11] = [
        (
            "c\nc\nb\nc\nc",
            "b\na\nb",
            &["+b", "+a", "-c", "-c", "-c", "-c"],
        ),
        ("a\nb\na", "b\na\nc", &["-a", "+c"]),
        ("a\nb\nc", "a\nx\nc", &["+x", "-b"]),
        ("a\nb\nc", "x\na\nb\nc", &["+x"]),
        ("a\nb\nc", "a\nb", &["-c"]),
        ("a\nb", "c\nd", &["+c", "+d", "-a", "-b"]),
        ("a\nb\na\nb", "b\na\nb\na", &["+b", "-b"]),
        ("x\ny\nz\nw", "y\nz", &["-x", "-w"]),
        ("", "a\nb", &["+a", "+b"]),
        ("a\nb", "", &["-a", "-b"]),
        (
            "one\ntwo\nthree\nfour",
            "one\n2\nthree\n4\nfive",
            &["+2", "-two", "+4", "+five", "-four"],
        ),
    ];
    for (before, after, wanted) in cases {
        let found = diff::lines(before, after, "f");
        assert_eq!(found[..2], ["--- installed f", "+++ new f"]);
        assert_eq!(found[2..], *wanted, "{before:?} to {after:?}");
    }
}
