use super::lex::Word;
use super::wrappers::{Step, joined, skip_options, text_at, value_of};

const PACKAGE_VALUED: [&str; 8] = [
    "-p",
    "--package",
    "--from",
    "--registry",
    "--cache",
    "--userconfig",
    "--spec",
    "--pip-args",
];
const RUNNER_VALUED: [&str; 14] = [
    "--with",
    "--with-editable",
    "--with-requirements",
    "--python",
    "-p",
    "--project",
    "--directory",
    "--package",
    "--env-file",
    "--extra",
    "--group",
    "--index",
    "--default-index",
    "--workspace",
];

fn prefix_of(name: &str, full: &str, shortest: usize) -> bool {
    name.len() >= shortest && full.starts_with(name)
}

pub(super) fn powershell(words: &[Word], from: usize) -> Option<Step> {
    let mut index = from;
    while let Some(word) = words.get(index) {
        let text = word.text.to_lowercase();
        let name = text.trim_start_matches(['-', '/', '\u{2013}', '\u{2014}', '\u{2015}']);
        if name.len() == text.len() {
            return None;
        }
        if name == "c" || name == "cwa" || prefix_of(name, "commandwithargs", 3) {
            return Some(Step::Nested(joined(words, index + 1)));
        }
        if name == "e"
            || name == "ec"
            || prefix_of(name, "encodedcommand", 2)
            || prefix_of(name, "encodedarguments", 2)
        {
            return Some(Step::Refuse(
                "an encoded PowerShell command cannot be checked. Write the command plainly",
            ));
        }
        if name == "f" || prefix_of(name, "file", 2) {
            return None;
        }
        let plain = [
            "nologo",
            "noprofile",
            "noninteractive",
            "noexit",
            "interactive",
            "login",
            "mta",
            "sta",
        ];
        let valued = [
            "executionpolicy",
            "inputformat",
            "outputformat",
            "windowstyle",
            "version",
            "settingsfile",
            "configurationname",
            "custompipename",
        ];
        if matches!(name, "i" | "l" | "nol" | "nop" | "noni" | "noe")
            || plain.iter().any(|full| prefix_of(name, full, 3))
        {
            index += 1;
        } else if matches!(name, "ex" | "ep" | "if" | "of" | "o" | "w" | "v" | "config")
            || valued.iter().any(|full| prefix_of(name, full, 3))
        {
            index += 2;
        } else {
            return Some(Step::Refuse(
                "this PowerShell option cannot be checked. Use -Command with the command written plainly",
            ));
        }
    }
    None
}

pub(super) fn runner(head: &str, words: &[Word], index: usize) -> Option<Step> {
    let verb = text_at(words, index + 1);
    let rest = words.get(index + 2..).unwrap_or_default();
    let dashes = rest
        .iter()
        .position(|word| word.text == "--")
        .map(|at| index + 2 + at + 1);
    let flag = |names: &[&str]| {
        rest.iter()
            .position(|word| names.contains(&word.text.as_str()))
            .map(|at| index + 2 + at)
    };
    let call = || value_of(words, index + 2, &["-c", "--call", "--command"]);
    match (head, verb) {
        ("pnpm" | "npm" | "bundle" | "yarn", "exec") if call().is_some() => {
            call().map(Step::Nested)
        }
        ("uv" | "poetry" | "pipenv", "run") | ("pnpm" | "npm" | "bundle" | "yarn", "exec") => {
            Some(Step::At(dashes.unwrap_or_else(|| {
                skip_options(words, index + 2, &RUNNER_VALUED)
            })))
        }
        ("pnpm" | "yarn", "dlx") | ("bun", "x") | ("pipx", "run") => {
            package_runner(words, index + 2)
        }
        ("mise", "exec" | "x") => call().map(Step::Nested).or_else(|| dashes.map(Step::At)),
        ("direnv", "exec") => Some(Step::At(index + 3)),
        ("nix", "develop" | "shell") => flag(&["-c", "--command"]).map(|at| Step::At(at + 1)),
        ("nix-shell", _) => {
            let found = words
                .iter()
                .skip(index + 1)
                .position(|word| matches!(word.text.as_str(), "--run" | "--command"));
            found.map(|at| Step::Nested(text_at(words, index + 1 + at + 1).to_string()))
        }
        _ => None,
    }
}

pub(super) fn package_runner(words: &[Word], from: usize) -> Option<Step> {
    if let Some(script) = value_of(words, from, &["-c", "--call"]) {
        return Some(Step::Nested(script));
    }
    let valued: Vec<&str> = PACKAGE_VALUED
        .iter()
        .chain(RUNNER_VALUED.iter())
        .copied()
        .collect();
    Some(Step::At(skip_options(words, from, &valued)))
}
