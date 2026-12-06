use super::lex::Word;
use super::wrappers::{Step, skip_options, text_at, value_of};

fn script_cluster(text: &str) -> bool {
    let letters: Vec<char> = text.chars().skip(1).collect();
    for (at, letter) in letters.iter().enumerate() {
        match letter {
            'c' => return true,
            't' => return at + 1 == letters.len(),
            'T' | 'I' | 'O' | 'B' | 'E' | 'm' | 'o' => return false,
            _ => {}
        }
    }
    false
}

pub(super) fn script(words: &[Word], after: usize) -> Step {
    if let Some(script) = value_of(words, after, &["-c", "--command"]) {
        return Step::Nested(script);
    }
    let clustered = words
        .iter()
        .skip(after)
        .take_while(|word| word.text.starts_with('-') && word.text != "--")
        .any(|word| {
            !word.text.starts_with("--") && word.text.len() > 2 && script_cluster(&word.text)
        });
    let unclear = clustered
        || words.iter().skip(after).any(|word| {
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
