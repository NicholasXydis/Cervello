#![cfg(unix)]

mod clean_support;
mod install_support;

use std::cell::RefCell;
use std::fs;

use cervello::install::clean;
use clean_support::{Home, OWNER};
use install_support::{READY, Setup};

#[test]
fn restore_picks_by_date_and_refuses_an_archive_that_points_outside() {
    let home = Home::new();
    assert!(
        home.restore(None, "yes")
            .unwrap_err()
            .contains("no clean start archive")
    );
    home.run(&OWNER, &READY).unwrap();
    assert!(
        home.restore(Some("2020-01-01"), "yes")
            .unwrap_err()
            .contains("2020-01-01")
    );
    assert_eq!(home.restore(Some("2025"), "no").unwrap(), 1);
    assert!(!home.claude("settings.json").exists());
    let folder = clean::archive::dated(&home.setup.layout(), clean_support::machine())
        .pop()
        .unwrap();
    let manifest = folder.join("manifest.toml");
    let text = fs::read_to_string(&manifest).unwrap();
    let outside = home.setup.home.join("escaped");
    let planted = format!(
        "{text}\n[[entry]]\ngroup = \"memory\"\npath = \"{}\"\nstored = \"../../../../outside\"\n",
        outside.display()
    );
    fs::write(&manifest, planted).unwrap();
    let error = home.restore(None, "yes").unwrap_err();
    assert!(error.contains("outside the archive"), "{error}");
    assert!(!outside.exists());
    assert!(home.claude("settings.json").exists());
}

#[test]
fn init_offers_the_clean_start_once_and_then_turns_memory_off() {
    let setup = Setup::new();
    assert_eq!(setup.install(), 0);
    let managed = || fs::read_to_string(setup.managed.join("managed-settings.json")).unwrap();
    assert!(!managed().contains("autoMemoryEnabled"));
    let asked = RefCell::new(0);
    let answer = |question: &str, default: &str| {
        if question.contains("clean start") {
            *asked.borrow_mut() += 1;
            return "yes".to_string();
        }
        setup.answer(question, default, "yes")
    };
    setup.new_program("two");
    assert_eq!(setup.run_with(&answer, &install_support::plain).unwrap(), 0);
    assert!(managed().contains("\"autoMemoryEnabled\": false"));
    setup.new_program("three");
    assert_eq!(setup.run_with(&answer, &install_support::plain).unwrap(), 0);
    assert_eq!(*asked.borrow(), 1);
}

#[test]
fn uninstall_offers_the_latest_archive_back() {
    let home = Home::new();
    home.run(&OWNER, &READY).unwrap();
    let said = RefCell::new(Vec::new());
    let say = |text: &str| said.borrow_mut().push(text.to_string());
    let asked = cervello::install::uninstall::Asked {
        privileged: &install_support::plain,
        say: &say,
        ask: &|_, _| "yes".to_string(),
    };
    assert_eq!(
        cervello::install::uninstall::run(&home.setup.layout(), &asked).unwrap(),
        0
    );
    let text = said.borrow().join("\n");
    assert!(
        text.contains("latest clean start archive") && text.contains("The archive is back"),
        "{text}"
    );
    assert_eq!(
        fs::read_to_string(home.claude("settings.json")).unwrap(),
        "{\"theme\": \"dark\"}\n"
    );
    assert_eq!(
        fs::read_to_string(home.own.join("CLAUDE.md")).unwrap(),
        "Use tabs\n"
    );
    let memory = fs::read_to_string(home.claude("CLAUDE.md")).unwrap();
    assert!(
        !memory.contains("/.cervello/releases/") && memory.contains("Write short sentences"),
        "{memory}"
    );
}
