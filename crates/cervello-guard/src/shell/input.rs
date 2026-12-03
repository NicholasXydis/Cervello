use super::lex::{Raw, Word};
use super::wrappers::{Step, skip_options, text_at};

pub(super) fn trap(words: &[Word], from: usize) -> Option<Step> {
    let index = skip_options(words, from, &[]);
    let code = text_at(words, index);
    if code.is_empty() || code == "-" || words.len() <= index + 1 {
        return None;
    }
    if words.get(index).is_some_and(|word| word.dynamic) {
        return Some(Step::Refuse(
            "a trap whose code is built at run time cannot be checked. Write the commands plainly",
        ));
    }
    Some(Step::Nested(code.to_string()))
}

const STDIN_FILES: [&str; 4] = ["-", "/dev/stdin", "/dev/fd/0", "/proc/self/fd/0"];

pub(super) fn from_input(word: Option<&Word>, raw: &Raw) -> Option<Step> {
    let word = word?;
    if word.dynamic || !STDIN_FILES.contains(&word.text.as_str()) {
        return None;
    }
    if !raw.stdin.is_empty() {
        return Some(Step::Nested(raw.stdin.join("\n")));
    }
    if raw.piped {
        return None;
    }
    Some(Step::Refuse(
        "this shell reads its commands from input, which the guard cannot check. Run the commands directly",
    ))
}

pub(super) fn source(words: &[Word], from: usize, raw: &Raw) -> Option<Step> {
    let index = skip_options(words, from, &[]);
    from_input(words.get(index), raw)
}
