#![cfg(unix)]

mod config_support;
mod install_support;

use std::fs;

use cervello::install::{options, rules};
use config_support::Case;
use toml::Table;

#[test]
fn haiku_never_also_stops_a_haiku_helper_from_any_layer() {
    let case = Case::new();
    case.go(&["set", "haiku", "never"]).unwrap();
    let error = case.go(&["set", "helper", "claude-haiku-5-5"]).unwrap_err();
    assert!(error.contains("cannot be a Haiku model"), "{error}");
    let project = case.home().join("code/app");
    fs::create_dir_all(&project).unwrap();
    fs::write(project.join("cervello.toml"), "helper = \"haiku\"\n").unwrap();
    let result = options::resolved(&case.layout(), &project, Table::new()).unwrap();
    assert_eq!(result.values["helper"].0.as_str(), Some("sonnet"));
    assert!(result.notes.iter().any(|note| note.contains("Haiku")));
    case.go(&["set", "haiku", "allowed"]).unwrap();
    case.go(&["set", "helper", "haiku"]).unwrap();
}

#[test]
fn the_project_file_is_looked_for_only_inside_home_and_up_to_the_repository_root() {
    let case = Case::new();
    let home = case.home();
    let repo = home.join("code/app");
    fs::create_dir_all(repo.join(".git")).unwrap();
    fs::create_dir_all(repo.join("src")).unwrap();
    fs::write(home.join("code/cervello.toml"), "helper = \"opus\"\n").unwrap();
    assert_eq!(options::project_file(&repo.join("src"), &home), None);
    fs::write(repo.join("cervello.toml"), "helper = \"opus\"\n").unwrap();
    assert_eq!(
        options::project_file(&repo.join("src"), &home),
        Some(repo.join("cervello.toml"))
    );
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("cervello.toml"), "helper = \"opus\"\n").unwrap();
    assert_eq!(options::project_file(outside.path(), &home), None);
}

#[test]
fn rules_keep_every_line_written_by_hand() {
    let case = Case::new();
    let layout = case.layout();
    let file = layout.preset().join("rules/owner.md");
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, "# My rules\n\nSome words.\n- a\n  - sub\n* star\n").unwrap();
    rules::run(&layout, &["add", "b"]).unwrap();
    rules::run(&layout, &["remove", "1"]).unwrap();
    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        "# My rules\n\nSome words.\n  - sub\n* star\n- b\n"
    );
    assert_eq!(
        rules::add_all(&layout, &["b".to_string(), "c".to_string()]).unwrap(),
        1
    );
}

#[test]
fn a_tighter_project_file_in_the_current_folder_does_not_hide_a_loosening() {
    let case = config_support::Case::new();
    case.go(&["set", "haiku", "never"]).unwrap();
    let project = case.home().join("code/app");
    std::fs::create_dir_all(project.join(".git")).unwrap();
    std::fs::write(project.join("cervello.toml"), "haiku = \"never\"\n").unwrap();
    assert_eq!(
        case.go_in(&project, &["preset", "use", "starter"], true, "no")
            .unwrap(),
        "1"
    );
    assert!(
        case.all()
            .contains("haiku from never to allowed, a loosening"),
        "{}",
        case.all()
    );
}
