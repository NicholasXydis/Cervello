use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;

pub const KINDS: [&str; 7] = [
    "stack",
    "pack",
    "skill",
    "tool",
    "connector",
    "agent",
    "model",
];
pub const STATES: [&str; 2] = ["in", "first use"];
pub const RULE_LINES: usize = 60;
const TIERS: [&str; 4] = ["read", "draft", "ask", "never"];
pub const MANIFEST: &str = "stack.toml";

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub name: String,
    pub version: String,
    pub kind: String,
    pub state: String,
    #[serde(default)]
    pub detect: Vec<String>,
    #[serde(default)]
    pub paths: Vec<String>,
    #[serde(default)]
    pub check: Option<String>,
    #[serde(default)]
    pub overlaps: Vec<String>,
    #[serde(default)]
    pub rules: Option<String>,
    #[serde(default)]
    pub template: Option<String>,
    #[serde(default)]
    pub skills: Vec<String>,
    #[serde(default)]
    pub tools: Tools,
    #[serde(default)]
    pub editor: Editor,
    #[serde(default)]
    pub connectors: BTreeMap<String, Connector>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tools {
    #[serde(default)]
    pub mise: BTreeMap<String, String>,
    #[serde(default)]
    pub uv: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Editor {
    #[serde(default)]
    pub vscode: Vec<String>,
    #[serde(default)]
    pub language_server: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Connector {
    pub tier: String,
    #[serde(default)]
    pub per_project: bool,
}

#[derive(Debug, Clone)]
pub struct Module {
    pub manifest: Manifest,
    pub folder: PathBuf,
    pub from_preset: bool,
}

pub fn plain_name(text: &str) -> bool {
    (1..=40).contains(&text.len())
        && text.starts_with(|char: char| char.is_ascii_lowercase() || char.is_ascii_digit())
        && text
            .chars()
            .all(|char| char.is_ascii_lowercase() || char.is_ascii_digit() || char == '-')
}

fn plain_version(text: &str) -> bool {
    (1..=40).contains(&text.len())
        && text.starts_with(|char: char| char.is_ascii_digit())
        && text
            .chars()
            .all(|char| char.is_ascii_alphanumeric() || matches!(char, '.' | '+' | '-'))
}

fn plain_tool(text: &str) -> bool {
    (1..=80).contains(&text.len())
        && text.starts_with(|char: char| char.is_ascii_alphanumeric())
        && text.chars().all(|char| {
            char.is_ascii_lowercase()
                || char.is_ascii_digit()
                || matches!(char, '@' | '/' | '.' | '_' | ':' | '-')
        })
}

fn plain_pattern(text: &str) -> bool {
    (1..=200).contains(&text.len())
        && !text.starts_with(['/', '~'])
        && !text.split('/').any(|piece| piece == "..")
        && !text
            .chars()
            .any(|char| char.is_control() || matches!(char, '"' | '\\' | '\'' | '#'))
}

fn plain_line(text: &str) -> bool {
    (1..=300).contains(&text.len()) && !text.chars().any(char::is_control)
}

fn rule_problems(rules: &str, folder: &Path) -> Vec<String> {
    if !rules.ends_with(".md") || rules.contains(['/', '\\']) || rules.starts_with('.') {
        return vec![format!(
            "rules must name a Markdown file beside the manifest, not {rules}"
        )];
    }
    let Ok(text) = fs::read_to_string(folder.join(rules)) else {
        return vec![format!("the rule sheet {rules} is missing")];
    };
    let mut found = Vec::new();
    if text.lines().count() > RULE_LINES {
        found.push(format!(
            "the rule sheet {rules} has {} lines, the limit is {RULE_LINES}",
            text.lines().count()
        ));
    }
    if text.trim_start().starts_with("---") {
        found.push(format!(
            "the rule sheet {rules} has its own front matter, which Cervello writes from paths"
        ));
    }
    found
}

fn list_problems(manifest: &Manifest) -> Vec<String> {
    let mut found = Vec::new();
    for pattern in manifest.detect.iter().chain(&manifest.paths) {
        if !plain_pattern(pattern) {
            found.push(format!(
                "the pattern {pattern:?} is not a plain relative pattern"
            ));
        }
    }
    for name in manifest
        .overlaps
        .iter()
        .chain(&manifest.skills)
        .chain(&manifest.template)
    {
        if !plain_name(name) {
            found.push(format!("{name:?} is not a plain module name"));
        }
    }
    for (tool, pin) in manifest.tools.mise.iter().chain(&manifest.tools.uv) {
        if !plain_tool(tool) || !plain_version(pin) {
            found.push(format!(
                "the tool {tool} needs an exact version, not {pin:?}"
            ));
        }
    }
    for (name, connector) in &manifest.connectors {
        if !plain_name(name) || !TIERS.contains(&connector.tier.as_str()) {
            found.push(format!(
                "the connector {name} needs a tier of {}",
                TIERS.join(", ")
            ));
        }
    }
    found
}

pub fn problems(manifest: &Manifest, folder: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let named = folder
        .file_name()
        .map(|name| name.to_string_lossy().to_string());
    if !plain_name(&manifest.name) || named.as_deref() != Some(manifest.name.as_str()) {
        found.push(format!(
            "the name {:?} must be plain and match its folder",
            manifest.name
        ));
    }
    if !plain_version(&manifest.version) {
        found.push(format!("the version {:?} is not plain", manifest.version));
    }
    if !KINDS.contains(&manifest.kind.as_str()) {
        found.push(format!("the kind must be one of {}", KINDS.join(", ")));
    }
    if !STATES.contains(&manifest.state.as_str()) {
        found.push(format!("the state must be {}", STATES.join(" or ")));
    }
    if let Some(check) = &manifest.check
        && !plain_line(check)
    {
        found.push("the check must be one plain line".to_string());
    }
    if manifest.kind == "stack" {
        let missing = [
            (manifest.detect.is_empty(), "detect"),
            (manifest.paths.is_empty(), "paths"),
            (manifest.check.is_none(), "check"),
            (manifest.rules.is_none(), "rules"),
        ];
        for (_, field) in missing.iter().filter(|(gone, _)| *gone) {
            found.push(format!("a stack needs {field}"));
        }
    }
    if let Some(rules) = &manifest.rules {
        found.extend(rule_problems(rules, folder));
    }
    found.extend(list_problems(manifest));
    found
}

pub fn read(folder: &Path, from_preset: bool) -> Result<Module, String> {
    let path = folder.join(MANIFEST);
    let text = fs::read_to_string(&path)
        .map_err(|error| format!("{}:1 cannot be read, {error}", path.display()))?;
    let manifest: Manifest = toml::from_str(&text)
        .map_err(|error| format!("{}:1 is not a valid manifest, {error}", path.display()))?;
    let found = problems(&manifest, folder);
    if !found.is_empty() {
        return Err(format!("{}:1 {}", path.display(), found.join(". ")));
    }
    Ok(Module {
        manifest,
        folder: folder.to_path_buf(),
        from_preset,
    })
}

pub fn rule_sheet(module: &Module) -> Result<Option<String>, String> {
    let Some(rules) = &module.manifest.rules else {
        return Ok(None);
    };
    let path = module.folder.join(rules);
    fs::read_to_string(&path)
        .map(Some)
        .map_err(|error| format!("{}:1 cannot be read, {error}", path.display()))
}

pub use super::gather::{Gathered, available, gather};
