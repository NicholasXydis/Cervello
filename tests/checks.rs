use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use cervello::checks::{self, Limits, credits, quotes, refs, style};
use serde::Deserialize;

fn root() -> PathBuf {
    std::env::current_dir().expect("a working folder")
}

fn fixtures(name: &str) -> PathBuf {
    root().join("tests/fixtures").join(name)
}

fn read<T: for<'de> Deserialize<'de>>(path: &Path) -> T {
    toml::from_str(&fs::read_to_string(path).expect("readable")).expect("parses")
}

fn fixture_limits() -> Limits {
    Limits {
        code_file: 300,
        other_file: 500,
        function: 50,
        pack: 60,
        files: BTreeMap::new(),
    }
}

#[derive(Deserialize)]
struct Structure {
    case: Vec<StructureCase>,
}

#[derive(Deserialize)]
struct StructureCase {
    id: String,
    check: String,
    tree: String,
    expect: Vec<String>,
    #[serde(default)]
    exact: bool,
}

#[test]
fn the_repository_passes_its_own_checks() {
    let root = root();
    let limits = Limits::load(&root).expect("limits load");
    let found: Vec<String> = checks::run(&root, &limits)
        .iter()
        .map(ToString::to_string)
        .collect();
    assert!(found.is_empty(), "\n{}", found.join("\n"));
}

#[test]
fn t1_9_every_structure_case_holds() {
    structure_cases(|_| true);
}

#[test]
fn f22_relative_imports_are_resolved_before_the_direction_check() {
    structure_cases(|id| id == "F22");
}

fn structure_cases(wanted: impl Fn(&str) -> bool) {
    let cases: Structure = read(&fixtures("structure/cases.toml"));
    let mut failures = Vec::new();
    let chosen: Vec<_> = cases
        .case
        .into_iter()
        .filter(|case| wanted(&case.id))
        .collect();
    assert!(!chosen.is_empty(), "no structure case was chosen");
    for case in chosen {
        let tree = fixtures("structure").join(&case.tree);
        let found: Vec<String> = checks::by_name(&case.check, &tree, &fixture_limits())
            .iter()
            .map(ToString::to_string)
            .collect();
        for wanted in &case.expect {
            if !found.iter().any(|line| line.contains(wanted.as_str())) {
                failures.push(format!(
                    "{} {}: {wanted:?} not in {found:?}",
                    case.id, case.tree
                ));
            }
        }
        if case.exact && found.len() != case.expect.len() {
            failures.push(format!(
                "{} {}: expected only {:?}, got {found:?}",
                case.id, case.tree, case.expect
            ));
        }
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

#[test]
fn t1_9_a_public_clone_without_the_map_skips_the_map_check() {
    let tree = fixtures("structure/nomap");
    assert!(checks::by_name("map", &tree, &fixture_limits()).is_empty());
}

#[derive(Deserialize)]
struct Style {
    case: Vec<StyleCase>,
}

#[derive(Deserialize)]
struct StyleCase {
    file: String,
    expect: Vec<String>,
    clean_lines: Vec<usize>,
}

#[test]
fn r10_style_flags_colons_semicolons_and_dashes() {
    let cases: Style = read(&fixtures("style/cases.toml"));
    for case in cases.case {
        let problems = style::check_file(&fixtures("style"), &case.file);
        let found: Vec<String> = problems.iter().map(ToString::to_string).collect();
        for wanted in &case.expect {
            assert!(
                found.iter().any(|line| line.starts_with(wanted.as_str())),
                "{wanted} not in {found:?}"
            );
        }
        for problem in &problems {
            assert!(!case.clean_lines.contains(&problem.line), "{found:?}");
        }
    }
}

#[derive(Deserialize)]
struct Refs {
    case: Vec<RefsCase>,
}

#[derive(Deserialize)]
struct RefsCase {
    tree: String,
    expect: Vec<String>,
}

#[test]
fn t1_9_cross_references_pass_real_sections_and_catch_planted_breaks() {
    let cases: Refs = read(&fixtures("refs/cases.toml"));
    for case in cases.case {
        let found: Vec<String> = refs::check(&fixtures("refs").join(&case.tree))
            .iter()
            .map(ToString::to_string)
            .collect();
        assert_eq!(found.len(), case.expect.len(), "{found:?}");
        for wanted in &case.expect {
            assert!(
                found.iter().any(|line| line.starts_with(wanted.as_str())),
                "{wanted} not in {found:?}"
            );
        }
    }
}

#[derive(Deserialize)]
struct Quotes {
    case: Vec<QuoteCase>,
}

#[derive(Deserialize)]
struct QuoteCase {
    quote: String,
    page: u32,
    found: bool,
    elsewhere: Option<Vec<u32>>,
}

#[test]
fn t1_8_f24_a_quote_is_found_only_at_its_cited_page_and_an_empty_quote_fails() {
    let text = fs::read_to_string(fixtures("sources/note.md")).unwrap();
    let cases: Quotes = read(&fixtures("sources/cases.toml"));
    for case in cases.case {
        assert_eq!(
            quotes::find(&text, &case.quote, case.page),
            case.found,
            "{:?}",
            case.quote
        );
        if let Some(elsewhere) = case.elsewhere {
            assert_eq!(
                quotes::locate(&text, &case.quote),
                elsewhere,
                "{:?}",
                case.quote
            );
        }
    }
}

#[test]
fn t1_8_the_quote_command_reports_a_wrong_page() {
    let note = fixtures("sources/note.md");
    let (code, message) =
        quotes::command(&note, "1", "Retrieval practice works better than rereading");
    assert_eq!(code, 1);
    assert!(message.contains("it is on page 2"), "{message}");
    assert_eq!(
        quotes::command(&note, "1", "Spaced practice beats massed practice").0,
        0
    );
}

#[derive(Deserialize)]
struct Credits {
    case: Vec<CreditCase>,
}

#[derive(Deserialize)]
struct CreditCase {
    message: String,
    credited: usize,
}

#[test]
fn r4_credit_lines_are_caught() {
    let cases: Credits = read(&fixtures("credits/cases.toml"));
    for case in cases.case {
        assert_eq!(
            credits::credited(&case.message).len(),
            case.credited,
            "{:?}",
            case.message
        );
    }
}

#[test]
fn r4_every_commit_is_free_of_credit_lines() {
    let root = root();
    if !root.join(".git").exists() {
        return;
    }
    let range = std::env::var("CERVELLO_COMMITS").unwrap_or_else(|_| "HEAD".to_string());
    let found = credits::check(&root, &range).expect("git log runs");
    assert!(found.is_empty(), "\n{}", found.join("\n"));
}
