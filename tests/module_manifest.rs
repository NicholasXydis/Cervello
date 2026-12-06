mod module_support;

use std::fs;
use std::path::{Path, PathBuf};

use cervello::modules::{detect, manifest};
use module_support::GOOD;

#[test]
fn every_shipped_stack_is_valid_and_short() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let found = manifest::available(&root, &root.join("no-preset")).unwrap();
    let names: Vec<&str> = found
        .iter()
        .map(|module| module.manifest.name.as_str())
        .collect();
    assert_eq!(names, ["python", "rust", "shell", "typescript"]);
    for module in &found {
        let sheet = manifest::rule_sheet(module).unwrap().unwrap();
        assert!(sheet.lines().count() <= manifest::RULE_LINES);
        assert!(!module.manifest.tools.mise.is_empty());
    }
}

fn problems_of(manifest_text: &str, rules: Option<&str>) -> String {
    let folder = tempfile::tempdir().unwrap();
    let module = folder.path().join("demo");
    fs::create_dir_all(&module).unwrap();
    fs::write(module.join("stack.toml"), manifest_text).unwrap();
    if let Some(text) = rules {
        fs::write(module.join("rules.md"), text).unwrap();
    }
    manifest::read(&module, false)
        .map(|_| String::new())
        .unwrap_or_else(|error| error)
}

fn refused(cases: &[(String, &str)]) {
    assert_eq!(problems_of(GOOD, Some("# Demo\n")), "");
    for (text, expected) in cases {
        let found = problems_of(text, Some("# Demo\n"));
        assert!(found.contains(expected), "{expected} not in {found}");
    }
}

#[test]
fn a_manifest_is_refused_for_bad_fields() {
    refused(&[
        (format!("{GOOD}colour = \"red\"\n"), "unknown field"),
        (
            GOOD.replace("kind = \"stack\"", "kind = \"thing\""),
            "the kind must be",
        ),
        (
            GOOD.replace("state = \"in\"", "state = \"maybe\""),
            "the state must be",
        ),
        (
            GOOD.replace("name = \"demo\"", "name = \"other\""),
            "match its folder",
        ),
        (
            GOOD.replace("name = \"demo\"", "name = \"De mo\""),
            "must be plain",
        ),
        (
            GOOD.replace("detect = [\"demo.toml\"]\n", ""),
            "a stack needs detect",
        ),
        (
            GOOD.replace("rules = \"rules.md\"", "rules = \"../rules.md\""),
            "Markdown file beside",
        ),
        (
            format!("{GOOD}\n[connectors.demo]\ntier = \"always\"\n"),
            "needs a tier",
        ),
    ]);
}

#[test]
fn a_manifest_is_refused_for_bad_values() {
    refused(&[
        (
            format!("{GOOD}\n[tools.mise]\ndemo = \"version pinned when built\"\n"),
            "needs an exact version",
        ),
        (
            format!("{GOOD}\n[tools.mise]\ndemo = \"latest\"\n"),
            "needs an exact version",
        ),
        (
            GOOD.replace("**/*.demo", "**/*.d\\\"emo"),
            "not a plain relative pattern",
        ),
        (
            GOOD.replace("**/*.demo", "../*.demo"),
            "not a plain relative pattern",
        ),
        (
            GOOD.replace("**/*.demo", "/etc/*.demo"),
            "not a plain relative pattern",
        ),
        (
            GOOD.replace("**/*.demo", "~/x"),
            "not a plain relative pattern",
        ),
        (GOOD.replace("demo check", "demo\\ncheck"), "one plain line"),
    ]);
}

#[test]
fn a_rule_sheet_is_refused_when_long_framed_or_missing() {
    let long = "- a rule\n".repeat(manifest::RULE_LINES + 1);
    assert!(problems_of(GOOD, Some(&long)).contains("the limit is 60"));
    assert!(problems_of(GOOD, Some("---\npaths: x\n---\n")).contains("front matter"));
    assert!(problems_of(GOOD, None).contains("is missing"));
}

#[test]
fn stacks_are_found_from_a_folders_files_and_skip_build_output() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let all = manifest::available(&root, &root.join("no-preset")).unwrap();
    let folder = tempfile::tempdir().unwrap();
    let names = |path: &Path| {
        detect::found(path, &all)
            .iter()
            .map(|module| module.manifest.name.clone())
            .collect::<Vec<_>>()
    };
    assert!(names(folder.path()).is_empty());
    fs::create_dir_all(folder.path().join("node_modules/pkg")).unwrap();
    fs::write(folder.path().join("node_modules/pkg/package.json"), "{}").unwrap();
    fs::write(folder.path().join("node_modules/pkg/run.sh"), "").unwrap();
    assert!(names(folder.path()).is_empty());
    fs::write(folder.path().join("Cargo.toml"), "").unwrap();
    fs::create_dir_all(folder.path().join("scripts")).unwrap();
    fs::write(folder.path().join("scripts/build.sh"), "").unwrap();
    assert_eq!(names(folder.path()), ["rust", "shell"]);
    let deep = folder.path().join("a/b/c/d");
    fs::create_dir_all(&deep).unwrap();
    fs::write(deep.join("pyproject.toml"), "").unwrap();
    assert_eq!(names(folder.path()), ["rust", "shell"]);
}
