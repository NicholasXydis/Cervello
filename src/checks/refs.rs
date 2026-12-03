use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use cervello_core::models::Problem;

use super::tree;

const DOCS: [(&str, &str); 2] = [("plan", "docs/PLAN.md"), ("catalog", "docs/CATALOG.md")];
const READERS: [(&str, &str); 4] = [
    ("docs/PLAN.md", "plan"),
    ("docs/CATALOG.md", "catalog"),
    ("AGENTS.md", ""),
    ("README.md", ""),
];
const OWNERS: [(&str, &str); 4] = [
    (" of `docs/PLAN.md`", "plan"),
    (" of `docs/CATALOG.md`", "catalog"),
    (" of the plan", "plan"),
    (" of the catalog", "catalog"),
];

fn headings(text: &str) -> BTreeSet<String> {
    text.lines()
        .filter_map(|line| {
            let rest = line.strip_prefix("## ")?;
            let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
            (!digits.is_empty() && rest[digits.len()..].starts_with(". ")).then_some(digits)
        })
        .collect()
}

fn numbers(text: &str) -> (Vec<String>, &str) {
    let mut found = Vec::new();
    let mut rest = text;
    loop {
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        if digits.is_empty() {
            break;
        }
        rest = &rest[digits.len()..];
        found.push(digits);
        let Some(next) = [", ", " and "].iter().find_map(|joint| {
            rest.strip_prefix(joint)
                .filter(|after| after.starts_with(|char: char| char.is_ascii_digit()))
        }) else {
            break;
        };
        rest = next;
    }
    (found, rest)
}

fn references<'a>(line: &'a str, own: &'a str) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut index = 0;
    while let Some(at) = line[index..].find("ection").map(|at| index + at) {
        index = at + 6;
        let Some(first) = line[..at]
            .chars()
            .last()
            .filter(|char| matches!(char, 'S' | 's'))
        else {
            continue;
        };
        let before = line[..at - first.len_utf8()].chars().last();
        if before.is_some_and(|char| char.is_alphanumeric() || char == '_') {
            continue;
        }
        let after = line[index..]
            .strip_prefix("s ")
            .or_else(|| line[index..].strip_prefix(' '));
        let Some(after) = after else { continue };
        let (listed, rest) = numbers(after);
        let kind = OWNERS
            .iter()
            .find(|(text, _)| rest.starts_with(text))
            .map_or(own, |(_, kind)| kind);
        if !kind.is_empty() {
            found.extend(listed.into_iter().map(|number| (kind.to_string(), number)));
        }
    }
    found
}

pub fn check(root: &Path) -> Vec<Problem> {
    let mut known: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    for (kind, relative) in DOCS {
        let Some(text) = tree::read(root, relative) else {
            return Vec::new();
        };
        known.insert(kind, headings(&text));
    }
    let mut found = Vec::new();
    for (relative, own) in READERS {
        let Some(text) = tree::read(root, relative) else {
            continue;
        };
        for (index, line) in text.lines().enumerate() {
            for (kind, number) in references(line, own) {
                if !known
                    .get(kind.as_str())
                    .is_some_and(|sections| sections.contains(&number))
                {
                    found.push(Problem::new(
                        relative,
                        index + 1,
                        format!("{kind} section {number} does not exist, fix the reference"),
                    ));
                }
            }
        }
    }
    found
}
