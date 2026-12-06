use std::path::Path;

use cervello_core::models::Problem;

use super::{matches, tree};

const WRITTEN: [&str; 6] = [
    "docs/*.md",
    "rules/*.md",
    "stacks/*/rules.md",
    "agents/*.md",
    "skills/*/SKILL.md",
    "MAP.md",
];
const OWNER_TEXT: [&str; 1] = ["docs/PLAN.md"];

fn without_inline(line: &str) -> String {
    let mut kept = String::new();
    let mut rest = line;
    while let Some(char) = rest.chars().next() {
        if char == '`'
            && let Some(end) = rest[1..].find('`')
        {
            rest = &rest[end + 2..];
        } else if rest.starts_with("](")
            && let Some(end) = rest.find(')')
        {
            rest = &rest[end + 1..];
        } else if rest.starts_with("http://") || rest.starts_with("https://") {
            rest = rest.trim_start_matches(|char: char| !char.is_whitespace());
        } else {
            kept.push(char);
            rest = &rest[char.len_utf8()..];
        }
    }
    kept
}

fn without_marker(line: &str) -> &str {
    let text = line.trim_start();
    let rest = if let Some(rest) = text.strip_prefix("- ").or_else(|| text.strip_prefix("* ")) {
        rest
    } else {
        let digits = text.trim_start_matches(|char: char| char.is_ascii_digit());
        match digits.strip_prefix(". ") {
            Some(rest) if digits.len() < text.len() => rest,
            _ => return line,
        }
    };
    rest.trim_start()
}

fn separator(line: &str) -> bool {
    let text = line
        .trim_start()
        .trim_start_matches('|')
        .trim_start()
        .trim_start_matches(':');
    text.starts_with("---")
}

fn prose(text: &str) -> Vec<(usize, String)> {
    let lines: Vec<&str> = text.lines().collect();
    let mut start = 0;
    if lines.first().is_some_and(|line| line.trim() == "---") {
        start = (1..lines.len())
            .find(|&at| lines[at].trim() == "---")
            .map_or(0, |at| at + 1);
    }
    let mut fenced = false;
    let mut found = Vec::new();
    for (index, line) in lines.iter().enumerate().skip(start) {
        if line.trim().starts_with("```") {
            fenced = !fenced;
        } else if !fenced && !separator(line) {
            found.push((index + 1, without_marker(&without_inline(line)).to_string()));
        }
    }
    found
}

fn spaced_dash(line: &str) -> bool {
    let chars: Vec<char> = line.chars().collect();
    chars.windows(5).any(|run| {
        !run[0].is_whitespace()
            && run[1].is_whitespace()
            && run[2] == '-'
            && run[3].is_whitespace()
            && !run[4].is_whitespace()
    })
}

pub fn check_file(root: &Path, relative: &str) -> Vec<Problem> {
    let mut found = Vec::new();
    for (number, line) in prose(&tree::read(root, relative).unwrap_or_default()) {
        let rules = [
            (
                line.contains(['\u{2014}', '\u{2013}']),
                "em or en dash, rewrite the sentence",
            ),
            (line.contains(';'), "semicolon, split the sentence"),
            (line.contains(':'), "colon, rewrite the sentence without it"),
            (
                spaced_dash(&line),
                "dash used as punctuation, rewrite the sentence",
            ),
        ];
        for (broken, message) in rules {
            if broken {
                found.push(Problem::new(relative, number, message));
            }
        }
    }
    found
}

pub fn check(root: &Path) -> Vec<Problem> {
    tree::files(root)
        .into_iter()
        .filter(|relative| WRITTEN.iter().any(|pattern| matches(pattern, relative)))
        .filter(|relative| !OWNER_TEXT.contains(&relative.as_str()))
        .flat_map(|relative| check_file(root, &relative))
        .collect()
}
