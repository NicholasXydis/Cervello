#![cfg(unix)]

mod config_support;
mod install_support;

use std::fs;

use cervello::install::options;
use cervello_core::options::Source;
use config_support::Case;
use toml::{Table, Value};

fn rewrite(path: &std::path::Path, change: impl FnOnce(&mut Table)) {
    let mut table: Table = toml::from_str(&fs::read_to_string(path).unwrap()).unwrap();
    change(&mut table);
    fs::write(path, toml::to_string(&table).unwrap()).unwrap();
}

#[test]
fn t1_28_settings_resolve_in_the_stated_order() {
    let case = Case::new();
    let layout = case.layout();
    let project = case.home().join("code/app");
    let inner = project.join("src/deep");
    fs::create_dir_all(&inner).unwrap();
    let key = "helper_effort";
    let wanted = |text: &str, source| (text.to_string(), source);
    let preset = layout.preset().join("preset.toml");
    rewrite(&preset, |table| {
        table.remove(key);
    });
    assert_eq!(
        case.text_in(&inner, key, Table::new()),
        wanted("medium", Source::Default)
    );
    rewrite(&preset, |table| {
        table.insert(key.into(), "low".into());
    });
    assert_eq!(
        case.text_in(&inner, key, Table::new()),
        wanted("low", Source::Preset)
    );
    rewrite(&layout.config(), |table| {
        table.insert(key.into(), "high".into());
    });
    assert_eq!(
        case.text_in(&inner, key, Table::new()),
        wanted("high", Source::Machine)
    );
    fs::write(project.join("cervello.toml"), "helper_effort = \"xhigh\"\n").unwrap();
    assert_eq!(
        case.text_in(&inner, key, Table::new()),
        wanted("xhigh", Source::Project)
    );
    let mut flags = Table::new();
    flags.insert(key.into(), "default".into());
    assert_eq!(
        case.text_in(&inner, key, flags),
        wanted("default", Source::Flag)
    );
    assert_eq!(
        case.text_in(&case.home(), key, Table::new()),
        wanted("high", Source::Machine)
    );
}

#[test]
fn a_project_file_can_tighten_but_never_loosen() {
    let case = Case::new();
    let project = case.home().join("code/app");
    fs::create_dir_all(&project).unwrap();
    case.go(&["set", "haiku", "never"]).unwrap();
    fs::write(
        project.join("cervello.toml"),
        "haiku = \"allowed\"\nagents = [\"codex\"]\nhelper = \"opus\"\n",
    )
    .unwrap();
    let result = options::resolved(&case.layout(), &project, Table::new()).unwrap();
    assert_eq!(result.values["haiku"].0.as_str(), Some("never"));
    assert_eq!(result.values["agents"].0, Value::Array(Vec::new()));
    assert_eq!(result.values["helper"].0.as_str(), Some("opus"));
    assert_eq!(result.notes.len(), 2, "{:?}", result.notes);
    assert!(result.notes.iter().all(|note| note.contains("loosen")));
    fs::write(project.join("cervello.toml"), "agent_commits = false\n").unwrap();
    let result = options::resolved(&case.layout(), &project, Table::new()).unwrap();
    assert_eq!(result.values["agent_commits"].1, Source::Project);
}

#[test]
fn a_damaged_project_file_is_skipped_with_a_note_and_a_damaged_config_stops() {
    let case = Case::new();
    let layout = case.layout();
    let project = case.home().join("code/app");
    fs::create_dir_all(&project).unwrap();
    fs::write(project.join("cervello.toml"), "haiku = [").unwrap();
    let result = options::resolved(&layout, &project, Table::new()).unwrap();
    assert!(result.notes[0].contains("cervello.toml"));
    fs::write(
        project.join("cervello.toml"),
        "haiku = \"sometimes\"\nnew_key = 1\n",
    )
    .unwrap();
    let result = options::resolved(&layout, &project, Table::new()).unwrap();
    assert_eq!(result.notes.len(), 2, "{:?}", result.notes);
    fs::write(layout.config(), "vault = [").unwrap();
    let error = options::resolved(&layout, &project, Table::new()).unwrap_err();
    assert!(error.contains("config.toml"), "{error}");
}

#[test]
fn config_set_writes_the_preset_and_machine_writes_this_machine_only() {
    let case = Case::new();
    let layout = case.layout();
    assert!(
        case.go(&["set", "helper", "opus"])
            .unwrap()
            .contains("preset.toml")
    );
    let preset = fs::read_to_string(layout.preset().join("preset.toml")).unwrap();
    assert!(preset.contains("helper = \"opus\""));
    let said = case.go(&["set", "--machine", "helper", "sonnet"]).unwrap();
    assert!(said.contains("config.toml"), "{said}");
    let config = fs::read_to_string(layout.config()).unwrap();
    assert!(config.contains("helper = \"sonnet\"") && config.contains("vault"));
    assert_eq!(
        case.value_in(&case.home(), "helper", Table::new()).1,
        Source::Machine
    );
    let said = case.go(&["reset", "helper", "--machine"]).unwrap();
    assert!(said.contains("it is now opus"), "{said}");
    assert_eq!(
        case.text_in(&case.home(), "helper", Table::new()),
        ("opus".to_string(), Source::Preset)
    );
    assert!(
        case.go(&["reset", "helper", "--machine"])
            .unwrap()
            .contains("nothing changed")
    );
    assert_eq!(case.admin(), 0);
}

#[test]
fn a_loosening_needs_the_admin_password_and_a_refusal_changes_nothing() {
    let case = Case::new();
    let layout = case.layout();
    case.go(&["set", "haiku", "never"]).unwrap();
    assert_eq!(case.admin(), 0);
    let before = fs::read(layout.preset().join("preset.toml")).unwrap();
    for words in [
        vec!["set", "haiku", "allowed"],
        vec!["reset", "haiku"],
        vec!["set", "agents", "codex,gemini"],
        vec!["set", "agent_commits", "yes"],
    ] {
        let error = case.go_in(&case.home(), &words, false, "").unwrap_err();
        assert!(error.contains("did not change"), "{words:?} {error}");
        assert_eq!(
            fs::read(layout.preset().join("preset.toml")).unwrap(),
            before
        );
    }
    assert_eq!(case.admin(), 4);
    case.go(&["set", "haiku", "allowed"]).unwrap();
    assert_eq!(case.admin(), 5);
    assert!(case.all().contains("loosens haiku"));
}

#[test]
fn config_refuses_bad_values_and_unknown_keys() {
    let case = Case::new();
    for (words, wanted) in [
        (vec!["set", "haiku", "sometimes"], "must be one of"),
        (vec!["set", "checker_steps", "lots"], "whole number"),
        (vec!["set", "checker_steps", "0"], "from 1 to 200"),
        (vec!["set", "agents", "cursor"], "may hold only"),
        (vec!["set", "nothing", "1"], "not a setting"),
        (vec!["set", "vault", "/tmp"], "not a setting"),
        (vec!["explain", "nothing"], "not a setting"),
        (vec!["list", "--machine"], "Use cervello config"),
        (vec!["set", "haiku"], "Use cervello config"),
    ] {
        let error = case.go(&words).unwrap_err();
        assert!(error.contains(wanted), "{words:?} {error}");
    }
}

#[test]
fn config_lists_and_explains_every_setting_with_its_source() {
    let case = Case::new();
    let listed = case.go(&[]).unwrap();
    for item in options::declared().unwrap() {
        assert!(listed.contains(&item.key), "{}", item.key);
    }
    assert!(listed.contains("Preset in use: mine"));
    let explained = case.go(&["explain", "haiku"]).unwrap();
    assert!(explained.contains("Allowed allowed, never"), "{explained}");
    assert!(explained.contains("admin password"), "{explained}");
}

#[test]
fn listing_or_explaining_takes_no_machine_flag() {
    let case = Case::new();
    assert!(case.go(&["list", "--machine"]).is_err());
    assert!(case.go(&["explain", "helper", "--machine"]).is_err());
    assert!(case.go(&["list"]).is_ok());
}

#[test]
fn a_missing_settings_file_is_empty_and_a_folder_in_its_place_is_an_error() {
    let folder = tempfile::tempdir().unwrap();
    assert_eq!(options::table(&folder.path().join("none.toml")), Ok(None));
    let error = options::table(folder.path()).unwrap_err();
    assert!(error.contains("cannot be read"), "{error}");
}
