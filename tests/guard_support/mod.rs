#![allow(dead_code)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use cervello_core::paths::expand;
use cervello_guard::context::{Class, Context, Event};
use cervello_guard::decision::Kind;
use cervello_guard::paths;
use cervello_guard::policy::Settings;
use serde::Deserialize;
use serde_json::Value;

const HOME: &str = "/Users/example";
const PROGRAM: &str = "/Users/example/.cervello/releases/current/bin/cervello";

#[derive(Deserialize)]
struct Cases {
    case: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    name: String,
    tool: String,
    input: Value,
    #[serde(default)]
    context: BTreeMap<String, Value>,
    expect: String,
    rewritten: Option<String>,
    says: Option<String>,
}

pub fn fixtures() -> PathBuf {
    std::env::current_dir()
        .expect("a working folder")
        .join("tests/fixtures/guard")
}

fn fill(value: &Value) -> Value {
    let marker = fixtures().to_string_lossy().replace('\\', "/");
    match value {
        Value::String(text) => Value::String(text.replace("{fixtures}", &marker)),
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(key, inner)| (key.replace("{fixtures}", &marker), fill(inner)))
                .collect(),
        ),
        other => other.clone(),
    }
}

fn real(text: &str) -> PathBuf {
    paths::real(&PathBuf::from(text))
}

pub fn read<T: for<'de> Deserialize<'de>>(path: &Path) -> T {
    toml::from_str(&std::fs::read_to_string(path).expect("policy file is readable"))
        .expect("policy file parses")
}

fn folders(case: &Case) -> Vec<(PathBuf, Class)> {
    let get = |key: &str| case.context.get(key).map(fill);
    let class = get("repo_class")
        .and_then(|value| value.as_str().map(Class::parse))
        .unwrap_or(Class::Own);
    let mut folders = vec![(PathBuf::from(format!("{HOME}/proj")), class)];
    if let Some(Value::Object(classes)) = get("classes") {
        folders.extend(classes.iter().map(|(path, class)| {
            (
                PathBuf::from(path),
                Class::parse(class.as_str().unwrap_or("")),
            )
        }));
    }
    folders.push((PathBuf::from(format!("{HOME}/vault")), Class::Own));
    folders.push((PathBuf::from(format!("{HOME}/.cache/cervello")), Class::Own));
    folders
}

fn tiers(case: &Case) -> BTreeMap<String, String> {
    match case.context.get("tiers") {
        Some(Value::Object(map)) => map
            .iter()
            .map(|(key, tier)| (key.clone(), tier.as_str().unwrap_or("").to_string()))
            .collect(),
        _ => BTreeMap::new(),
    }
}

fn context(case: &Case) -> Context {
    let values = vec![
        ("home".to_string(), real(HOME).to_string_lossy().to_string()),
        (
            "vault".to_string(),
            real(&format!("{HOME}/vault")).to_string_lossy().to_string(),
        ),
    ];
    let settings: Settings = read(Path::new("policy/settings.toml"));
    let get = |key: &str| case.context.get(key).map(fill);
    Context {
        policy: read(Path::new("policy/guard.toml")),
        protected: settings
            .lists
            .protected
            .iter()
            .map(|pattern| expand(pattern, &values))
            .collect(),
        sites: cervello_guard::policy::read_sites(Path::new("policy"))
            .expect("the site lists parse")
            .into_values()
            .flatten()
            .collect(),
        home: real(HOME),
        vault: real(&format!("{HOME}/vault")),
        program: get("program")
            .and_then(|value| value.as_str().map(str::to_string))
            .unwrap_or_else(|| PROGRAM.to_string()),
        healthy: get("healthy")
            .and_then(|value| value.as_bool())
            .unwrap_or(true),
        folders: folders(case)
            .into_iter()
            .map(|(path, class)| (paths::real(&path), class))
            .collect(),
        job: get("job")
            .and_then(|value| value.as_bool())
            .unwrap_or(false),
        job_dir: get("job_dir").and_then(|value| value.as_str().map(real)),
        helpers: get("helpers").and_then(|value| value.as_u64()).unwrap_or(0) as usize,
        tiers: tiers(case),
        scanner: Some(Box::new(|text: &str| Ok(text.contains("LEAK-CANARY")))),
    }
}

pub fn run(step: &str) {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(fixtures())
        .expect("the guard fixtures are readable")
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            let stem = path
                .file_stem()
                .map(|stem| stem.to_string_lossy().to_string())
                .unwrap_or_default();
            path.extension().is_some_and(|ext| ext == "toml")
                && (stem == step || stem.starts_with(&format!("{step}-")))
        })
        .collect();
    paths.sort();
    assert!(!paths.is_empty(), "no fixture file for {step}");
    let cases: Vec<Case> = paths
        .iter()
        .flat_map(|path| read::<Cases>(path).case)
        .collect();
    check(&cases, step);
}

pub fn run_file(path: &Path, step: &str) {
    let cases: Cases = read(path);
    check(&cases.case, step);
}

pub fn run_tagged(tag: &str) {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(fixtures())
        .expect("the guard fixtures are readable")
        .flatten()
    {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        let guard_file = name.starts_with('G') || name == "proof.toml";
        if guard_file && path.extension().is_some_and(|ext| ext == "toml") {
            let cases: Cases = read(&path);
            found.extend(
                cases
                    .case
                    .into_iter()
                    .filter(|case| case.name.starts_with(&format!("{tag} "))),
            );
        }
    }
    assert!(!found.is_empty(), "no guard case is tagged {tag}");
    check(&found, tag);
}

fn check(cases: &[Case], step: &str) {
    let mut failures = Vec::new();
    for case in cases {
        let event = Event {
            tool_name: case.tool.clone(),
            tool_input: fill(&case.input),
            cwd: format!("{HOME}/proj"),
            session_id: "s".to_string(),
            tool_use_id: "t".to_string(),
        };
        let decision = cervello_guard::decide(&event, &context(case));
        let wanted = match case.expect.as_str() {
            "pass" => Kind::Pass,
            "allow" => Kind::Allow,
            "rewrite" => Kind::Rewrite,
            "ask" => Kind::Ask,
            _ => Kind::Deny,
        };
        let mut wrong = decision.kind != wanted;
        if case.rewritten.is_some() && decision.command != case.rewritten {
            wrong = true;
        }
        if let Some(says) = &case.says {
            wrong |= !decision.reason.contains(says.as_str());
        }
        if wrong {
            failures.push(format!(
                "{}: got {} {} {:?} {:?}",
                case.name,
                decision.kind.name(),
                decision.step,
                decision.reason,
                decision.command
            ));
        }
    }
    assert!(failures.is_empty(), "{step}\n{}", failures.join("\n"));
}
