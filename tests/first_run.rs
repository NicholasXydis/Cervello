#![cfg(unix)]

mod install_support;

use std::fs;
use std::path::Path;

use cervello::install::{enforced, places, repos, scan};
use install_support::{READY, Ready, Setup, plain};

fn git_repo(path: &Path, remote: Option<&str>) {
    fs::create_dir_all(path.join(".git")).unwrap();
    let config = remote.map_or_else(String::new, |url| {
        format!("[core]\n\tbare = false\n[remote \"origin\"]\n\turl = {url}\n")
    });
    fs::write(path.join(".git").join("config"), config).unwrap();
}

fn answers(setup: &Setup, question: &str, default: &str) -> String {
    if question.contains("user names") {
        return "Owner".to_string();
    }
    setup.answer(question, default, "yes")
}

#[test]
fn a_failed_start_up_check_changes_nothing() {
    let setup = Setup::new();
    let signed_out = Ready {
        login: "none",
        obsidian: true,
    };
    let code = setup
        .run_full(
            &|question, default| setup.answer(question, default, "yes"),
            &plain,
            &signed_out,
            None,
        )
        .unwrap();
    assert_eq!(code, 1);
    assert!(!setup.home.join(".cervello").exists());
    assert!(!setup.managed.exists());
}

#[test]
fn the_scan_proposes_own_for_your_repositories_and_unknown_for_others() {
    let setup = Setup::new();
    let code = setup.home.join("Code");
    git_repo(&code.join("mine"), Some("git@host.example:Owner/mine.git"));
    git_repo(&code.join("local"), None);
    git_repo(
        &code.join("group").join("theirs"),
        Some("https://github.com/someone/theirs"),
    );
    git_repo(
        &setup.home.join("Projects").join("port"),
        Some("ssh://git@host.example:22/owner/port.git"),
    );
    assert_eq!(
        setup
            .run_full(
                &|question, default| answers(&setup, question, default),
                &plain,
                &READY,
                None
            )
            .unwrap(),
        0
    );
    let registry = repos::load(&setup.layout()).unwrap();
    let class = |name: &str| registry.repos[name].class.clone();
    assert_eq!(class("mine"), "own");
    assert_eq!(class("local"), "own");
    assert_eq!(class("theirs"), "unknown");
    assert_eq!(class("port"), "own");
    assert_eq!(
        scan::owner("git@host.example:Owner/x.git").as_deref(),
        Some("owner")
    );
    assert_eq!(
        scan::owner("https://gitlab.example/123team/x").as_deref(),
        Some("123team")
    );
}

#[test]
fn a_preset_folder_answers_its_questions_and_is_copied() {
    let setup = Setup::new();
    let folder = setup.home.join("my-preset");
    fs::create_dir_all(folder.join("rules")).unwrap();
    fs::write(
        folder.join("preset.toml"),
        "comments = \"allowed\"\nagents = [\"codex\"]\nagent_commits = false\nhaiku = \"never\"\n",
    )
    .unwrap();
    fs::write(
        folder.join("machines.toml"),
        "[machines.box]\nkind = \"server\"\n",
    )
    .unwrap();
    fs::write(folder.join("rules").join("owner.md"), "- Short sentences\n").unwrap();
    fs::write(folder.join("notes.txt"), "not a preset file\n").unwrap();
    let asked = std::cell::RefCell::new(Vec::new());
    let ask = |question: &str, default: &str| {
        asked.borrow_mut().push(question.to_string());
        setup.answer(question, default, "yes")
    };
    assert_eq!(
        setup.run_full(&ask, &plain, &READY, Some(folder)).unwrap(),
        0
    );
    let preset = setup.layout().preset();
    assert!(
        fs::read_to_string(preset.join("preset.toml"))
            .unwrap()
            .contains("allowed")
    );
    assert!(preset.join("machines.toml").exists());
    assert!(preset.join("rules").join("owner.md").exists());
    assert!(!preset.join("notes.txt").exists());
    assert!(
        !asked
            .borrow()
            .iter()
            .any(|question| question.contains("Comments") || question.contains("commit"))
    );
}

#[test]
fn a_preset_with_an_unknown_key_stops_before_the_install() {
    let setup = Setup::new();
    let folder = setup.home.join("my-preset");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("preset.toml"), "haiku = \"sometimes\"\n").unwrap();
    let result = setup.run_full(
        &|question, default| setup.answer(question, default, "yes"),
        &plain,
        &READY,
        Some(folder),
    );
    assert!(
        result
            .unwrap_err()
            .contains("haiku must be one of allowed, never")
    );
    assert!(!setup.managed.exists());
}

#[test]
fn without_a_preset_the_answers_become_the_preset() {
    let setup = Setup::new();
    assert_eq!(setup.install(), 0);
    let text = fs::read_to_string(setup.layout().preset().join("preset.toml")).unwrap();
    let table: toml::Table = toml::from_str(&text).unwrap();
    assert_eq!(table["comments"].as_str(), Some("none"));
    assert_eq!(table["agent_commits"].as_bool(), Some(false));
    assert_eq!(table["agents"].as_array().map(Vec::len), Some(0));
}

#[test]
fn t1_31_where_lists_every_path_and_each_one_marked_here_exists() {
    let setup = Setup::new();
    assert_eq!(setup.install(), 0);
    let found = places::list(&setup.layout());
    let (code, text) = places::show(&found);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("later    made in phase 1b"));
    assert!(text.contains("the managed settings"), "{text}");
    assert!(!text.contains("missing"));
    fs::remove_file(setup.managed.join("managed-settings.json")).unwrap();
    let (code, text) = places::show(&places::list(&setup.layout()));
    assert_ne!(code, 0, "{text}");
    assert!(text.contains("missing "), "{text}");
}

#[test]
fn status_shows_what_is_enforced_now() {
    let setup = Setup::new();
    assert_eq!(setup.install(), 0);
    let now = cervello_core::clock::now();
    assert!(
        enforced::report(&setup.layout(), &setup.vault, now).contains("is your vault, class own")
    );
    let text = enforced::report(&setup.layout(), &setup.home, now);
    assert!(text.contains(&setup.current()), "{text}");
    assert!(text.contains("every file matches its hash"), "{text}");
    assert!(text.contains("Guard    on"), "{text}");
    assert!(text.contains("Sandbox  on and required"), "{text}");
    assert!(
        text.contains("is not listed, so it counts as unknown"),
        "{text}"
    );
    assert!(text.contains("preset.toml"), "{text}");
}

#[test]
fn r7_the_scan_says_unknown_when_a_remote_cannot_be_read_or_is_not_yours() {
    let setup = Setup::new();
    let code = setup.home.join("Code");
    git_repo(&code.join("fork"), Some("git@host.example:owner/fork.git"));
    let config = code.join("fork/.git/config");
    let text = fs::read_to_string(&config).unwrap();
    fs::write(
        &config,
        format!(
            "{text}[remote \"upstream\"] # theirs\n\turl = https://host.example/someone/fork\n"
        ),
    )
    .unwrap();
    fs::create_dir_all(code.join("worktree")).unwrap();
    fs::write(code.join("worktree/.git"), "gitdir: /elsewhere\n").unwrap();
    git_repo(&code.join("local-clone"), Some("/Users/example/other/repo"));
    git_repo(
        &code.join("numbers"),
        Some("https://host.example/12345/repo"),
    );
    let names = vec!["owner".to_string(), "12345".to_string()];
    assert_eq!(scan::proposed(&code.join("fork"), &names), "unknown");
    assert_eq!(scan::proposed(&code.join("worktree"), &names), "unknown");
    assert_eq!(scan::proposed(&code.join("local-clone"), &names), "unknown");
    assert_eq!(scan::proposed(&code.join("numbers"), &names), "own");
}

#[test]
fn the_obsidian_install_is_offered_only_outside_tests_and_needs_a_typed_yes() {
    let setup = Setup::new();
    let missing = Ready {
        login: "claude.ai",
        obsidian: false,
    };
    let asked = std::cell::RefCell::new(Vec::new());
    let ask = |question: &str, default: &str| {
        asked.borrow_mut().push(question.to_string());
        setup.answer(question, default, "yes")
    };
    assert_eq!(setup.run_full(&ask, &plain, &missing, None).unwrap(), 0);
    assert!(
        !asked
            .borrow()
            .iter()
            .any(|question| question.contains("Homebrew"))
    );
    assert!(
        setup
            .said
            .borrow()
            .iter()
            .any(|text| text.contains("obsidian.md"))
    );
}

#[test]
fn the_obsidian_offer_comes_only_on_the_first_install_never_on_an_upgrade() {
    let home = tempfile::tempdir().unwrap();
    assert!(cervello::install::first::first_install(home.path()));
    fs::create_dir_all(home.path().join(".cervello")).unwrap();
    fs::write(
        home.path().join(".cervello/config.toml"),
        "machine = \"mac\"\n",
    )
    .unwrap();
    assert!(!cervello::install::first::first_install(home.path()));
}
