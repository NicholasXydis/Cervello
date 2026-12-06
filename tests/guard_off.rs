#![cfg(unix)]

use std::fs;
use std::path::Path;

use cervello_guard::off::{owned_by_root, root_owned_text};

#[test]
fn a_system_file_owned_by_root_is_read() {
    let hosts = Path::new("/etc/hosts");
    assert!(owned_by_root(hosts));
    let text = fs::read_to_string(hosts).unwrap();
    assert!(!text.is_empty());
    assert_eq!(root_owned_text(hosts), Some(text));
}

#[test]
fn a_folder_or_a_file_of_the_user_is_not_trusted() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("guard-off.json");
    fs::write(&file, "{}").unwrap();
    assert!(!owned_by_root(&file));
    assert!(!owned_by_root(Path::new("/etc")));
    assert!(!owned_by_root(Path::new("/")));
    assert_eq!(root_owned_text(&file), None);
    assert_eq!(root_owned_text(Path::new("/")), None);
}
