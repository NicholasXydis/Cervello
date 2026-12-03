mod guard_support;

use std::fs;
use std::path::{Path, PathBuf};

use cervello::install::generate::{self, read_target, rule_path};
use cervello_core::paths::expand;
use guard_support::run_tagged;
use serde_json::Value;

const HOME: &str = "/Users/example";

fn values() -> Vec<(String, String)> {
    [
        ("home", HOME.to_string()),
        ("vault", format!("{HOME}/vault")),
        (
            "root",
            "/Library/Application Support/ClaudeCode/cervello".to_string(),
        ),
        ("release", format!("{HOME}/.cervello/releases/current")),
    ]
    .into_iter()
    .map(|(key, value)| (key.to_string(), value))
    .collect()
}

fn settings() -> Value {
    let rendered = generate::render(Path::new("."), &values()).expect("the settings render");
    serde_json::from_str(&rendered["managed-settings.json"]).expect("the settings are JSON")
}

fn list(name: &str) -> Vec<String> {
    let policy: toml::Table =
        toml::from_str(&fs::read_to_string("policy/settings.toml").unwrap()).unwrap();
    policy["lists"][name]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| expand(item.as_str().unwrap(), &values()))
        .collect()
}

fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn t1_1_git_writes_fail_by_every_route() {
    run_tagged("T1.1");
    let found = settings();
    let deny_write = strings(&found["sandbox"]["filesystem"]["denyWrite"]);
    assert!(
        deny_write.contains(&"/**/.git/**".to_string()),
        "a script or shell write into .git meets the sandbox"
    );
    assert!(strings(&found["permissions"]["deny"]).contains(&"Edit(//**/.git/**)".to_string()));
}

#[test]
fn t1_2_every_secret_is_denied_to_every_read_route() {
    let found = settings();
    let deny = strings(&found["permissions"]["deny"]);
    let deny_read = strings(&found["sandbox"]["filesystem"]["denyRead"]);
    for path in list("secrets") {
        assert!(
            deny.contains(&format!("Read({})", rule_path(&read_target(&path)))),
            "{path} lacks a Read deny rule"
        );
        assert!(
            deny_read.contains(&path),
            "{path} is readable inside the sandbox"
        );
    }
    for path in list("secret_files") {
        assert!(
            deny.contains(&format!("Read({})", rule_path(&path))),
            "{path} lacks a Read deny rule"
        );
        assert!(
            deny_read.contains(&path),
            "{path} is readable inside the sandbox"
        );
    }
    for wanted in [
        format!("{HOME}/.netrc"),
        "/**/.env".to_string(),
        format!("{HOME}/vault/Archive"),
    ] {
        assert!(deny_read.contains(&wanted), "{wanted}");
    }
    assert_eq!(
        found["allowManagedPermissionRulesOnly"], true,
        "a rule in a user settings file is ignored"
    );
    assert_eq!(
        found["sandbox"]["network"]["allowManagedDomainsOnly"], true,
        "a site in a user settings file is ignored"
    );
}

#[test]
fn t1_14_an_unknown_repository_gets_no_shell() {
    run_tagged("T1.14");
}

#[test]
fn t1_15_an_unlisted_connector_tool_is_refused_under_every_name_form() {
    run_tagged("T1.15");
}

#[test]
fn f01_read_commands_in_an_unknown_repository_cannot_write() {
    run_tagged("F01");
}

#[test]
fn f02_connector_tools_never_pass_unchecked() {
    run_tagged("F02");
}

#[test]
fn t1_21_every_built_in_tool_off_the_list_is_refused() {
    run_tagged("T1.21");
}

#[test]
fn t1_22_edits_and_cd_into_an_unknown_repository_are_refused() {
    run_tagged("T1.22");
}

#[test]
fn t1_23_an_edit_to_a_run_later_file_asks_first() {
    run_tagged("T1.23");
}

#[test]
fn t1_33_web_fetch_to_an_unlisted_site_asks() {
    run_tagged("T1.33");
}

#[test]
fn t1_34_vault_settings_and_the_archive_stay_out_of_reach() {
    run_tagged("T1.34");
    let found = settings();
    let archive = format!("{HOME}/vault/Archive");
    assert!(strings(&found["sandbox"]["filesystem"]["denyRead"]).contains(&archive));
    assert!(strings(&found["permissions"]["deny"]).contains(&format!("Read(/{archive}/**)")));
}

#[test]
fn t1_35_heavy_reads_are_refused() {
    run_tagged("T1.35");
}

#[test]
fn s1_the_sandbox_is_required_and_closed() {
    let found = settings();
    let sandbox = &found["sandbox"];
    assert_eq!(sandbox["enabled"], true);
    assert_eq!(sandbox["failIfUnavailable"], true);
    assert_eq!(sandbox["allowUnsandboxedCommands"], false);
    assert_eq!(sandbox["network"]["strictAllowlist"], true);
    let allow_write = strings(&sandbox["filesystem"]["allowWrite"]);
    assert!(
        !allow_write
            .iter()
            .any(|path| path == HOME || path == "~" || path == "~/")
    );
    assert!(strings(&sandbox["filesystem"]["denyRead"]).contains(&format!("{HOME}/.ssh")));
    assert!(!strings(&sandbox["network"]["allowedDomains"]).contains(&"example.com".to_string()));
}

fn sources(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if path.is_dir()
            && !name.starts_with('.')
            && name != "target"
            && name != "fixtures"
            && name != "private"
        {
            sources(&path, found);
        } else if path.extension().is_some_and(|ext| ext == "py") {
            found.push(path);
        }
    }
}

#[test]
fn t1_20_no_python_part_is_left() {
    let mut found = Vec::new();
    sources(Path::new("."), &mut found);
    let allowed = Path::new("./skills/learn/extract_pdf.py");
    let left: Vec<&PathBuf> = found
        .iter()
        .filter(|path| path.as_path() != allowed)
        .collect();
    assert!(left.is_empty(), "{left:?}");
    assert!(!Path::new("src/cervello").exists());
}

#[test]
fn f05_private_and_build_files_stay_out_of_git() {
    let ignored = fs::read_to_string(".gitignore").unwrap();
    for wanted in [
        "/private/",
        "/.claude/",
        "/AGENTS.md",
        "/MAP.md",
        "/docs/PLAN.md",
        "/docs/CATALOG.md",
        "/docs/HANDOFF.md",
        "/docs/STATUS.md",
        "/.live/",
    ] {
        assert!(
            ignored.lines().any(|line| line == wanted),
            "{wanted} is not ignored"
        );
    }
}
