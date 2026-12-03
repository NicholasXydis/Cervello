use std::fs;
use std::path::{Path, PathBuf};

use cervello::checks::private;
use serde::Deserialize;

fn root() -> PathBuf {
    std::env::current_dir().expect("a working folder")
}

fn read<T: for<'de> Deserialize<'de>>(path: &Path) -> T {
    toml::from_str(&fs::read_to_string(path).expect("readable")).expect("parses")
}

fn personal_files(home: &Path, root: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = ["profile.toml", "registry.toml", "machines.toml"]
        .iter()
        .map(|name| home.join(".cervello/private").join(name))
        .collect();
    files.extend(
        ["profile.toml", "registry.toml"]
            .iter()
            .map(|name| root.join("private").join(name)),
    );
    if let Ok(entries) = fs::read_dir(home.join(".cervello/preset")) {
        files.extend(entries.flatten().map(|entry| entry.path()));
    }
    files
}

#[test]
fn t1_16_no_repository_file_holds_personal_data() {
    let root = root();
    let home = PathBuf::from(
        std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .expect("a home folder"),
    );
    let login = std::env::var("GITHUB_ACTIONS")
        .is_err()
        .then(|| {
            std::env::var("USER")
                .or_else(|_| std::env::var("USERNAME"))
                .ok()
        })
        .flatten();
    let values = private::values(&home, login, &personal_files(&home, &root));
    let found: Vec<String> = private::check(&root, &values)
        .iter()
        .map(ToString::to_string)
        .collect();
    assert!(found.is_empty(), "\n{}", found.join("\n"));
}

#[derive(Deserialize)]
struct Planted {
    home: String,
    expect: Vec<String>,
    clean_lines: Vec<usize>,
}

#[test]
fn t1_16_planted_personal_data_is_caught() {
    let folder = root().join("tests/fixtures/private");
    let planted: Planted = read(&folder.join("cases.toml"));
    let values = private::values(
        Path::new(&planted.home),
        None,
        &[folder.join("profile.toml")],
    );
    let problems = private::check(&folder.join("planted"), &values);
    let found: Vec<String> = problems.iter().map(ToString::to_string).collect();
    for wanted in &planted.expect {
        assert!(
            found.iter().any(|line| line.starts_with(wanted.as_str())),
            "{wanted} not in {found:?}"
        );
    }
    assert!(
        !problems
            .iter()
            .any(|problem| planted.clean_lines.contains(&problem.line)),
        "{found:?}"
    );
}
