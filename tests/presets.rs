#![cfg(unix)]

mod config_support;
mod install_support;

use std::fs;

use cervello::install::{options, preset, repos, rules};
use config_support::Case;
use toml::Table;

fn on_mine_with_haiku_never() -> (Case, Vec<u8>) {
    let case = Case::new();
    case.go(&["set", "haiku", "never"]).unwrap();
    let mine = fs::read(case.layout().preset().join("preset.toml")).unwrap();
    (case, mine)
}

#[test]
fn preset_use_starter_shows_the_loosening_and_a_no_or_a_refusal_changes_nothing() {
    let (case, _) = on_mine_with_haiku_never();
    let home = case.home();
    assert_eq!(
        case.go_in(&home, &["preset", "use", "starter"], true, "no")
            .unwrap(),
        "1"
    );
    assert!(
        case.all()
            .contains("haiku from never to allowed, a loosening")
    );
    assert!(
        case.go_in(&home, &["preset", "use", "starter"], false, "yes")
            .is_err()
    );
    assert!(!options::on_starter(&case.layout()).unwrap());
    assert!(case.go(&["preset", "use", "other"]).is_err());
}

#[test]
fn preset_use_switches_both_ways_and_keeps_your_preset_on_disk() {
    let (case, mine) = on_mine_with_haiku_never();
    let layout = case.layout();
    assert_eq!(case.go(&["preset", "use", "starter"]).unwrap(), "0");
    assert!(options::on_starter(&layout).unwrap());
    assert_eq!(case.admin(), 1);
    assert_eq!(fs::read(layout.preset().join("preset.toml")).unwrap(), mine);
    assert_eq!(case.text("haiku"), "allowed");
    assert!(
        case.go(&["set", "helper", "opus"])
            .unwrap()
            .contains("config.toml")
    );
    assert_eq!(case.go(&["preset", "use", "starter"]).unwrap(), "0");
    assert!(case.all().contains("already in use"));
    assert_eq!(case.go(&["preset", "use", "mine"]).unwrap(), "0");
    assert_eq!(case.admin(), 1);
    assert_eq!(case.text("haiku"), "never");
    assert_eq!(case.text("helper"), "opus");
}

#[test]
fn rules_are_added_listed_and_removed_in_the_preset() {
    let case = Case::new();
    let layout = case.layout();
    assert!(rules::run(&layout, &["list"]).unwrap().contains("no rules"));
    rules::run(&layout, &["add", "Write short sentences"]).unwrap();
    rules::run(&layout, &["add", "Test before you claim"]).unwrap();
    assert!(
        rules::run(&layout, &["add", "Test before you claim"])
            .unwrap()
            .contains("already")
    );
    assert!(rules::run(&layout, &["add", "two\nlines"]).is_err());
    assert!(rules::run(&layout, &["add", "  "]).is_err());
    assert_eq!(
        rules::run(&layout, &[]).unwrap(),
        "1. Write short sentences\n2. Test before you claim"
    );
    for wrong in ["0", "3", "x"] {
        assert!(rules::run(&layout, &["remove", wrong]).is_err());
    }
    rules::run(&layout, &["remove", "1"]).unwrap();
    assert_eq!(
        fs::read_to_string(layout.preset().join("rules/owner.md")).unwrap(),
        "- Test before you claim\n"
    );
}

#[test]
fn the_declarations_match_the_registry_and_the_starter_preset_checks() {
    let items = options::declared().unwrap();
    let range = |key: &str| -> Vec<String> {
        cervello_core::options::find(&items, key)
            .unwrap()
            .range
            .iter()
            .map(|value| value.as_str().unwrap().to_string())
            .collect()
    };
    assert_eq!(range("comments"), repos::COMMENTS.to_vec());
    assert_eq!(range("agents"), repos::AGENTS.to_vec());
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("preset.toml");
    fs::write(
        &path,
        toml::to_string(&options::starter().unwrap()).unwrap(),
    )
    .unwrap();
    preset::check(&path).unwrap();
    let shipped = fs::read_to_string("presets/starter.toml").unwrap();
    assert_eq!(
        toml::from_str::<Table>(&shipped).unwrap(),
        options::starter().unwrap()
    );
}

#[test]
fn installing_from_a_preset_folder_keeps_your_rules_and_the_copy_it_replaced() {
    let base = tempfile::tempdir().unwrap();
    let starter = toml::to_string(&options::starter().unwrap()).unwrap();
    let target = base.path().join("cervello/preset");
    let source = base.path().join("mine");
    for (folder, rule) in [(&target, "- Mine\n"), (&source, "- Theirs\n")] {
        fs::create_dir_all(folder.join("rules")).unwrap();
        fs::write(folder.join("preset.toml"), &starter).unwrap();
        fs::write(folder.join("rules/owner.md"), rule).unwrap();
    }
    fs::write(target.join("connectors.toml"), "kept = true\n").unwrap();
    preset::adopt(&source, &target).unwrap();
    assert_eq!(
        fs::read_to_string(target.join("rules/owner.md")).unwrap(),
        "- Theirs\n- Mine\n"
    );
    let old = base.path().join("cervello/.preset.old");
    assert_eq!(
        fs::read_to_string(old.join("connectors.toml")).unwrap(),
        "kept = true\n"
    );
    assert_eq!(
        fs::read_to_string(source.join("rules/owner.md")).unwrap(),
        "- Theirs\n"
    );
}

fn preset_folder(folder: &std::path::Path, rules: &str) {
    let starter = toml::to_string(&options::starter().unwrap()).unwrap();
    fs::create_dir_all(folder.join("rules")).unwrap();
    fs::write(folder.join("preset.toml"), starter).unwrap();
    fs::write(folder.join("rules/owner.md"), rules).unwrap();
}

#[test]
fn rules_carried_over_skip_blank_and_repeated_lines_and_start_on_a_new_line() {
    let base = tempfile::tempdir().unwrap();
    let target = base.path().join("cervello/preset");
    let source = base.path().join("mine");
    preset_folder(&target, "- Kept\n\n- Shared\n");
    preset_folder(&source, "- Shared\n- New");
    preset::adopt(&source, &target).unwrap();
    assert_eq!(
        fs::read_to_string(target.join("rules/owner.md")).unwrap(),
        "- Shared\n- New\n- Kept\n"
    );
}

#[test]
fn a_preset_folder_inside_or_around_the_installed_copy_is_refused() {
    let base = tempfile::tempdir().unwrap();
    let target = base.path().join("cervello/preset");
    preset_folder(&target, "- Kept\n");
    let inside = target.join("mine");
    preset_folder(&inside, "- Inside\n");
    let error = preset::adopt(&inside, &target).unwrap_err();
    assert!(error.contains("Cervello's own copy"), "{error}");
    let around = base.path().join("cervello");
    preset_folder(&around, "- Around\n");
    let error = preset::adopt(&around, &target).unwrap_err();
    assert!(error.contains("Cervello's own copy"), "{error}");
}
