#![cfg(unix)]

mod install_support;

use std::cell::RefCell;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::time::{Duration, SystemTime};

use cervello::install::repair::{self, Asked};
use install_support::Setup;

fn installed() -> Setup {
    let setup = Setup::new();
    let memory = setup.home.join(".claude/CLAUDE.md");
    fs::create_dir_all(memory.parent().unwrap()).unwrap();
    fs::write(&memory, "my own rules\n").unwrap();
    assert_eq!(setup.install(), 0);
    setup
}

fn mode(path: &std::path::Path) -> u32 {
    fs::metadata(path).unwrap().permissions().mode() & 0o777
}

fn snapshot(root: &std::path::Path, found: &mut Vec<(String, Vec<u8>)>) {
    for entry in fs::read_dir(root).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            snapshot(&path, found);
        } else {
            found.push((
                path.display().to_string(),
                fs::read(&path).unwrap_or_default(),
            ));
        }
    }
}

fn broken(setup: &Setup) -> std::path::PathBuf {
    let layout = setup.layout();
    let _ = fs::remove_dir_all(layout.cache());
    fs::set_permissions(layout.secrets(), fs::Permissions::from_mode(0o755)).unwrap();
    fs::write(setup.home.join(".claude/CLAUDE.md"), "my own rules\n").unwrap();
    let stale = layout.state().join(".owned.json.1.0.tmp");
    fs::write(&stale, "half").unwrap();
    let old = SystemTime::now() - Duration::from_secs(7200);
    fs::File::options()
        .write(true)
        .open(&stale)
        .unwrap()
        .set_modified(old)
        .unwrap();
    fs::write(layout.state().join(".fresh.json.1.0.tmp"), "in use").unwrap();
    stale
}

fn run(setup: &Setup, answer: &str) -> (u8, String) {
    let said = RefCell::new(Vec::new());
    let say = |text: &str| said.borrow_mut().push(text.to_string());
    let ask = |_: &str, _: &str| answer.to_string();
    let code = repair::run(
        &setup.layout(),
        &Asked {
            say: &say,
            ask: &ask,
        },
    )
    .unwrap();
    (code, said.borrow().join("\n"))
}

#[test]
fn t1_30_doctor_fix_applies_only_after_a_yes() {
    let setup = installed();
    let stale = broken(&setup);
    let layout = setup.layout();
    let mut floor = Vec::new();
    snapshot(&setup.managed, &mut floor);
    assert_eq!(repair::fixes(&layout).len(), 4);
    let (code, said) = run(&setup, "no");
    assert_eq!(code, 1);
    assert!(
        said.contains("Nothing changed") && said.contains("never changes the safety floor"),
        "{said}"
    );
    assert!(!layout.cache().exists());
    assert_eq!(mode(&layout.secrets()), 0o755);
    assert!(stale.exists());
    assert_eq!(repair::fixes(&layout).len(), 4);
    let (code, said) = run(&setup, "yes");
    assert_eq!(code, 0, "{said}");
    assert!(layout.cache().is_dir());
    assert_eq!(mode(&layout.secrets()), 0o700);
    assert!(!stale.exists());
    assert!(layout.state().join(".fresh.json.1.0.tmp").exists());
    let memory = fs::read_to_string(setup.home.join(".claude/CLAUDE.md")).unwrap();
    assert!(
        memory.contains("/.cervello/releases/") && memory.ends_with("my own rules\n"),
        "{memory}"
    );
    assert!(repair::fixes(&layout).is_empty());
    let mut after = Vec::new();
    snapshot(&setup.managed, &mut after);
    assert_eq!(floor, after);
}

#[test]
fn doctor_fix_leaves_a_changed_floor_file_to_init() {
    let setup = installed();
    let policy = setup.managed.join("cervello/policy/guard.toml");
    fs::write(&policy, "changed").unwrap();
    let (code, said) = run(&setup, "yes");
    assert_eq!(code, 0);
    assert!(said.contains("no safe fix"), "{said}");
    assert_eq!(fs::read_to_string(&policy).unwrap(), "changed");
}

#[test]
fn doctor_fix_never_follows_a_link_out_of_cervello() {
    let setup = installed();
    let layout = setup.layout();
    let outside = tempfile::tempdir().unwrap();
    let target = outside.path().join(".x.tmp");
    fs::write(&target, "keep").unwrap();
    let old = SystemTime::now() - Duration::from_secs(7200);
    fs::File::options()
        .write(true)
        .open(&target)
        .unwrap()
        .set_modified(old)
        .unwrap();
    std::os::unix::fs::symlink(outside.path(), layout.state().join("away")).unwrap();
    assert!(repair::fixes(&layout).is_empty());
    run(&setup, "yes");
    assert!(target.exists());
}

#[test]
fn a_missing_secrets_folder_comes_back_private() {
    let setup = installed();
    let layout = setup.layout();
    fs::remove_dir_all(layout.secrets()).unwrap();
    run(&setup, "yes");
    assert_eq!(mode(&layout.secrets()), 0o700);
    assert!(repair::fixes(&layout).is_empty());
}
