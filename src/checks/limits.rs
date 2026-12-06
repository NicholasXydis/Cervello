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

fn other_files(root: &Path, limits: &Limits) -> Vec<Problem> {
    tree::every_file(root)
        .into_iter()
        .filter(|relative| {
            !relative.ends_with(".md")
                && !relative.ends_with("Cargo.lock")
                && file_limit(relative, limits).is_none()
        })
        .filter_map(|relative| {
            let size = tree::read(root, &relative)?.lines().count();
            (size > limits.other_file).then(|| {
                Problem::new(
                    relative.clone(),
                    1,
                    format!(
                        "file has {size} lines, the limit is {}, split it by job",
                        limits.other_file
                    ),
                )
            })
        })
        .collect()
}

pub fn check(root: &Path, limits: &Limits) -> Vec<Problem> {
    let mut found = other_files(root, limits);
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
