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
    let path = PathBuf::from("tests/fixtures/guard/shell.toml");
    let text = std::fs::read_to_string(&path).expect("shell.toml is readable");
    toml::from_str::<Cases>(&text)
        .expect("shell.toml parses")
        .case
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
