use std::path::Path;

use cervello_core::models::Problem;

use super::{python, rust, tree};

const COMMENT: &str = "comment, remove it and keep facts in docs";

fn shell(text: &str) -> Vec<usize> {
    text.lines()
        .enumerate()
        .filter(|(index, line)| {
            line.trim_start().starts_with('#') && !(*index == 0 && line.starts_with("#!"))
        })
        .map(|(index, _)| index + 1)
        .collect()
}

const SETTINGS: [&str; 5] = [".toml", ".yml", ".yaml", ".gitignore", ".gitattributes"];

fn settings(text: &str) -> Vec<usize> {
    let mut inside = None;
    let mut found = Vec::new();
    for (index, line) in text.lines().enumerate() {
        if inside.is_none() && line.trim_start().starts_with('#') {
            found.push(index + 1);
            continue;
        }
        for quote in ["\"\"\"", "'''"] {
            for _ in 0..line.matches(quote).count() {
                inside = match inside {
                    None => Some(quote),
                    Some(open) if open == quote => None,
                    other => other,
                };
            }
        }
    }
    found
}

fn settings_comments(root: &Path) -> Vec<Problem> {
    tree::every_file(root)
        .into_iter()
        .filter(|relative| SETTINGS.iter().any(|ending| relative.ends_with(ending)))
        .filter_map(|relative| {
            let text = tree::read(root, &relative)?;
            Some(
                settings(&text)
                    .into_iter()
                    .map(|line| Problem::new(relative.clone(), line, COMMENT))
                    .collect::<Vec<_>>(),
            )
        })
        .flatten()
        .collect()
}

pub fn check(root: &Path) -> Vec<Problem> {
    let mut found = settings_comments(root);
    for relative in tree::files(root) {
        let Some(text) = tree::read(root, &relative) else {
            continue;
        };
        let lines: Vec<(usize, &str)> = if relative.ends_with(".py") {
            python::comments(&text)
        } else if relative.ends_with(".sh") || relative == "justfile" {
            shell(&text)
                .into_iter()
                .map(|line| (line, COMMENT))
                .collect()
        } else if relative.ends_with(".rs") {
            rust::scan(&text)
                .comments
                .into_iter()
                .map(|line| (line, COMMENT))
                .collect()
        } else {
            Vec::new()
        };
        found.extend(
            lines
                .into_iter()
                .map(|(line, message)| Problem::new(relative.clone(), line, message)),
        );
    }
    found
}
