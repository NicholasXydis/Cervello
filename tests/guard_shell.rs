use std::path::PathBuf;

use cervello_guard::shell;
use serde::Deserialize;

#[derive(Deserialize)]
struct Cases {
    case: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    name: String,
    command: String,
    #[serde(default)]
    expect: Option<Vec<Vec<String>>>,
    #[serde(default)]
    piped: Option<Vec<bool>>,
    #[serde(default)]
    writes: Option<Vec<bool>>,
    #[serde(default)]
    error: bool,
}

fn cases() -> Vec<Case> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir("tests/fixtures/guard/shell")
        .expect("the shell fixtures are readable")
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "toml"))
        .collect();
    paths.sort();
    assert!(!paths.is_empty(), "no shell fixture file");
    paths
        .iter()
        .flat_map(|path| {
            let text = std::fs::read_to_string(path).expect("a shell fixture is readable");
            toml::from_str::<Cases>(&text)
                .expect("a shell fixture parses")
                .case
        })
        .collect()
}

#[test]
fn g3_commands_are_split_and_unwrapped() {
    let mut failures = Vec::new();
    for case in cases() {
        let result = shell::split(&case.command);
        if case.error {
            if result.is_ok() {
                failures.push(format!("{}: parsed but should not", case.name));
            }
            continue;
        }
        let parts = match result {
            Ok(split) => split.parts,
            Err(error) => {
                failures.push(format!("{}: {error}", case.name));
                continue;
            }
        };
        let argv: Vec<Vec<String>> = parts.iter().map(|part| part.argv.clone()).collect();
        if Some(&argv) != case.expect.as_ref() {
            failures.push(format!("{}: got {argv:?}", case.name));
        }
        if let Some(piped) = &case.piped {
            let got: Vec<bool> = parts.iter().map(|part| part.piped).collect();
            if &got != piped {
                failures.push(format!("{}: piped {got:?}", case.name));
            }
        }
        if let Some(writes) = &case.writes {
            let got: Vec<bool> = parts.iter().map(|part| part.writes).collect();
            if &got != writes {
                failures.push(format!("{}: writes {got:?}", case.name));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_long_command_of_nested_exec_flags_is_read_quickly() {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/guard/slow/nested-exec.bin");
    let one = String::from_utf8(std::fs::read(path).unwrap()).unwrap();
    let text = [one.as_str(); 4].join(" ");
    let started = std::time::Instant::now();
    let _ = shell::split(&text);
    let _ = shell::split_nested(&text, 0);
    let took = started.elapsed();
    assert!(took < std::time::Duration::from_secs(2), "{took:?}");
}
