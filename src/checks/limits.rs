use std::path::Path;

use cervello_core::models::Problem;

use super::{Limits, matches, python, rust, tree};

const CODE: [&str; 3] = [".py", ".sh", ".rs"];

fn file_limit(relative: &str, limits: &Limits) -> Option<usize> {
    if CODE.iter().any(|ending| relative.ends_with(ending)) || relative == "justfile" {
        return Some(limits.code_file);
    }
    if let Some(limit) = limits.files.get(relative) {
        return Some(*limit);
    }
    matches("rules/packs/*.md", relative).then_some(limits.pack)
}

pub fn check(root: &Path, limits: &Limits) -> Vec<Problem> {
    let mut found = Vec::new();
    for relative in tree::files(root) {
        let Some(text) = tree::read(root, &relative) else {
            continue;
        };
        let size = text.lines().count();
        if let Some(limit) = file_limit(&relative, limits)
            && size > limit
        {
            found.push(Problem::new(
                relative.clone(),
                1,
                format!("file has {size} lines, the limit is {limit}, split it by job"),
            ));
        }
        let functions = if relative.ends_with(".py") {
            python::functions(&text)
        } else if relative.ends_with(".rs") {
            rust::functions(&rust::scan(&text).code)
        } else {
            Vec::new()
        };
        for (name, line, size) in functions {
            if size > limits.function {
                found.push(Problem::new(
                    relative.clone(),
                    line,
                    format!(
                        "function {name} has {size} lines, the limit is {}, split it",
                        limits.function
                    ),
                ));
            }
        }
    }
    found
}
