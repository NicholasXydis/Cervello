#![cfg(all(unix, feature = "test-root"))]

#[path = "hooks_root/mod.rs"]
mod hooks_root;

use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::process::Command;
use std::time::{Duration, SystemTime};

use hooks_root::{Root, Written};
use serde::Deserialize;

#[derive(Deserialize)]
struct Cases {
    case: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    name: String,
    #[serde(default)]
    env: BTreeMap<String, String>,
    #[serde(default)]
    before: Vec<Written>,
    #[serde(default)]
    remove: Vec<String>,
    token_days_old: Option<u64>,
    #[serde(default)]
    versions: BTreeMap<String, String>,
    says: Vec<String>,
    exit: i32,
}

#[derive(Deserialize)]
struct Tools {
    tool: Vec<Tool>,
}

#[derive(Deserialize)]
struct Tool {
    name: String,
    #[serde(default)]
    version: String,
    #[serde(default)]
    source: String,
}

fn installed_versions() -> BTreeMap<String, String> {
    let tools: Tools = toml::from_str(&fs::read_to_string("policy/tools.toml").unwrap()).unwrap();
    tools
        .tool
        .into_iter()
        .filter(|tool| tool.source == "installed" && !tool.version.is_empty())
        .map(|tool| {
            let command = if tool.name == "claude-code" {
                "claude".to_string()
            } else {
                tool.name
            };
            (command, format!("{} {}", tool.version, "(fake)"))
        })
        .collect()
}

fn prepare(root: &Root, case: &Case) -> String {
    let policy = fs::read_to_string("policy/tools.toml").unwrap();
    root.write(
        "{home}/.cervello/releases/current/policy/tools.toml",
        &policy,
    );
    root.write("{root}/bin/betterleaks", "#!/bin/sh\nexit 0\n");
    fs::set_permissions(
        root.path("{root}/bin/betterleaks"),
        fs::Permissions::from_mode(0o755),
    )
    .unwrap();
    root.write("{home}/.cervello/secrets/github", "token");
    let mut versions = installed_versions();
    versions.extend(case.versions.clone());
    let bin = root.path("{home}/fake-bin");
    fs::create_dir_all(&bin).unwrap();
    for (command, version) in versions.iter().filter(|(_, version)| !version.is_empty()) {
        let path = format!("{bin}/{command}");
        fs::write(&path, format!("#!/bin/sh\necho '{version}'\n")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    for written in &case.before {
        root.write(&written.file, &written.text);
    }
    for file in &case.remove {
        fs::remove_file(root.path(file)).unwrap();
    }
    if let Some(days) = case.token_days_old {
        let old = SystemTime::now() - Duration::from_secs(days * 86_400);
        fs::File::options()
            .write(true)
            .open(root.path("{home}/.cervello/secrets/github"))
            .unwrap()
            .set_modified(old)
            .unwrap();
    }
    format!("{bin}:/usr/bin:/bin")
}

#[test]
fn every_doctor_case_holds() {
    let cases: Cases =
        toml::from_str(&fs::read_to_string("tests/fixtures/install/doctor.toml").unwrap()).unwrap();
    let mut failures = Vec::new();
    for case in cases.case {
        let root = Root::new();
        let path = prepare(&root, &case);
        let output = Command::new(env!("CARGO_BIN_EXE_cervello"))
            .arg("doctor")
            .env_clear()
            .env("CERVELLO_TEST_ROOT", root.base())
            .env("PATH", path)
            .envs(&case.env)
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&output.stdout).to_string();
        let mut wrong = Vec::new();
        if output.status.code() != Some(case.exit) {
            wrong.push(format!("exit {:?}", output.status.code()));
        }
        for said in &case.says {
            if !text.contains(said.as_str()) {
                wrong.push(format!("lacks {said:?}"));
            }
        }
        if !wrong.is_empty() {
            failures.push(format!("{}: {} | {text:?}", case.name, wrong.join("; ")));
        }
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}
