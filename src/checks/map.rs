use std::path::Path;

use cervello_core::models::Problem;

use super::{matches, tree};

const REQUIRED: [&str; 9] = [
    "src/cervello/*.py",
    "policy/*",
    "rules/*.md",
    "agents/*",
    "skills/*/SKILL.md",
    "starter/*",
    "src/*.rs",
    "crates/*.rs",
    "crates/*/Cargo.toml",
];

fn required(root: &Path) -> Vec<String> {
    let mut wanted = tree::folders(root);
    for relative in tree::files(root) {
        let top_level = !relative.contains('/') && relative != "MAP.md";
        let listed = REQUIRED.iter().any(|pattern| matches(pattern, &relative));
        if (top_level || listed) && !relative.ends_with("__init__.py") {
            wanted.push(relative);
        }
    }
    wanted
}

fn listed(text: &str) -> Vec<(String, usize)> {
    text.lines()
        .enumerate()
        .filter_map(|(index, line)| {
            let rest = line.strip_prefix("- `")?;
            let (path, _) = rest.split_once('`')?;
            Some((path.to_string(), index + 1))
        })
        .collect()
}

pub fn check(root: &Path) -> Vec<Problem> {
    let Some(text) = tree::read(root, "MAP.md") else {
        return Vec::new();
    };
    let listed = listed(&text);
    let mut found: Vec<Problem> = listed
        .iter()
        .filter(|(path, _)| !root.join(path).exists())
        .map(|(path, line)| {
            Problem::new(
                "MAP.md",
                *line,
                format!("lists {path} which does not exist, remove the line"),
            )
        })
        .collect();
    found.extend(
        required(root)
            .into_iter()
            .filter(|path| !listed.iter().any(|(item, _)| item == path))
            .map(|path| Problem::new(path, 1, "missing from MAP.md, add a line for it")),
    );
    found
}
