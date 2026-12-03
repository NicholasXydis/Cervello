use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use cervello_core::models::Problem;

use super::{python, rust, stdlib, tree};

const RUST_RULES: [(&str, &[&str]); 3] = [
    ("crates/cervello-core/", &["cervello_guard", "cervello"]),
    ("crates/cervello-guard/", &["cervello"]),
    ("src/bin/cervello-guard.rs", &["cervello"]),
];

fn layer(parts: &[&str]) -> &'static str {
    match parts {
        ["cli.py"] => "cli",
        ["core", _, ..] => "core",
        _ => "feature",
    }
}

fn target_layer(name: &str) -> &'static str {
    match name.split('.').nth(1) {
        Some("cli") => "cli",
        Some("core") => "core",
        Some("guard") => "guard",
        _ => "feature",
    }
}

fn allowed(source: &str, target: &str) -> bool {
    match source {
        "core" => target == "core",
        _ => matches!(target, "core" | "feature"),
    }
}

fn absolute(import: &python::Import, module: &[&str]) -> Vec<String> {
    if import.level == 0 {
        return if import.module == "cervello" {
            import
                .names
                .iter()
                .map(|name| format!("cervello.{name}"))
                .collect()
        } else {
            vec![import.module.clone()]
        };
    }
    let package = &module[..module.len().saturating_sub(1)];
    let base = &package[..package.len().saturating_sub(import.level - 1)];
    let mut prefix: Vec<String> = base.iter().map(|part| part.to_string()).collect();
    if !import.module.is_empty() {
        prefix.push(import.module.clone());
        return vec![prefix.join(".")];
    }
    import
        .names
        .iter()
        .map(|name| format!("{}.{name}", prefix.join(".")))
        .collect()
}

fn judge(source: &str, name: &str) -> Option<String> {
    let top = name.split('.').next().unwrap_or_default();
    if top == "cervello" {
        let target = target_layer(name);
        return (!allowed(source, target))
            .then(|| format!("imports {name}, a {source} file may not import the {target} layer"));
    }
    let standard = stdlib::NAMES.split_whitespace().any(|known| known == top);
    (!standard).then(|| format!("imports {top}, the system uses only the standard library"))
}

fn python_checks(root: &Path) -> (Vec<Problem>, BTreeMap<String, BTreeSet<String>>) {
    let mut found = Vec::new();
    let mut edges = BTreeMap::new();
    for relative in tree::files(root) {
        let Some(inside) = relative
            .strip_prefix("src/cervello/")
            .filter(|path| path.ends_with(".py"))
        else {
            continue;
        };
        let parts: Vec<&str> = inside.split('/').collect();
        let source = layer(&parts);
        let stem = inside.trim_end_matches(".py");
        let module: Vec<&str> = std::iter::once("cervello").chain(stem.split('/')).collect();
        let text = tree::read(root, &relative).unwrap_or_default();
        for import in python::imports(&text) {
            for name in absolute(&import, &module) {
                if let Some(message) = judge(source, &name) {
                    found.push(Problem::new(relative.clone(), import.line, message));
                }
                if parts.len() == 1
                    && stem != "__init__"
                    && source == "feature"
                    && target_layer(&name) == "feature"
                    && name.starts_with("cervello.")
                {
                    let target = name.split('.').nth(1).unwrap_or_default().to_string();
                    edges
                        .entry(stem.to_string())
                        .or_insert_with(BTreeSet::new)
                        .insert(target);
                }
            }
        }
    }
    (found, edges)
}

fn visit(
    node: &str,
    trail: &mut Vec<String>,
    edges: &BTreeMap<String, BTreeSet<String>>,
    seen: &mut BTreeSet<String>,
    found: &mut Vec<Vec<String>>,
) {
    if let Some(at) = trail.iter().position(|item| item == node) {
        let mut loop_ = trail[at..].to_vec();
        loop_.push(node.to_string());
        found.push(loop_);
        return;
    }
    if !seen.insert(node.to_string()) {
        return;
    }
    trail.push(node.to_string());
    for next in edges.get(node).into_iter().flatten() {
        visit(next, trail, edges, seen, found);
    }
    trail.pop();
}

fn cycles(edges: &BTreeMap<String, BTreeSet<String>>) -> Vec<Problem> {
    let mut found = Vec::new();
    let mut seen = BTreeSet::new();
    for start in edges.keys() {
        visit(start, &mut Vec::new(), edges, &mut seen, &mut found);
    }
    found
        .into_iter()
        .map(|loop_| {
            Problem::new(
                format!("src/cervello/{}.py", loop_[0]),
                1,
                format!(
                    "import cycle {}, move shared code to core",
                    loop_.join(" then ")
                ),
            )
        })
        .collect()
}

const MODULE_RULES: [(&str, &[&str]); 1] = [("src/hooks/", &["crate::checks", "crate::install"])];

fn module_checks(root: &Path, relative: &str) -> Vec<Problem> {
    let Some((place, banned)) = MODULE_RULES
        .iter()
        .find(|(place, _)| relative.starts_with(place))
    else {
        return Vec::new();
    };
    let code: String = rust::scan(&tree::read(root, relative).unwrap_or_default())
        .code
        .into_iter()
        .collect();
    let mut found = Vec::new();
    for (index, line) in code.lines().enumerate() {
        for name in banned.iter().filter(|name| line.contains(**name)) {
            found.push(Problem::new(
                relative,
                index + 1,
                format!(
                    "uses {name}, which {place} may not use, hooks use only the core and the guard"
                ),
            ));
        }
    }
    found
}

fn rust_checks(root: &Path) -> Vec<Problem> {
    let mut found = Vec::new();
    for relative in tree::files(root)
        .into_iter()
        .filter(|path| path.ends_with(".rs"))
    {
        found.extend(module_checks(root, &relative));
        let Some((place, banned)) = RUST_RULES
            .iter()
            .find(|(place, _)| relative.starts_with(place))
        else {
            continue;
        };
        let code = rust::scan(&tree::read(root, &relative).unwrap_or_default()).code;
        for name in *banned {
            for line in rust::uses(&code, name) {
                found.push(Problem::new(
                    relative.clone(),
                    line,
                    format!("uses {name}, which {place} may not use, keep the direction core, guard, program"),
                ));
            }
        }
    }
    found
}

pub fn check(root: &Path) -> Vec<Problem> {
    let (mut found, edges) = python_checks(root);
    found.extend(cycles(&edges));
    found.extend(rust_checks(root));
    found
}
