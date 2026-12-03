use std::fs;
use std::path::Path;

const SWAPS: [(char, &str); 17] = [
    ('\u{2018}', "'"),
    ('\u{2019}', "'"),
    ('\u{201c}', "\""),
    ('\u{201d}', "\""),
    ('\u{2013}', "-"),
    ('\u{2014}', "-"),
    ('\u{2026}', "..."),
    ('\u{fb00}', "ff"),
    ('\u{fb01}', "fi"),
    ('\u{fb02}', "fl"),
    ('\u{fb03}', "ffi"),
    ('\u{fb04}', "ffl"),
    ('\u{fb05}', "st"),
    ('\u{fb06}', "st"),
    ('\u{00a0}', " "),
    ('\u{202f}', " "),
    ('\u{00ad}', ""),
];

pub fn pages(text: &str) -> Vec<(u32, String)> {
    let mut found: Vec<(u32, String)> = Vec::new();
    for line in text.lines() {
        let number = line
            .strip_prefix("## Page ")
            .and_then(|rest| rest.trim_end().parse::<u32>().ok());
        match (number, found.last_mut()) {
            (Some(number), _) => found.push((number, String::new())),
            (None, Some((_, body))) => {
                body.push_str(line);
                body.push('\n');
            }
            (None, None) => {}
        }
    }
    found
}

fn wide(char: char) -> char {
    match char as u32 {
        0xff01..=0xff5e => char::from_u32(char as u32 - 0xfee0).unwrap_or(char),
        0x3000 | 0x2000..=0x200a => ' ',
        _ => char,
    }
}

pub fn normalize(text: &str) -> String {
    let mut swapped = String::new();
    for char in text.chars().map(wide) {
        match SWAPS.iter().find(|(from, _)| *from == char) {
            Some((_, to)) => swapped.push_str(to),
            None => swapped.push(char),
        }
    }
    let chars: Vec<char> = swapped.chars().collect();
    let mut joined = String::new();
    let mut at = 0;
    while at < chars.len() {
        if chars[at] == '-' && at > 0 && chars[at - 1].is_alphanumeric() {
            let rest = &chars[at + 1..];
            let gap = rest.iter().take_while(|char| char.is_whitespace()).count();
            let breaks = rest[..gap].contains(&'\n');
            if breaks && rest.get(gap).is_some_and(|char| char.is_alphanumeric()) {
                at += gap + 1;
                continue;
            }
        }
        joined.push(chars[at]);
        at += 1;
    }
    joined
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

pub fn find(text: &str, quote: &str, page: u32) -> bool {
    let wanted = normalize(quote);
    !wanted.is_empty()
        && pages(text)
            .iter()
            .any(|(number, body)| *number == page && normalize(body).contains(&wanted))
}

pub fn locate(text: &str, quote: &str) -> Vec<u32> {
    let wanted = normalize(quote);
    if wanted.is_empty() {
        return Vec::new();
    }
    pages(text)
        .into_iter()
        .filter(|(_, body)| normalize(body).contains(&wanted))
        .map(|(number, _)| number)
        .collect()
}

pub fn command(note: &Path, page: &str, quote: &str) -> (u8, String) {
    let Ok(page) = page.parse::<u32>() else {
        return (
            2,
            "usage cervello check quote NOTE PAGE QUOTE, with PAGE a page number".to_string(),
        );
    };
    let Ok(text) = fs::read_to_string(note) else {
        return (
            2,
            format!("{}:1 cannot be read, check the path", note.display()),
        );
    };
    if normalize(quote).is_empty() {
        return (
            1,
            format!(
                "{}:1 the quote is empty, give the words you cite",
                note.display()
            ),
        );
    }
    if find(&text, quote, page) {
        return (0, String::new());
    }
    let elsewhere = locate(&text, quote);
    let place = if elsewhere.is_empty() {
        "it is nowhere in the stored text".to_string()
    } else {
        let listed: Vec<String> = elsewhere.iter().map(ToString::to_string).collect();
        format!("it is on page {}", listed.join(", "))
    };
    (
        1,
        format!(
            "{}:1 the quote is not on page {page}, {place}. Fix the citation or drop the quote",
            note.display()
        ),
    )
}
