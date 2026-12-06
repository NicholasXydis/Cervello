use super::lex::{Raw, Word};
use super::wrappers::{Step, wrapper};
use super::{ParseError, Part, basename, split_nested};

const RESERVED: [&str; 18] = [
    "{", "}", "!", "if", "then", "else", "elif", "fi", "do", "done", "while", "until", "for",
    "case", "esac", "select", "coproc", "function",
];
fn bare_brace(word: &Word) -> bool {
    !word.quoted && (word.text == "{" || word.text == "}")
}

fn segment(raw: &Raw, words: Vec<Word>) -> Raw {
    Raw {
        words,
        piped: raw.piped,
        pipeline: raw.pipeline,
        writes: raw.writes,
        redirected: raw.redirected,
        subs: Vec::new(),
        stdin: raw.stdin.clone(),
        inputs: raw.inputs.clone(),
    }
}

pub fn unwrap(raw: &Raw, depth: usize) -> Result<Vec<Part>, ParseError> {
    if !raw.words.iter().skip(1).any(bare_brace) {
        return unwrap_one(raw, depth);
    }
    let mut found = Vec::new();
    let mut current = Vec::new();
    for (at, word) in raw.words.iter().enumerate() {
        if at > 0 && bare_brace(word) {
            if !current.is_empty() {
                found.extend(unwrap_one(
                    &segment(raw, std::mem::take(&mut current)),
                    depth,
                )?);
            }
        } else {
            current.push(word.clone());
        }
    }
    if !current.is_empty() {
        found.extend(unwrap_one(&segment(raw, current), depth)?);
    }
    Ok(found)
}

fn unwrap_one(raw: &Raw, depth: usize) -> Result<Vec<Part>, ParseError> {
    let words = &raw.words;
    let mut index = 0;
    let mut wrapped = false;
    let mut assigns = false;
    let mut heads = Vec::new();
    let mut assigned = Vec::new();
    while let Some(word) = words.get(index) {
        if !word.quoted && is_assignment(&word.text) {
            assigns = true;
            assigned.push(word.text.clone());
            index += 1;
            continue;
        }
        if !word.quoted && RESERVED.contains(&word.text.as_str()) {
            match word.text.as_str() {
                "for" | "case" | "select" => return Ok(Vec::new()),
                "function" => index += 2,
                "coproc" if words.get(index + 2).is_some_and(|word| word.text == "{") => index += 2,
                _ => index += 1,
            }
            continue;
        }
        let head = basename(zsh_name(&word.text));
        match wrapper(&head, words, index, raw) {
            Some(Step::At(next)) => {
                heads.push(head);
                wrapped = true;
                index = next;
            }
            Some(Step::Nested(script)) => {
                heads.push(head);
                return nested(&script, depth, assigns, heads);
            }
            Some(Step::Refuse(reason)) => return Err(ParseError::new(reason)),
            None => break,
        }
    }
    if index >= words.len() && heads.is_empty() && !assigned.is_empty() {
        return Ok(vec![exported(assigned, depth)]);
    }
    let rest = &words[index.min(words.len())..];
    Ok(with_inputs(part(rest, depth, wrapped, assigns, heads), raw))
}

fn with_inputs(mut found: Vec<Part>, raw: &Raw) -> Vec<Part> {
    for one in &mut found {
        one.inputs.clone_from(&raw.inputs);
    }
    found
}

fn part(
    words: &[Word],
    depth: usize,
    wrapped: bool,
    assigns: bool,
    heads: Vec<String>,
) -> Vec<Part> {
    let Some(first) = words.first() else {
        return Vec::new();
    };
    vec![Part {
        argv: words
            .iter()
            .enumerate()
            .map(|(at, word)| {
                if at == 0 {
                    zsh_name(&word.text).to_string()
                } else {
                    word.text.clone()
                }
            })
            .collect(),
        dynamic_name: first.dynamic,
        dynamic_args: words.iter().skip(1).any(|word| word.dynamic),
        runtime: words.iter().map(|word| word.runtime).collect(),
        name_span: Some((first.start, first.end)),
        depth,
        wrapped,
        assigns,
        heads,
        ..Part::default()
    }]
}

fn nested(
    script: &str,
    depth: usize,
    assigns: bool,
    heads: Vec<String>,
) -> Result<Vec<Part>, ParseError> {
    let mut parts = split_nested(script, depth + 1)?;
    for part in &mut parts {
        part.wrapped = true;
        part.assigns |= assigns;
        let mut chain = heads.clone();
        chain.append(&mut part.heads);
        part.heads = chain;
    }
    Ok(parts)
}

fn is_assignment(text: &str) -> bool {
    let Some(equals) = text.find('=') else {
        return false;
    };
    let name = text[..equals].trim_end_matches('+');
    let name = name.split('[').next().unwrap_or(name);
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
        && chars.all(|char| char.is_ascii_alphanumeric() || char == '_')
}

fn zsh_name(text: &str) -> &str {
    match text.strip_prefix('=') {
        Some(rest) if rest.starts_with(|char: char| char.is_ascii_alphanumeric()) => rest,
        _ => text,
    }
}

fn exported(assigned: Vec<String>, depth: usize) -> Part {
    let mut argv = vec!["export".to_string()];
    argv.extend(assigned);
    Part {
        argv,
        depth,
        ..Part::default()
    }
}
