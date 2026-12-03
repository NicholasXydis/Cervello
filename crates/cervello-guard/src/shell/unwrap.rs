use super::lex::{Raw, Word};
use super::wrappers::{Step, wrapper};
use super::{ParseError, Part, basename, split_nested};

const RESERVED: [&str; 18] = [
    "{", "}", "!", "if", "then", "else", "elif", "fi", "do", "done", "while", "until", "for",
    "case", "esac", "select", "coproc", "function",
];
pub fn unwrap(raw: &Raw, depth: usize) -> Result<Vec<Part>, ParseError> {
    let words = &raw.words;
    let mut index = 0;
    let mut wrapped = false;
    let mut assigns = false;
    let mut heads = Vec::new();
    while let Some(word) = words.get(index) {
        if !word.quoted && is_assignment(&word.text) {
            assigns = true;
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
        let head = basename(&word.text);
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
    Ok(part(
        &words[index.min(words.len())..],
        depth,
        wrapped,
        assigns,
        heads,
    ))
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
        argv: words.iter().map(|word| word.text.clone()).collect(),
        dynamic_name: first.dynamic,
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
