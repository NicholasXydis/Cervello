use super::input::{from_input, source, trap};
use super::known::{REFUSED, SHELL_VALUED, SHELLS, SIMPLE};
use super::lex::{Raw, Word};
use super::runners::{package_runner, powershell, runner};

pub(super) enum Step {
    At(usize),
    Nested(String),
    Refuse(&'static str),
}

pub(super) fn text_at(words: &[Word], index: usize) -> &str {
    words.get(index).map_or("", |word| word.text.as_str())
}

pub(super) fn skip_options(words: &[Word], from: usize, valued: &[&str]) -> usize {
    let mut index = from;
    while let Some(word) = words.get(index) {
        let text = word.text.as_str();
        if text == "--" {
            return index + 1;
        }
        if !(text.starts_with('-') && text.len() > 1) {
            return index;
        }
        index += if valued.contains(&text) { 2 } else { 1 };
    }
    index
}

fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

fn joined_quoted(words: &[Word], from: usize) -> String {
    words
        .get(from..)
        .unwrap_or_default()
        .iter()
        .map(|word| quoted(&word.text))
        .collect::<Vec<_>>()
        .join(" ")
}

pub(super) fn value_of(words: &[Word], from: usize, names: &[&str]) -> Option<String> {
    let mut index = from;
    while let Some(word) = words.get(index) {
        let text = word.text.as_str();
        if names.contains(&text) {
            return Some(text_at(words, index + 1).to_string());
        }
        if let Some(value) = names
            .iter()
            .filter(|name| name.starts_with("--"))
            .find_map(|name| text.strip_prefix(&format!("{name}=")))
        {
            return Some(value.to_string());
        }
        if !(text.starts_with('-') && text.len() > 1) || text == "--" {
            return None;
        }
        index += 1;
    }
    None
}

pub(super) fn joined(words: &[Word], from: usize) -> String {
    words
        .get(from..)
        .unwrap_or_default()
        .iter()
        .map(|word| word.text.as_str())
        .collect::<Vec<_>>()
        .join(" ")
}

fn command(words: &[Word], after: usize) -> Option<Step> {
    let option = text_at(words, after);
    if option.starts_with('-') && (option.contains('v') || option.contains('V')) {
        return None;
    }
    Some(Step::At(skip_options(words, after, &[])))
}

fn xcrun(words: &[Word], after: usize) -> Option<Step> {
    let start = skip_options(
        words,
        after,
        &["--sdk", "--toolchain", "-sdk", "-toolchain"],
    );
    let finds = words
        .get(after..start)
        .unwrap_or_default()
        .iter()
        .any(|word| matches!(word.text.as_str(), "-f" | "--find" | "-find"));
    (!finds).then_some(Step::At(start))
}

fn script(words: &[Word], after: usize) -> Step {
    if let Some(script) = value_of(words, after, &["-c", "--command"]) {
        return Step::Nested(script);
    }
    let unclear = words.iter().skip(after).any(|word| {
        matches!(word.text.as_str(), "-c" | "--command" | "-t")
            || word.text.starts_with("--command=")
    });
    if unclear {
        return Step::Refuse(
            "this program runs another command in a way the guard cannot check. Run the command directly",
        );
    }
    let file = skip_options(words, after, &["-T", "-I", "-O", "-B", "-E", "-m", "-o"]);
    Step::At(if text_at(words, file + 1) == "--" {
        file + 2
    } else {
        file + 1
    })
}

pub(super) fn wrapper(head: &str, words: &[Word], index: usize, raw: &Raw) -> Option<Step> {
    let after = index + 1;
    if let Some((_, valued, extra)) = SIMPLE.iter().find(|(name, _, _)| *name == head) {
        return Some(Step::At(skip_options(words, after, valued) + extra));
    }
    let only_options = words
        .iter()
        .skip(after)
        .all(|word| word.text.starts_with('-'));
    if REFUSED.contains(&head) && !only_options {
        return Some(Step::Refuse(
            "this program runs another command in a way the guard cannot check. Run the command directly",
        ));
    }
    match head {
        "env" => env(words, after),
        "command" => command(words, after),
        "busybox" => Some(Step::At(after)),
        "xcrun" => xcrun(words, after),
        "script" => Some(script(words, after)),
        "npx" | "bunx" | "pnpx" | "uvx" => package_runner(words, after),
        "watch" => Some(Step::Nested(joined(
            words,
            skip_options(words, after, &["-n", "--interval", "-q", "--equexit"]),
        ))),
        "eval" => Some(Step::Nested(joined(
            words,
            if text_at(words, after) == "--" {
                after + 1
            } else {
                after
            },
        ))),
        "trap" => trap(words, after),
        "emulate" => words
            .iter()
            .skip(after)
            .position(|word| word.text == "-c")
            .map(|at| Step::Nested(text_at(words, after + at + 1).to_string())),
        "source" | "." => source(words, after, raw),
        "flock" => flock(words, after),
        "pwsh" | "powershell" => powershell(words, after),
        _ if SHELLS.contains(&head) => shell(words, after, raw),
        _ => runner(head, words, index),
    }
}

fn env(words: &[Word], from: usize) -> Option<Step> {
    let mut index = from;
    while let Some(word) = words.get(index) {
        let text = word.text.as_str();
        if text == "-S" || text == "--split-string" {
            let script = format!("{} {}", text_at(words, index + 1), joined(words, index + 2));
            return Some(Step::Nested(script));
        }
        if let Some(value) = text
            .strip_prefix("--split-string=")
            .or_else(|| text.strip_prefix("-S"))
        {
            return Some(Step::Nested(format!(
                "{value} {}",
                joined(words, index + 1)
            )));
        }
        let folder = match text {
            "-C" | "--chdir" => Some(text_at(words, index + 1).to_string()),
            _ => text
                .strip_prefix("--chdir=")
                .or_else(|| text.strip_prefix("-C").filter(|rest| !rest.is_empty()))
                .map(str::to_string),
        };
        if let Some(folder) = folder {
            let skip = if matches!(text, "-C" | "--chdir") {
                2
            } else {
                1
            };
            return Some(Step::Nested(format!(
                "cd {} && env {}",
                quoted(&folder),
                joined_quoted(words, index + skip)
            )));
        }
        match text {
            "--" => return Some(Step::At(index + 1)),
            "-u" | "--unset" | "-P" => index += 2,
            "-" => index += 1,
            _ if text.starts_with('-') && text.len() > 1 => index += 1,
            _ if odd_assignment(text) => index += 1,
            _ => return Some(Step::At(index)),
        }
    }
    Some(Step::At(index))
}

fn flock(words: &[Word], from: usize) -> Option<Step> {
    let file = skip_options(
        words,
        from,
        &["-w", "--timeout", "-E", "--conflict-exit-code"],
    );
    if matches!(text_at(words, file + 1), "-c" | "--command") {
        return Some(Step::Nested(text_at(words, file + 2).to_string()));
    }
    if text_at(words, file)
        .chars()
        .all(|char| char.is_ascii_digit())
    {
        return None;
    }
    Some(Step::At(file + 1))
}

fn shell(words: &[Word], from: usize, raw: &Raw) -> Option<Step> {
    let mut index = from;
    let mut wants_script = false;
    let mut reads_stdin = false;
    while let Some(word) = words.get(index) {
        let text = word.text.as_str();
        if SHELL_VALUED.contains(&text) || matches!(text, "--rcfile" | "--init-file") {
            index += 2;
        } else if text == "--command" {
            return Some(Step::Nested(text_at(words, index + 1).to_string()));
        } else if let Some(script) = text.strip_prefix("--command=") {
            return Some(Step::Nested(script.to_string()));
        } else if text == "--" {
            index += 1;
            break;
        } else if text.starts_with("--") {
            index += 1;
        } else if (text.starts_with('-') || text.starts_with('+')) && text.len() > 1 {
            wants_script |= text[1..].contains('c');
            reads_stdin |= text[1..].contains('s');
            index += 1;
        } else {
            break;
        }
    }
    if wants_script {
        return match words.get(index) {
            Some(word) => Some(Step::Nested(word.text.clone())),
            None => Some(Step::Refuse(
                "this shell's commands come from input, which the guard cannot check. Run the commands directly",
            )),
        };
    }
    if let Some(step) = from_input(words.get(index), raw) {
        return Some(step);
    }
    if !raw.stdin.is_empty() && (index >= words.len() || reads_stdin) {
        return Some(Step::Nested(raw.stdin.join("\n")));
    }
    None
}

fn odd_assignment(text: &str) -> bool {
    text.split_once('=').is_some_and(|(name, _)| {
        name.is_empty()
            || !name
                .chars()
                .all(|char| char.is_ascii_alphanumeric() || char == '_')
    })
}
