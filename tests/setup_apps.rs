mod module_support;
mod setup_support;

use std::fs;

use cervello::setup::{apps, plan};
use module_support::Home;
use setup_support::{Recorder, run_on};

fn pinned(home: &Home) {
    let config = plan::mise_config(&home.layout.home);
    fs::create_dir_all(config.parent().unwrap()).unwrap();
    let groups = plan::groups(&home.release).unwrap();
    let lines: String = groups.groups["terminal"]
        .mise
        .iter()
        .map(|(tool, pin)| format!("{tool} = \"{pin}\"\n"))
        .collect();
    fs::write(&config, format!("[tools]\n{lines}")).unwrap();
}

fn installs(runner: &Recorder) -> Vec<String> {
    runner
        .calls()
        .into_iter()
        .filter(|call| call.contains(" install"))
        .collect()
}

#[test]
fn on_macos_missing_apps_are_listed_once_and_installed_from_homebrew_after_a_yes() {
    let home = Home::new();
    let runner = Recorder::new(&home.layout.home);
    let (result, said) = run_on(&home, &runner, "y", &["terminal"], "macos");
    assert_eq!(result, Ok(0), "{said}");
    assert!(said.contains("cannot be pinned"), "{said}");
    assert!(said.contains("wget from Homebrew"), "{said}");
    assert!(said.contains("ghostty, an app from Homebrew"), "{said}");
    assert_eq!(said.matches("Install these apps?").count(), 1, "{said}");
    assert_eq!(
        installs(&runner),
        ["brew install wget", "brew install --cask ghostty"]
    );
    assert!(said.contains("leaves them installed"), "{said}");
}

#[test]
fn on_linux_wget_comes_from_apt_with_sudo() {
    let home = Home::new();
    let runner = Recorder::new(&home.layout.home);
    let (result, said) = run_on(&home, &runner, "y", &["terminal"], "linux");
    assert_eq!(result, Ok(0), "{said}");
    assert!(
        said.contains("wget from apt, which asks for your password"),
        "{said}"
    );
    assert_eq!(installs(&runner), ["sudo apt-get install -y wget"]);
    assert!(!said.contains("ghostty"), "{said}");
}

#[test]
fn apps_already_installed_are_not_asked_about() {
    let home = Home::new();
    let mut runner = Recorder::new(&home.layout.home);
    runner.replies = vec![
        ("brew list --formula --versions wget", "wget 1.25.0\n"),
        ("brew list --cask --versions ghostty", "ghostty 1.4.0\n"),
    ];
    let (result, said) = run_on(&home, &runner, "y", &["terminal"], "macos");
    assert_eq!(result, Ok(0), "{said}");
    assert!(!said.contains("Install these apps?"), "{said}");
    assert!(installs(&runner).is_empty(), "{:?}", runner.calls());
    let mut linux = Recorder::new(&home.layout.home);
    linux.replies = vec![(
        "dpkg-query --show --showformat=${Status} wget",
        "install ok installed",
    )];
    let (_, said) = run_on(&home, &linux, "y", &["terminal"], "linux");
    assert!(!said.contains("Install these apps?"), "{said}");
}

#[test]
fn a_missing_package_manager_skips_its_apps_and_setup_still_ends_well() {
    let home = Home::new();
    let mut runner = Recorder::new(&home.layout.home);
    runner.missing = vec!["brew --version"];
    let (result, said) = run_on(&home, &runner, "y", &["terminal"], "macos");
    assert_eq!(result, Ok(0), "{said}");
    assert!(
        said.contains("wget, since Homebrew was not found"),
        "{said}"
    );
    assert!(
        said.contains("ghostty, since Homebrew was not found"),
        "{said}"
    );
    assert!(installs(&runner).is_empty(), "{:?}", runner.calls());
}

#[test]
fn a_no_installs_no_app_and_a_failed_install_names_the_apps() {
    let home = Home::new();
    pinned(&home);
    let runner = Recorder::new(&home.layout.home);
    let (result, said) = run_on(&home, &runner, "n", &["terminal"], "macos");
    assert_eq!(result, Ok(0), "{said}");
    assert!(said.contains("No app was installed."), "{said}");
    assert!(installs(&runner).is_empty(), "{:?}", runner.calls());
    let mut failing = Recorder::new(&home.layout.home);
    failing.failing = Some("apt-get install");
    let (result, _) = run_on(&home, &failing, "y", &["terminal"], "linux");
    let error = result.unwrap_err();
    assert!(
        error.contains("No app was installed. wget did not install"),
        "{error}"
    );
}

#[test]
fn only_plain_package_names_are_accepted_and_other_systems_get_no_apps() {
    let bad: plan::Groups =
        toml::from_str("[groups.terminal.apps.macos]\nbrew = [\"--force\"]\n").unwrap();
    let chosen = vec!["terminal".to_string()];
    let error = apps::wanted(&bad, &chosen, "macos").unwrap_err();
    assert!(error.contains("not a plain package name"), "{error}");
    for name in ["wget", "python@3.14", "g++", "a.b_c-d"] {
        assert!(apps::plain(name), "{name}");
    }
    for name in ["", "-x", "a b", "a;b", "a/b"] {
        assert!(!apps::plain(name), "{name}");
    }
    let home = Home::new();
    let groups = plan::groups(&home.release).unwrap();
    assert!(
        apps::wanted(&groups, &chosen, "windows")
            .unwrap()
            .is_empty()
    );
}

#[test]
fn only_the_missing_app_is_listed_and_each_manager_is_checked_once() {
    let home = Home::new();
    let mut runner = Recorder::new(&home.layout.home);
    runner.replies = vec![("brew list --formula --versions wget", "wget 1.25.0\n")];
    let (result, said) = run_on(&home, &runner, "y", &["terminal"], "macos");
    assert_eq!(result, Ok(0), "{said}");
    assert!(!said.contains("wget from Homebrew"), "{said}");
    assert_eq!(installs(&runner), ["brew install --cask ghostty"]);
    let checks = runner
        .calls()
        .iter()
        .filter(|call| *call == "brew --version")
        .count();
    assert_eq!(checks, 1, "{:?}", runner.calls());
}

#[test]
fn a_failed_cask_still_installs_the_rest_and_says_what_installed() {
    let home = Home::new();
    let mut runner = Recorder::new(&home.layout.home);
    runner.failing = Some("--cask");
    let (result, said) = run_on(&home, &runner, "y", &["terminal"], "macos");
    let error = result.unwrap_err();
    assert!(error.contains("wget installed"), "{error}");
    assert!(error.contains("ghostty did not install"), "{error}");
    assert!(error.contains("already in Applications"), "{error}");
    assert!(!said.contains("The apps are installed"), "{said}");
}

#[test]
fn apt_refreshes_its_lists_first_and_reads_dpkg_status_exactly() {
    let home = Home::new();
    let mut runner = Recorder::new(&home.layout.home);
    runner.replies = vec![(
        "dpkg-query --show --showformat=${Status} wget",
        "deinstall ok config-files",
    )];
    let (result, said) = run_on(&home, &runner, "y", &["terminal"], "linux");
    assert_eq!(result, Ok(0), "{said}");
    let calls = runner.calls();
    let update = calls.iter().position(|call| call == "sudo apt-get update");
    let install = calls
        .iter()
        .position(|call| call == "sudo apt-get install -y wget");
    assert!(update.is_some() && update < install, "{calls:?}");
    let mut gone = Recorder::new(&home.layout.home);
    gone.missing = vec!["apt-get --version"];
    let (result, said) = run_on(&home, &gone, "y", &["terminal"], "linux");
    assert_eq!(result, Ok(0), "{said}");
    assert!(said.contains("wget, since apt was not found"), "{said}");
    assert!(!gone.calls().iter().any(|call| call.starts_with("sudo")));
}

#[test]
fn a_bad_app_name_stops_setup_before_mise_changes_anything() {
    let mut home = Home::new();
    let release = home.layout.home.join("release");
    fs::create_dir_all(release.join("policy")).unwrap();
    fs::create_dir_all(release.join("stacks")).unwrap();
    let policy = fs::read_to_string(home.release.join("policy").join("setup.toml")).unwrap();
    let bad = policy.replace("brew = [\"wget\"]", "brew = [\"--force\"]");
    assert_ne!(bad, policy);
    fs::write(release.join("policy").join("setup.toml"), bad).unwrap();
    home.release = release;
    let runner = Recorder::new(&home.layout.home);
    let (result, said) = run_on(&home, &runner, "y", &["terminal"], "macos");
    assert!(
        result.unwrap_err().contains("not a plain package name"),
        "{said}"
    );
    assert!(
        !runner
            .calls()
            .iter()
            .any(|call| call.contains("use --global")),
        "{:?}",
        runner.calls()
    );
}
