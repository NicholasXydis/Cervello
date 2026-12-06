#![cfg(unix)]

mod install_support;

use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};

use cervello::install::first::{gate, nickname, settle_preset};
use cervello::install::init::Options;
use cervello::install::probe::Probe;
use cervello::install::repos;
use cervello_core::platform::System;
use install_support::{READY, Ready, Setup, no_fetch, plain};

struct NoBrew;

impl Probe for NoBrew {
    fn run(&self, program: &str, args: &[&str]) -> Option<(i32, String)> {
        READY.run(program, args)
    }
    fn read(&self, path: &Path) -> Option<String> {
        READY.read(path)
    }
    fn exists(&self, _path: &Path) -> bool {
        false
    }
    fn found(&self, program: &str) -> bool {
        program != "brew" && program != "obsidian"
    }
}

const MISSING: Ready = Ready {
    login: "claude.ai",
    obsidian: false,
};

struct Offer {
    apps: bool,
    system: System,
    upgrade: bool,
    answer: &'static str,
}

const BASE: Offer = Offer {
    apps: true,
    system: System::MacOs,
    upgrade: false,
    answer: "yes",
};

fn offered(offer: &Offer, probe: &dyn Probe) -> (Vec<String>, Vec<String>) {
    let home = tempfile::tempdir().unwrap();
    if offer.upgrade {
        fs::create_dir_all(home.path().join(".cervello")).unwrap();
        fs::write(
            home.path().join(".cervello/config.toml"),
            "machine = \"mac\"\n",
        )
        .unwrap();
    }
    let acted = RefCell::new(Vec::new());
    let asked = RefCell::new(Vec::new());
    let act = |program: &str, args: &[&str]| {
        acted
            .borrow_mut()
            .push(format!("{program} {}", args.join(" ")));
        Ok(())
    };
    let ask = |question: &str, _default: &str| {
        asked.borrow_mut().push(question.to_string());
        offer.answer.to_string()
    };
    let options = Options {
        home: home.path().to_path_buf(),
        managed: home.path().join("managed"),
        program: None,
        guard: None,
        scanner: None,
        owner: None,
        ask: &ask,
        say: &|_| {},
        privileged: &plain,
        fetch: &no_fetch,
        probe,
        system: offer.system,
        preset: None,
        act: &act,
        apps: offer.apps,
    };
    assert!(gate(&options));
    (acted.into_inner(), asked.into_inner())
}

#[test]
fn a_missing_obsidian_is_installed_on_a_first_mac_install_after_a_yes() {
    let (acted, asked) = offered(&BASE, &MISSING);
    assert_eq!(acted, ["brew install --cask obsidian"]);
    assert!(asked.iter().any(|question| question.contains("Homebrew")));
}

#[test]
fn obsidian_is_never_installed_without_every_condition() {
    let cases = [
        (
            Offer {
                answer: "no",
                ..BASE
            },
            &MISSING as &dyn Probe,
        ),
        (
            Offer {
                apps: false,
                ..BASE
            },
            &MISSING,
        ),
        (
            Offer {
                upgrade: true,
                ..BASE
            },
            &MISSING,
        ),
        (
            Offer {
                system: System::Linux,
                ..BASE
            },
            &MISSING,
        ),
        (BASE, &NoBrew),
        (BASE, &READY),
    ];
    for (index, (offer, probe)) in cases.iter().enumerate() {
        let (acted, _) = offered(offer, *probe);
        assert!(acted.is_empty(), "case {index} ran {acted:?}");
    }
}

#[test]
fn each_system_has_its_short_name() {
    assert_eq!(nickname(System::MacOs), "mac");
    assert_eq!(nickname(System::Linux), "linux");
    assert_eq!(nickname(System::Windows), "windows");
}

fn settle(setup: &Setup, commits: &str) -> (Vec<String>, String) {
    let asked = RefCell::new(Vec::new());
    let said = RefCell::new(Vec::new());
    let ask = |question: &str, default: &str| {
        asked.borrow_mut().push(question.to_string());
        if question.contains("May agents commit") {
            commits.to_string()
        } else {
            default.to_string()
        }
    };
    let say = |text: &str| said.borrow_mut().push(text.to_string());
    let options = Options {
        home: setup.home.clone(),
        managed: setup.managed.clone(),
        program: None,
        guard: None,
        scanner: None,
        owner: None,
        ask: &ask,
        say: &say,
        privileged: &plain,
        fetch: &no_fetch,
        probe: &READY,
        system: System::current(),
        preset: None,
        act: &install_support::no_act,
        apps: false,
    };
    settle_preset(&setup.layout(), &options).unwrap();
    (asked.into_inner(), said.into_inner().join("\n"))
}

#[test]
fn a_saved_preset_is_not_asked_again_and_agent_commits_get_a_note() {
    let setup = Setup::new();
    let (asked, said) = settle(&setup, "yes");
    assert!(asked.iter().any(|question| question.contains("Comments")));
    assert!(said.contains("still refuses every agent commit"), "{said}");
    let (asked, said) = settle(&setup, "no");
    assert!(asked.is_empty(), "{asked:?}");
    assert!(said.contains("still refuses every agent commit"), "{said}");
    let fresh = Setup::new();
    let (_, said) = settle(&fresh, "no");
    assert!(!said.contains("still refuses every agent commit"), "{said}");
}

fn git_repo(path: &Path) {
    fs::create_dir_all(path.join(".git")).unwrap();
    fs::write(path.join(".git").join("config"), "").unwrap();
}

#[test]
fn other_project_folders_named_at_install_are_scanned() {
    let setup = Setup::new();
    let elsewhere: PathBuf = setup.home.join("elsewhere");
    git_repo(&elsewhere.join("side"));
    let path = elsewhere.to_string_lossy().to_string();
    let ask = |question: &str, default: &str| {
        if question.contains("Other folders") {
            format!(" , {path} ,")
        } else {
            setup.answer(question, default, "yes")
        }
    };
    assert_eq!(setup.run_full(&ask, &plain, &READY, None).unwrap(), 0);
    let registry = repos::load(&setup.layout()).unwrap();
    assert!(
        registry.repos.contains_key("side"),
        "{:?}",
        registry.repos.keys()
    );
}

#[test]
fn a_second_install_with_nothing_to_change_asks_nothing_about_the_setup() {
    let setup = Setup::new();
    assert_eq!(setup.install(), 0);
    let asked = RefCell::new(Vec::new());
    let ask = |question: &str, default: &str| {
        asked.borrow_mut().push(question.to_string());
        setup.answer(question, default, "yes")
    };
    assert_eq!(setup.run_with(&ask, &plain).unwrap(), 0);
    assert!(
        !asked
            .borrow()
            .iter()
            .any(|question| question.contains("Apply these changes")),
        "{:?}",
        asked.borrow()
    );
}
