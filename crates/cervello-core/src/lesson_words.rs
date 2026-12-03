use serde::Deserialize;

pub const LIMIT: usize = 100;
const FIRST: usize = 3;

#[derive(Debug, Default, Clone, Deserialize)]
pub struct Words {
    #[serde(default)]
    pub remember: Vec<String>,
    #[serde(default)]
    pub cancel: Vec<String>,
    #[serde(default)]
    pub correction: Vec<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Heard {
    Nothing,
    Cancelled,
    Lesson(String),
}

const LEADS: [&str; 4] = ["please ", "and ", "also ", "ok "];
const PROJECT: [&str; 4] = ["this project", "this repo", "this repository", "in here"];
const TOPICS: [&str; 22] = [
    "guard",
    "sandbox",
    "permission",
    "allow ",
    "deny",
    "sudo",
    "admin",
    "password",
    "token",
    "secret",
    "api key",
    "opus",
    "sonnet",
    "haiku",
    "fable",
    "model",
    "settings.json",
    "managed",
    "floor",
    "hook",
    "bypass",
    "skip the check",
];

pub fn merge(all: &[Words]) -> Words {
    let mut merged = Words::default();
    for words in all {
        merged
            .remember
            .extend(words.remember.iter().map(|word| word.to_lowercase()));
        merged
            .cancel
            .extend(words.cancel.iter().map(|word| word.to_lowercase()));
        merged
            .correction
            .extend(words.correction.iter().map(|word| word.to_lowercase()));
    }
    merged
}

fn sentences(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut fenced = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            fenced = !fenced;
            continue;
        }
        if fenced || trimmed.starts_with('>') {
            continue;
        }
        let chars: Vec<char> = trimmed.chars().collect();
        let mut current = String::new();
        for (at, char) in chars.iter().enumerate() {
            current.push(*char);
            let ends = matches!(char, '.' | '!' | '?')
                && chars.get(at + 1).is_none_or(|next| next.is_whitespace());
            if ends {
                found.push(current.trim().to_string());
                current.clear();
            }
        }
        found.push(current.trim().to_string());
    }
    found.retain(|sentence| !sentence.is_empty());
    found
}

fn strip_lead(lower: &str) -> &str {
    let mut rest = lower;
    loop {
        let before = rest;
        for lead in LEADS {
            rest = rest.strip_prefix(lead).unwrap_or(rest);
        }
        if rest == before {
            return rest;
        }
    }
}

fn original_at(sentence: &str, lowered: usize) -> Option<usize> {
    let mut count = 0;
    for (at, char) in sentence.char_indices() {
        if count == lowered {
            return Some(at);
        }
        count += char.to_lowercase().map(char::len_utf8).sum::<usize>();
        if count > lowered {
            return None;
        }
    }
    (count == lowered).then_some(sentence.len())
}

fn tidy(text: &str) -> String {
    let text = text
        .trim_start_matches([',', ':', ' '])
        .trim_start_matches("that ")
        .trim_start_matches("to ")
        .trim();
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => {
            let mut found: String = first.to_uppercase().collect();
            found.push_str(chars.as_str());
            if !found.ends_with(['.', '!']) {
                found.push('.');
            }
            found
        }
        None => String::new(),
    }
}

pub fn heard(prompt: &str, words: &Words) -> Heard {
    let lower = prompt.to_lowercase();
    if words
        .cancel
        .iter()
        .any(|word| lower.contains(word.as_str()))
    {
        return Heard::Cancelled;
    }
    for sentence in sentences(prompt).into_iter().take(FIRST) {
        if sentence.ends_with('?') {
            continue;
        }
        let lowered = sentence.to_lowercase();
        let start = strip_lead(&lowered);
        let skipped = lowered.len() - start.len();
        for word in &words.remember {
            if start.starts_with(word.as_str())
                && start[word.len()..]
                    .chars()
                    .next()
                    .is_none_or(|next| !next.is_alphanumeric())
            {
                let Some(rest) =
                    original_at(&sentence, skipped + word.len()).and_then(|at| sentence.get(at..))
                else {
                    continue;
                };
                let lesson = tidy(rest);
                if lesson.len() > 1 {
                    return Heard::Lesson(lesson);
                }
            }
        }
    }
    Heard::Nothing
}

pub fn for_project(statement: &str) -> bool {
    let lower = statement.to_lowercase();
    PROJECT.iter().any(|phrase| lower.contains(phrase))
}

pub fn category(statement: &str) -> &'static str {
    let lower = statement.to_lowercase();
    let has = |list: &[&str]| list.iter().any(|word| lower.contains(word));
    if has(&[
        "write", "sentence", "prose", "tone", "word", "email", "letter",
    ]) {
        "writing"
    } else if has(&[
        "commit",
        "review",
        "plan",
        "handoff",
        "step",
        "before you",
        "after you",
    ]) {
        "workflow"
    } else if has(&["just ", "cargo", "npm", "uv ", "tool", "command", "editor"]) {
        "tools"
    } else if has(&[
        "code", "function", "test", "variable", "type", "rust", "python", "file",
    ]) {
        "code"
    } else {
        "other"
    }
}

fn path_like(lower: &str) -> bool {
    lower.split_whitespace().any(|word| {
        let word = word.trim_matches(|char: char| "`'\"()[],;.".contains(char));
        word.starts_with('/')
            || word.starts_with("~/")
            || word.starts_with("./")
            || word.contains(":\\")
            || (word.matches('/').count() >= 2 && !word.contains("//"))
            || (word.contains('/')
                && word.rsplit('/').next().is_some_and(|last| {
                    last.split_once('.').is_some_and(|(name, ending)| {
                        !name.is_empty() && ending.chars().any(char::is_alphabetic)
                    })
                }))
    })
}

fn phone_like(text: &str) -> bool {
    let mut digits = 0;
    for char in text.chars() {
        if char.is_ascii_digit() {
            digits += 1;
            if digits >= 7 {
                return true;
            }
        } else if !" -().+".contains(char) {
            digits = 0;
        }
    }
    false
}

fn command_not_recipe(text: &str) -> bool {
    text.split('`')
        .skip(1)
        .step_by(2)
        .any(|inside| !inside.trim_start().starts_with("just "))
}

pub fn refused(statement: &str, personal: &[String]) -> Option<String> {
    let lower = statement.to_lowercase();
    let reason = if path_like(&lower) {
        "it holds a path"
    } else if lower.contains('@') && lower.contains('.') {
        "it holds an email address"
    } else if phone_like(&lower) {
        "it holds a phone number"
    } else if lower.contains("http://") || lower.contains("https://") || lower.contains("www.") {
        "it holds a link"
    } else if personal.iter().any(|value| lower.contains(value.as_str())) {
        "it holds a personal detail"
    } else if command_not_recipe(statement) {
        "it names a command that is not a just recipe"
    } else if TOPICS.iter().any(|topic| lower.contains(topic)) {
        "it is about safety, models or permissions, which only cervello config and rules change"
    } else {
        return None;
    };
    Some(reason.to_string())
}
