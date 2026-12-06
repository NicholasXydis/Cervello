#![cfg(unix)]

#[path = "install_support/mod.rs"]
mod install_support;

use std::path::Path;

use cervello::install::preflight::{self, Mark};
use cervello::install::probe::Probe;
use cervello_core::platform::System;
use install_support::{READY, Ready};

struct Changed<'a> {
    base: &'a Ready,
    program: &'static str,
    answer: Option<(i32, &'static str)>,
    missing: &'static str,
}

impl Probe for Changed<'_> {
    fn run(&self, program: &str, args: &[&str]) -> Option<(i32, String)> {
        if program == self.program {
            return self.answer.map(|(code, text)| (code, text.to_string()));
        }
        self.base.run(program, args)
    }

    fn read(&self, path: &Path) -> Option<String> {
        self.base.read(path)
    }

    fn exists(&self, path: &Path) -> bool {
        self.base.exists(path)
    }

    fn found(&self, program: &str) -> bool {
        program != self.missing && self.base.found(program)
    }
}

fn changed(program: &'static str, answer: Option<(i32, &'static str)>) -> Changed<'static> {
    Changed {
        base: &READY,
        program,
        answer,
        missing: "",
    }
}

fn mark(probe: &dyn Probe, system: System, name: &str) -> Mark {
    let lines = preflight::run(probe, system, Path::new("/home"));
    lines.iter().find(|line| line.name == name).unwrap().mark
}

#[test]
fn a_ready_mac_passes_every_line() {
    let lines = preflight::run(&READY, System::MacOs, Path::new("/home"));
    assert!(!preflight::blocked(&lines));
    assert!(preflight::show(&lines).ends_with("Everything Cervello needs is here"));
}

#[test]
fn a_missing_claude_or_login_stops_init() {
    let missing = changed("claude", None);
    assert!(preflight::blocked(&preflight::run(
        &missing,
        System::MacOs,
        Path::new("/home")
    )));
    let key = Ready {
        login: "api_key",
        obsidian: true,
    };
    assert_eq!(mark(&key, System::MacOs, "Claude login"), Mark::Fail);
    let none = Ready {
        login: "none",
        obsidian: true,
    };
    assert_eq!(mark(&none, System::MacOs, "Claude login"), Mark::Fail);
}

#[test]
fn no_admin_an_old_mac_or_a_full_disk_stops_init() {
    assert_eq!(
        mark(
            &changed("id", Some((0, "staff"))),
            System::MacOs,
            "Admin rights"
        ),
        Mark::Fail
    );
    assert_eq!(
        mark(
            &changed("sw_vers", Some((0, "12.7.4"))),
            System::MacOs,
            "System"
        ),
        Mark::Fail
    );
    let full = changed(
        "df",
        Some((
            0,
            "Filesystem 1024-blocks Used Available Capacity Mounted\n/dev/disk3 100 1 1000 1% /\n",
        )),
    );
    assert_eq!(mark(&full, System::MacOs, "Disk space"), Mark::Fail);
}

#[test]
fn linux_needs_bubblewrap_and_socat() {
    let probe = Changed {
        base: &READY,
        program: "",
        answer: None,
        missing: "socat",
    };
    let lines = preflight::run(&probe, System::Linux, Path::new("/home"));
    let tools = lines
        .iter()
        .find(|line| line.name == "Sandbox tools")
        .unwrap();
    assert_eq!(tools.mark, Mark::Fail);
    assert!(tools.found.contains("socat"));
    assert!(preflight::blocked(&lines));
}

#[test]
fn a_missing_obsidian_is_shown_but_does_not_stop_init() {
    let probe = Ready {
        login: "claude.ai",
        obsidian: false,
    };
    let lines = preflight::run(&probe, System::MacOs, Path::new("/home"));
    assert_eq!(
        lines
            .iter()
            .find(|line| line.name == "Obsidian")
            .unwrap()
            .mark,
        Mark::Fail
    );
    assert!(!preflight::blocked(&lines));
    assert!(preflight::show(&lines).ends_with("offers to fix the lines marked fail"));
}

#[test]
fn t1_27_init_check_changes_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_cervello"))
        .args(["init", "--check"])
        .env_clear()
        .env("HOME", folder.path())
        .env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin")
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("Claude Code"), "{text}");
    assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 0);
}

#[test]
fn an_older_claude_code_than_the_tested_one_stops_init() {
    let tested = cervello::install::claude::tested_version();
    assert!(tested.starts_with("2."), "{tested}");
    assert!(cervello::install::claude::older("2.1.94", "2.1.332"));
    assert!(cervello::install::claude::older("1.9.999", "2.1.332"));
    assert!(!cervello::install::claude::older("2.1.332", "2.1.332"));
    assert!(!cervello::install::claude::older("2.10.0", "2.1.332"));
    let old = changed("claude", Some((0, "2.1.200 (Claude Code)")));
    let lines = preflight::run(&old, System::MacOs, Path::new("/home"));
    let line = lines
        .iter()
        .find(|line| line.name == "Claude Code")
        .unwrap();
    assert_eq!(line.mark, Mark::Fail);
    assert!(preflight::blocked(&lines));
}

#[test]
fn the_version_floor_never_passes_the_tested_version() {
    let settings: toml::Table =
        toml::from_str(&std::fs::read_to_string("policy/settings.toml").unwrap()).unwrap();
    let floor = settings["session"]["required_minimum_version"]
        .as_str()
        .unwrap();
    let tested = cervello::install::claude::tested_version();
    assert!(!tested.is_empty());
    assert!(
        !cervello::install::claude::older(&tested, floor),
        "{floor} {tested}"
    );
}

#[test]
fn linux_stops_when_bubblewrap_is_installed_but_blocked() {
    let probe = Changed {
        base: &READY,
        program: "bwrap",
        answer: Some((
            1,
            "bwrap: loopback: Failed RTM_NEWADDR: Operation not permitted",
        )),
        missing: "",
    };
    let lines = preflight::run(&probe, System::Linux, Path::new("/home"));
    let tools = lines
        .iter()
        .find(|line| line.name == "Sandbox tools")
        .unwrap();
    assert_eq!(tools.mark, Mark::Fail);
    assert!(tools.found.contains("AppArmor"));
    assert!(preflight::blocked(&lines));
}

#[test]
fn two_gigabytes_free_is_just_enough() {
    let disk = |kilobytes: &'static str| {
        changed(
            "df",
            Some((
                0,
                Box::leak(
                    format!(
                        "Filesystem 1024-blocks Used Available Capacity Mounted\n/dev/disk3 100 1 {kilobytes} 1% /\n"
                    )
                    .into_boxed_str(),
                ),
            )),
        )
    };
    assert_eq!(
        mark(&disk("2097151"), System::MacOs, "Disk space"),
        Mark::Fail
    );
    assert_eq!(
        mark(&disk("2097152"), System::MacOs, "Disk space"),
        Mark::Pass
    );
}

#[test]
fn a_mac_needs_the_admin_group_and_linux_takes_wheel() {
    let wheel = changed("id", Some((0, "staff wheel")));
    assert_eq!(mark(&wheel, System::MacOs, "Admin rights"), Mark::Fail);
    assert_eq!(mark(&wheel, System::Linux, "Admin rights"), Mark::Pass);
}

#[test]
fn obsidian_on_a_mac_is_found_as_an_app_without_a_command() {
    let probe = Changed {
        base: &READY,
        program: "",
        answer: None,
        missing: "obsidian",
    };
    assert_eq!(mark(&probe, System::MacOs, "Obsidian"), Mark::Pass);
    assert_eq!(mark(&probe, System::Linux, "Obsidian"), Mark::Fail);
}

#[test]
fn an_api_key_login_is_named_as_the_reason() {
    let probe = Ready {
        login: "api_key",
        obsidian: true,
    };
    let lines = preflight::run(&probe, System::MacOs, Path::new("/home"));
    let login = lines
        .iter()
        .find(|line| line.name == "Claude login")
        .unwrap();
    assert_eq!(login.mark, Mark::Fail);
    assert!(login.found.contains("API key"), "{}", login.found);
}
