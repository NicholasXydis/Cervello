use std::fs;
use std::path::Path;

use cervello::install::repo::{self, Asked};
use cervello::install::repos;
use cervello_core::models::Layout;

fn layout() -> (tempfile::TempDir, Layout) {
    let folder = tempfile::tempdir().unwrap();
    let base = folder.path().to_path_buf();
    let layout = Layout::new(base.join("home"), base.join("vault"), base.join("managed"));
    fs::create_dir_all(layout.home.join("Code").join("app")).unwrap();
    fs::create_dir_all(layout.private()).unwrap();
    (folder, layout)
}

fn run(layout: &Layout, words: &[&str], answer: &'static str) -> Result<String, String> {
    let ask = move |_question: &str, _default: &str| answer.to_string();
    let cwd = layout.home.join("Code");
    let asked = Asked {
        ask: &ask,
        cwd: &cwd,
        comments: "none".to_string(),
    };
    repo::run(layout, words, &asked)
}

#[test]
fn repo_add_set_list_and_remove_change_the_registry_after_a_yes() {
    let (_folder, layout) = layout();
    run(&layout, &["add", "app", "--class", "own"], "yes").unwrap();
    let entry = repos::load(&layout).unwrap().repos["app"].clone();
    assert_eq!(entry.class, "own");
    assert_eq!(entry.comments, "none");
    run(
        &layout,
        &[
            "set",
            "app",
            "--agents",
            "codex,gemini",
            "--comments",
            "allowed",
        ],
        "yes",
    )
    .unwrap();
    let entry = repos::load(&layout).unwrap().repos["app"].clone();
    assert_eq!(entry.agents, vec!["codex", "gemini"]);
    assert_eq!(entry.comments, "allowed");
    assert!(run(&layout, &["list"], "no").unwrap().contains("app  own"));
    run(&layout, &["remove", "app"], "yes").unwrap();
    assert!(repos::load(&layout).unwrap().repos.is_empty());
}

#[test]
fn t1_24_a_no_changes_nothing() {
    let (_folder, layout) = layout();
    assert_eq!(
        run(&layout, &["add", "app", "--class", "own"], "no").unwrap(),
        "Nothing changed"
    );
    assert!(!repos::path(&layout).exists());
}

#[test]
fn g6_repo_refuses_shortened_flags_and_unknown_values() {
    let (_folder, layout) = layout();
    assert!(run(&layout, &["add", "app", "--clas", "own"], "yes").is_err());
    assert!(run(&layout, &["add", "app", "--class", "mine"], "yes").is_err());
    assert!(run(&layout, &["add", "app"], "yes").is_err());
    assert!(run(&layout, &["add", "missing", "--class", "own"], "yes").is_err());
    run(&layout, &["add", "app", "--class", "own"], "yes").unwrap();
    assert!(run(&layout, &["set", "app", "--agents", "cursor"], "yes").is_err());
    assert!(run(&layout, &["add", "app", "--class", "own"], "yes").is_err());
}

#[test]
fn a_hackathon_needs_its_last_day_and_counts_as_own_after_it() {
    let (_folder, layout) = layout();
    assert!(run(&layout, &["add", "app", "--class", "hackathon"], "yes").is_err());
    run(
        &layout,
        &["add", "app", "--class", "hackathon", "--ends", "2026-12-05"],
        "yes",
    )
    .unwrap();
    let registry = repos::load(&layout).unwrap();
    let inside = layout.home.join("Code").join("app");
    assert_eq!(
        repos::class_of(&layout, &registry, &inside, "2026-12-03").1,
        "hackathon"
    );
    assert_eq!(
        repos::class_of(&layout, &registry, &inside, "2026-12-06").1,
        "own"
    );
    assert_eq!(
        repos::class_of(&layout, &registry, Path::new("/"), "2026-12-03").1,
        "unknown"
    );
}

#[test]
fn the_longest_listed_path_wins() {
    let (_folder, layout) = layout();
    fs::create_dir_all(layout.home.join("Code").join("app").join("vendor")).unwrap();
    run(&layout, &["add", ".", "--class", "own"], "yes").unwrap();
    run(&layout, &["add", "app/vendor", "--class", "shared"], "yes").unwrap();
    let registry = repos::load(&layout).unwrap();
    let deep = layout.home.join("Code").join("app").join("vendor");
    assert_eq!(
        repos::class_of(&layout, &registry, &deep, "2026-12-03").1,
        "shared"
    );
    assert_eq!(
        repos::class_of(
            &layout,
            &registry,
            &layout.home.join("Code").join("app"),
            "2026-12-03"
        )
        .1,
        "own"
    );
}

#[test]
fn other_registry_tables_survive_a_change() {
    let (_folder, layout) = layout();
    fs::write(repos::path(&layout), "[later]\nkept = true\n").unwrap();
    run(&layout, &["add", "app", "--class", "own"], "yes").unwrap();
    assert!(
        fs::read_to_string(repos::path(&layout))
            .unwrap()
            .contains("kept = true")
    );
}

#[test]
fn r14_a_hackathon_end_must_be_a_real_date_and_only_a_hackathon_has_one() {
    for bad in [
        "2026-00-10",
        "2026-13-01",
        "2026-02-30",
        "2025-02-29",
        "2026-1-1",
        "26-12-01",
        "2026-12-01x",
    ] {
        assert!(repos::date(bad).is_err(), "{bad}");
    }
    for good in ["2026-12-31", "2028-02-29", "2026-04-30"] {
        assert!(repos::date(good).is_ok(), "{good}");
    }
    let (_folder, layout) = layout();
    run(&layout, &["add", "app", "--class", "own"], "yes").unwrap();
    assert!(run(&layout, &["set", "app", "--ends", "2026-12-31"], "yes").is_err());
}

#[test]
fn r15_the_home_folder_or_cervellos_own_folders_cannot_be_a_project() {
    let (_folder, layout) = layout();
    fs::create_dir_all(layout.home.join(".claude").join("x")).unwrap();
    assert!(run(&layout, &["add", "..", "--class", "own"], "yes").is_err());
    assert!(run(&layout, &["add", "/", "--class", "own"], "yes").is_err());
    assert!(run(&layout, &["add", "../.claude/x", "--class", "own"], "yes").is_err());
    assert!(!repos::path(&layout).exists());
}

#[test]
fn r6_an_unreadable_registry_is_never_overwritten() {
    let (_folder, layout) = layout();
    fs::write(repos::path(&layout), [0xff, 0xfe, 0x00]).unwrap();
    assert!(run(&layout, &["add", "app", "--class", "own"], "yes").is_err());
    assert_eq!(
        fs::read(repos::path(&layout)).unwrap(),
        vec![0xff, 0xfe, 0x00]
    );
}
