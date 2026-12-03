use std::fs;
use std::path::Path;

use super::generate::quoted;
use super::protected::TOP;

pub fn apply_script(tree: &Path, managed: &Path, owner: Option<&str>) -> String {
    let path = |path: &Path| quoted(&path.to_string_lossy());
    let (target, new, old) = (
        path(&managed.join("cervello")),
        path(&managed.join("cervello.new")),
        path(&managed.join("cervello.prev")),
    );
    let mut steps = vec![
        "set -e".to_string(),
        format!("mkdir -p {}", path(managed)),
        format!("rm -rf {new}"),
    ];
    steps.extend(snapshot(tree, managed));
    steps.extend([
        format!("cp -R {} {new}", path(&tree.join("cervello"))),
        format!("if [ -d {target} ]; then rm -rf {old}; mv {target} {old}; fi"),
        format!("mv {new} {target}"),
    ]);
    for name in TOP {
        let destination = path(&managed.join(name));
        steps.push(format!(
            "if [ -f {destination} ]; then cp {destination} {destination}.prev; fi"
        ));
        steps.push(format!("cp {} {destination}", path(&tree.join(name))));
    }
    if let Some(owner) = owner {
        let tops: Vec<String> = TOP.iter().map(|name| path(&managed.join(name))).collect();
        steps.push(format!("chown -R {owner} {target} {}", tops.join(" ")));
        steps.push(format!("chmod -R go-w {target}"));
    }
    steps.join("\n")
}

pub fn rollback_script(managed: &Path) -> String {
    let path = |path: &Path| quoted(&path.to_string_lossy());
    let (target, old, broken) = (
        path(&managed.join("cervello")),
        path(&managed.join("cervello.prev")),
        path(&managed.join("cervello.broken")),
    );
    let mut steps = vec![
        "set -e".to_string(),
        format!("[ -d {old} ]"),
        format!("rm -rf {broken}"),
        format!("mv {target} {broken}"),
        format!("mv {old} {target}"),
        format!("mv {broken} {old}"),
    ];
    for name in TOP {
        let current = path(&managed.join(name));
        let previous = path(&managed.join(format!("{name}.prev")));
        let swap = path(&managed.join(format!("{name}.swap")));
        steps.push(format!("if [ -f {previous} ]; then cp {current} {swap}; mv {previous} {current}; mv {swap} {previous}; fi"));
    }
    steps.join("\n")
}

pub fn undo_script(managed: &Path, release: &str) -> String {
    let path = |path: &Path| quoted(&path.to_string_lossy());
    let undo = path(&managed.join("cervello.undo"));
    let mut steps = vec![
        "set -e".to_string(),
        format!("[ -d {undo} ] || exit 0"),
        format!(
            "[ \"$(cat {undo}/for 2>/dev/null)\" = {} ] || exit 0",
            quoted(release)
        ),
    ];
    for name in ["cervello", "cervello.prev"] {
        let target = path(&managed.join(name));
        steps.push(format!("rm -rf {target}"));
        steps.push(format!(
            "if [ -d {undo}/{name} ]; then mv {undo}/{name} {target}; fi"
        ));
    }
    for name in TOP {
        for file in [name.to_string(), format!("{name}.prev")] {
            let target = path(&managed.join(&file));
            steps.push(format!("rm -f {target}"));
            steps.push(format!(
                "if [ -f {undo}/{file} ]; then mv {undo}/{file} {target}; fi"
            ));
        }
    }
    steps.push(format!("rm -rf {undo}"));
    steps.join("\n")
}

fn snapshot(tree: &Path, managed: &Path) -> Vec<String> {
    let path = |path: &Path| quoted(&path.to_string_lossy());
    let (target, old, undo) = (
        path(&managed.join("cervello")),
        path(&managed.join("cervello.prev")),
        path(&managed.join("cervello.undo")),
    );
    let release = fs::read_to_string(tree.join("cervello").join("version")).unwrap_or_default();
    let mut steps = vec![
        format!("rm -rf {undo}"),
        format!("mkdir {undo}"),
        format!("printf '%s\\n' {} > {undo}/for", quoted(release.trim())),
        format!("if [ -d {target} ]; then cp -R {target} {undo}/cervello; fi"),
        format!("if [ -d {old} ]; then cp -R {old} {undo}/cervello.prev; fi"),
    ];
    for name in TOP {
        let destination = path(&managed.join(name));
        let previous = path(&managed.join(format!("{name}.prev")));
        steps.push(format!(
            "if [ -f {destination} ]; then cp {destination} {undo}/{name}; fi"
        ));
        steps.push(format!(
            "if [ -f {previous} ]; then cp {previous} {undo}/{name}.prev; fi"
        ));
    }
    steps
}
