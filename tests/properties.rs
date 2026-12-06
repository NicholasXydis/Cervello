use std::collections::BTreeMap;

use cervello::install::repos::{self, Entry, Registry};
use cervello_core::models::Layout;
use cervello_guard::{glob, shell};
use proptest::collection::vec;
use proptest::prelude::*;

fn layout() -> (tempfile::TempDir, Layout) {
    let folder = tempfile::tempdir().unwrap();
    let layout = Layout::new(
        folder.path().join("home"),
        folder.path().join("vault"),
        folder.path().join("managed"),
    );
    std::fs::create_dir_all(layout.private()).unwrap();
    (folder, layout)
}

fn entry() -> impl Strategy<Value = Entry> {
    (
        "[a-zA-Z0-9 _./~-]{1,30}",
        prop::sample::select(repos::CLASSES.to_vec()),
        prop::sample::select(repos::COMMENTS.to_vec()),
        prop::sample::subsequence(repos::AGENTS.to_vec(), 0..=3),
        prop::option::of("20[0-9]{2}-[01][0-9]-[0-3][0-9]"),
    )
        .prop_map(|(path, class, comments, agents, ends)| Entry {
            path,
            class: class.to_string(),
            comments: comments.to_string(),
            agents: agents.into_iter().map(str::to_string).collect(),
            ends,
        })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn a_path_inside_a_git_folder_always_matches_the_protected_pattern(
        before in vec("[a-z0-9_]{1,8}", 1..5),
        after in vec("[a-z0-9_.]{1,8}", 1..4),
    ) {
        let path = format!("/{}/.git/{}", before.join("/"), after.join("/"));
        prop_assert!(glob::matches("/**/.git/**", &path), "{}", path);
    }

    #[test]
    fn a_path_with_no_git_folder_never_matches_the_protected_pattern(
        parts in vec("[a-z0-9_]{1,8}", 1..8),
    ) {
        let path = format!("/{}", parts.join("/"));
        prop_assert!(!glob::matches("/**/.git/**", &path), "{}", path);
    }

    #[test]
    fn plain_words_stay_one_command_with_the_same_words(
        words in vec("x[a-z0-9_]{0,8}", 1..6),
    ) {
        let split = shell::split(&words.join(" ")).unwrap();
        prop_assert_eq!(split.parts.len(), 1);
        prop_assert_eq!(&split.parts[0].argv, &words);
    }

    #[test]
    fn a_single_quoted_argument_comes_back_exactly(text in "[^'\\x00]{0,40}") {
        let split = shell::split(&format!("xecho '{text}'")).unwrap();
        prop_assert_eq!(split.parts.len(), 1);
        prop_assert_eq!(&split.parts[0].argv, &vec!["xecho".to_string(), text]);
    }

    #[test]
    fn commands_joined_by_semicolons_or_ands_stay_apart(
        words in vec("x[a-z0-9]{0,6}", 1..6),
        joins in vec(prop::sample::select(vec!["; ", " && ", " || ", "\n"]), 5),
    ) {
        let mut text = words[0].clone();
        for (word, join) in words.iter().skip(1).zip(joins.iter()) {
            text.push_str(join);
            text.push_str(word);
        }
        let split = shell::split(&text).unwrap();
        let names: Vec<String> = split.parts.iter().map(|part| part.argv[0].clone()).collect();
        prop_assert_eq!(names, words);
    }

    #[test]
    fn a_project_list_saved_then_loaded_is_unchanged(
        entries in vec(("[a-z][a-z0-9-]{0,12}", entry()), 0..6),
    ) {
        let (_folder, layout) = layout();
        let registry = Registry {
            repos: entries.into_iter().collect::<BTreeMap<String, Entry>>(),
            rest: toml::Table::new(),
        };
        repos::save(&layout, &registry).unwrap();
        let loaded = repos::load(&layout).unwrap();
        prop_assert_eq!(loaded.repos, registry.repos);
    }
}

#[test]
fn a_pattern_of_many_stars_is_matched_quickly() {
    let started = std::time::Instant::now();
    let stars = format!("{}x", "*".repeat(400));
    assert!(!glob::matches(&stars, "a-long-blocked-tool-name"));
    assert!(glob::matches(&stars, "a-long-blocked-tool-namex"));
    assert!(!glob::matches(&format!("**/{stars}"), "one/two/three"));
    let took = started.elapsed();
    assert!(took < std::time::Duration::from_secs(2), "{took:?}");
}
