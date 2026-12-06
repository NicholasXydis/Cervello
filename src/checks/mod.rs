mod comments;
pub mod credits;
mod imports;
mod limits;
pub mod live;
pub mod live_cases;
mod map;
pub mod private;
mod python;
pub mod quotes;
pub mod refs;
mod rust;
pub mod status;
mod stdlib;
pub mod style;
mod tree;

use std::collections::BTreeMap;
use std::path::Path;

use cervello_core::models::Problem;
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct Limits {
    pub code_file: usize,
    pub other_file: usize,
    pub function: usize,
    pub pack: usize,
    #[serde(default)]
    pub files: BTreeMap<String, usize>,
}

#[derive(Deserialize)]
struct LimitsFile {
    lines: Limits,
}

impl Limits {
    pub fn load(root: &Path) -> Result<Limits, String> {
        cervello_core::files::read_toml::<LimitsFile>(&root.join("policy").join("limits.toml"))
            .map(|file| file.lines)
            .map_err(|error| error.to_string())
    }
}

pub fn by_name(name: &str, root: &Path, limits: &Limits) -> Vec<Problem> {
    match name {
        "imports" => imports::check(root),
        "limits" => limits::check(root, limits),
        "map" => map::check(root),
        "comments" => comments::check(root),
        _ => vec![Problem::new(name, 1, "is not a check")],
    }
}

pub fn run(root: &Path, limits: &Limits) -> Vec<Problem> {
    let mut found = Vec::new();
    for name in ["imports", "limits", "map", "comments"] {
        found.extend(by_name(name, root, limits));
    }
    found.extend(style::check(root));
    found.extend(refs::check(root));
    found
}

pub fn matches(pattern: &str, text: &str) -> bool {
    let pattern: Vec<char> = pattern.chars().collect();
    let text: Vec<char> = text.chars().collect();
    walk(&pattern, &text)
}

fn walk(pattern: &[char], text: &[char]) -> bool {
    match pattern.first() {
        None => text.is_empty(),
        Some('*') => (0..=text.len()).any(|skip| walk(&pattern[1..], &text[skip..])),
        Some('?') => !text.is_empty() && walk(&pattern[1..], &text[1..]),
        Some(first) => text.first() == Some(first) && walk(&pattern[1..], &text[1..]),
    }
}
