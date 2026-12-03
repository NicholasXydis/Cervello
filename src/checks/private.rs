use std::fs;
use std::path::{Path, PathBuf};

use cervello_core::models::Problem;

const SKIP: [&str; 9] = [
    "private",
    ".claude",
    ".git",
    ".live",
    "__pycache__",
    ".cache",
    "node_modules",
    ".venv",
    "target",
];
const FIELDS: [&str; 6] = ["name", "email", "phone", "address", "host", "path"];
const PLANTED: &str = "tests/fixtures/private/";
const SAFE_DOMAINS: [&str; 3] = ["example.com", "example.net", "example.org"];
const SAFE_ENDINGS: [&str; 4] = [".example", ".invalid", ".test", ".localhost"];

fn walk(root: &Path, relative: &str, found: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(root.join(relative)) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if SKIP.contains(&name.as_str()) {
            continue;
        }
        let path = if relative.is_empty() {
            name
        } else {
            format!("{relative}/{name}")
        };
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            walk(root, &path, found);
        } else {
            found.push(path);
        }
    }
}

fn collect(value: &toml::Value, found: &mut Vec<String>) {
    match value {
        toml::Value::Table(table) => {
            for (key, inner) in table {
                if let (true, Some(text)) = (FIELDS.contains(&key.as_str()), inner.as_str()) {
                    found.push(text.to_string());
                }
                collect(inner, found);
            }
        }
        toml::Value::Array(items) => items.iter().for_each(|item| collect(item, found)),
        _ => {}
    }
}

pub fn values(home: &Path, login: Option<String>, files: &[PathBuf]) -> Vec<String> {
    let mut found = vec![home.to_string_lossy().to_string()];
    found.extend(login);
    for file in files {
        if let Ok(table) =
            toml::from_str::<toml::Table>(&fs::read_to_string(file).unwrap_or_default())
        {
            collect(&toml::Value::Table(table), &mut found);
        }
    }
    found
        .into_iter()
        .map(|value| value.to_lowercase())
        .filter(|value| value.len() >= 4)
        .collect()
}

fn word(char: char) -> bool {
    char.is_ascii_alphanumeric() || "._%+-".contains(char)
}

fn emails(line: &str) -> Vec<String> {
    let chars: Vec<char> = line.chars().collect();
    let mut found = Vec::new();
    for (at, _) in chars.iter().enumerate().filter(|(_, char)| **char == '@') {
        let start = (0..at)
            .rev()
            .take_while(|&index| word(chars[index]))
            .last()
            .unwrap_or(at);
        let end = (at + 1..chars.len())
            .take_while(|&index| word(chars[index]))
            .last()
            .map_or(at + 1, |index| index + 1);
        if start == at || end <= at + 1 {
            continue;
        }
        let local: String = chars[start..at].iter().collect();
        let domain: String = chars[at + 1..end]
            .iter()
            .collect::<String>()
            .trim_end_matches('.')
            .to_lowercase();
        let after_scheme =
            start >= 3 && chars[start - 3..start].iter().collect::<String>() == "://";
        let safe = local == "noreply"
            || after_scheme
            || SAFE_DOMAINS.contains(&domain.as_str())
            || SAFE_ENDINGS.iter().any(|ending| domain.ends_with(ending));
        let ending = domain.rsplit('.').next().unwrap_or_default();
        let real = ending.len() >= 2 && ending.chars().all(|char| char.is_ascii_alphabetic());
        if !local.is_empty() && domain.contains('.') && real && !safe {
            found.push(format!("{local}@{domain}"));
        }
    }
    found
}

fn homes(line: &str) -> Vec<String> {
    ["/Users/", "/home/"]
        .iter()
        .flat_map(|prefix| line.match_indices(prefix).map(move |(at, _)| (at, *prefix)))
        .filter_map(|(at, prefix)| {
            let name: String = line[at + prefix.len()..]
                .chars()
                .take_while(|char| char.is_alphanumeric() || "._-".contains(*char))
                .collect();
            (!name.is_empty() && name != "example").then(|| format!("{prefix}{name}"))
        })
        .collect()
}

fn line_problems(relative: &str, number: usize, line: &str, values: &[String]) -> Vec<Problem> {
    let lower = line.to_lowercase();
    let mut found = Vec::new();
    if values.iter().any(|value| lower.contains(value.as_str())) {
        found.push(Problem::new(
            relative,
            number,
            "holds a personal value, move it to private/",
        ));
    }
    for path in homes(line) {
        found.push(Problem::new(
            relative,
            number,
            format!("holds the home folder {path}, use /Users/example"),
        ));
    }
    for email in emails(line) {
        found.push(Problem::new(
            relative,
            number,
            format!("holds the email address {email}, use example.com"),
        ));
    }
    found
}

pub fn check(root: &Path, values: &[String]) -> Vec<Problem> {
    let mut files = Vec::new();
    walk(root, "", &mut files);
    let mut found = Vec::new();
    for relative in files.iter().filter(|path| !path.starts_with(PLANTED)) {
        let text =
            String::from_utf8_lossy(&fs::read(root.join(relative)).unwrap_or_default()).to_string();
        for (index, line) in text.lines().enumerate() {
            if relative == "LICENSE" && line.to_lowercase().starts_with("copyright (c)") {
                continue;
            }
            found.extend(line_problems(relative, index + 1, line, values));
        }
    }
    found
}
