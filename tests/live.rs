#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use cervello::checks::live::{Tools, guard_call};
use cervello::checks::live_cases;
use cervello_core::models::Layout;

#[test]
fn the_direct_guard_call_uses_the_installed_guard_and_leaves_no_health_record() {
    let folder = tempfile::tempdir().unwrap();
    let base = folder.path();
    let layout = Layout::new(base.join("home"), base.join("vault"), base.join("managed"));
    let program = layout.cervello_root().join("bin").join("cervello-guard");
    fs::create_dir_all(program.parent().unwrap()).unwrap();
    fs::write(
        &program,
        "#!/bin/sh\ngrep -q crontab && echo '{\"permissionDecision\": \"deny\"}'\n",
    )
    .unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    let output = guard_call(&layout, base, "crontab -l");
    assert!(String::from_utf8_lossy(&output.stdout).contains("\"deny\""));
    let left = fs::read_dir(layout.state().join("health"))
        .map(|entries| {
            entries
                .flatten()
                .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "json"))
                .count()
        })
        .unwrap_or(0);
    assert_eq!(left, 0);
}

#[test]
fn cases_that_need_sudo_report_not_run_without_it() {
    let layout = Layout::new("/nowhere/home", "/nowhere/vault", "/nowhere/managed");
    let tools = Tools { sudo: false };
    assert_eq!(
        live_cases::missing_guard(&layout, Path::new("."), &tools),
        "not run, needs sudo"
    );
    assert_eq!(
        live_cases::off_switch(&layout, Path::new("."), &tools),
        "not run, needs sudo"
    );
}
