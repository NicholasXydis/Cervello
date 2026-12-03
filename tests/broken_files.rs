#![cfg(unix)]

mod broken_support;
mod install_support;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use broken_support::{broken, huge};
use cervello::install::uninstall;
use install_support::{Setup, plain};

type Place = fn(&Setup) -> PathBuf;

fn installed() -> Setup {
    let setup = Setup::new();
    let memory = setup.home.join(".claude/CLAUDE.md");
    fs::create_dir_all(memory.parent().unwrap()).unwrap();
    fs::write(&memory, "my own rules\n").unwrap();
    assert_eq!(setup.install(), 0);
    setup
}

fn uninstall_yes(setup: &Setup) -> Result<u8, String> {
    uninstall::run(
        &setup.layout(),
        &uninstall::Asked {
            privileged: &plain,
            say: &|_| {},
            ask: &|_, _| "yes".to_string(),
        },
    )
}

#[test]
fn a_damaged_owned_list_stops_install_and_uninstall_and_changes_nothing() {
    for (how, bytes) in broken(
        &fs::read(installed().layout().state().join("owned.json")).unwrap(),
        false,
    ) {
        let setup = installed();
        let owned = setup.layout().state().join("owned.json");
        let memory = setup.home.join(".claude/CLAUDE.md");
        fs::write(&memory, "my own rules\n").unwrap();
        fs::write(&owned, &bytes).unwrap();
        let error = setup
            .run_with(&|q, d| setup.answer(q, d, "yes"), &plain)
            .unwrap_err();
        assert!(error.contains("owned.json"), "{how} {error}");
        assert_eq!(fs::read(&owned).unwrap(), bytes, "{how}");
        assert_eq!(fs::read_to_string(&memory).unwrap(), "my own rules\n");
        let error = uninstall_yes(&setup).unwrap_err();
        assert!(error.contains("owned.json"), "{how} {error}");
        assert!(
            setup.managed.join("managed-settings.json").exists(),
            "{how}"
        );
        assert!(setup.layout().state().exists(), "{how}");
    }
}

#[test]
fn a_huge_but_whole_owned_list_still_works_quickly() {
    let setup = installed();
    let owned = setup.layout().state().join("owned.json");
    fs::write(&owned, huge(&fs::read(&owned).unwrap(), false)).unwrap();
    let started = Instant::now();
    assert_eq!(uninstall_yes(&setup).unwrap(), 0);
    assert!(started.elapsed().as_secs() < 10);
    assert_eq!(
        fs::read_to_string(setup.home.join(".claude/CLAUDE.md")).unwrap(),
        "my own rules\n"
    );
}

#[test]
fn a_damaged_config_stops_install_and_names_the_file() {
    let valid = fs::read(installed().home.join(".cervello/config.toml")).unwrap();
    for (how, bytes) in broken(&valid, true) {
        let setup = installed();
        let config = setup.home.join(".cervello/config.toml");
        fs::write(&config, &bytes).unwrap();
        let before = setup.current();
        let error = setup
            .run_with(&|q, d| setup.answer(q, d, "yes"), &plain)
            .unwrap_err();
        assert!(error.contains("config.toml"), "{how} {error}");
        assert_eq!(fs::read(&config).unwrap(), bytes, "{how}");
        assert_eq!(setup.current(), before, "{how}");
    }
}

#[test]
fn a_damaged_project_list_stops_install_and_names_the_file() {
    let valid = fs::read(installed().layout().private().join("registry.toml")).unwrap();
    for (how, bytes) in broken(&valid, true) {
        let setup = installed();
        let registry = setup.layout().private().join("registry.toml");
        if how == "empty" {
            continue;
        }
        fs::write(&registry, &bytes).unwrap();
        let error = setup
            .run_with(&|q, d| setup.answer(q, d, "yes"), &plain)
            .unwrap_err();
        assert!(error.contains("registry.toml"), "{how} {error}");
        assert_eq!(fs::read(&registry).unwrap(), bytes, "{how}");
    }
}

#[test]
fn a_damaged_rollback_record_changes_nothing() {
    let setup = installed();
    setup.new_program("two");
    assert_eq!(setup.install(), 0);
    let record = setup.layout().releases().join("previous");
    let live = setup.current();
    for (how, bytes) in broken(&fs::read(&record).unwrap(), false) {
        fs::write(&record, &bytes).unwrap();
        let found =
            cervello::install::rollback::run(&setup.layout(), false, &install_support::agreed());
        assert!(!matches!(found, Ok(0)), "{how} {found:?}");
        assert_eq!(setup.current(), live, "{how}");
    }
    assert!(Path::new(&record).exists());
}

#[test]
fn doctor_names_each_damaged_file_and_fails() {
    let valid = installed();
    let tools: Place = |setup| setup.layout().current().join("policy/tools.toml");
    let hashes: Place = |setup| setup.managed.join("cervello/hashes.json");
    let pick = [(tools, true, "tools.toml"), (hashes, false, "hashes.json")];
    for (place, toml, name) in pick {
        let good = fs::read(place(&valid)).unwrap();
        let mut kinds = broken(&good, toml);
        if !toml {
            kinds.push(("emptied", b"{}".to_vec()));
        }
        for (how, bytes) in kinds {
            let setup = installed();
            fs::write(place(&setup), &bytes).unwrap();
            let found = cervello::install::doctor::run(&setup.layout(), |_| None, 0);
            let (code, text) = cervello::install::doctor::report(&found);
            assert_ne!(code, 0, "{name} {how}");
            assert!(text.contains(name), "{name} {how} {text}");
        }
    }
}
