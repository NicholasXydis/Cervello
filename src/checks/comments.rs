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

pub fn check(root: &Path) -> Vec<Problem> {
    let mut found = Vec::new();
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
