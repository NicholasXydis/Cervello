use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use cervello::install::generate::{self, Values, quoted, read_target, rule_path};
use cervello_core::paths::expand;
use serde::Deserialize;
use serde_json::Value;

const RELEASE: &str = "/Users/example/.cervello/releases/current";

fn root() -> PathBuf {
    std::env::current_dir().expect("a working folder")
}

fn sample() -> Values {
    [
        ("home", "/Users/example"),
        ("vault", "/Users/example/vault"),
        ("root", "/Library/Application Support/ClaudeCode/cervello"),
        ("release", RELEASE),
    ]
    .iter()
    .map(|(key, value)| (key.to_string(), value.to_string()))
    .collect()
}

fn rendered() -> BTreeMap<&'static str, String> {
    generate::render(&root(), &sample()).expect("renders")
}

fn settings() -> Value {
    serde_json::from_str(&rendered()["managed-settings.json"]).expect("JSON")
}

#[derive(Deserialize)]
struct Lists {
    lists: BTreeMap<String, toml::Value>,
    sandbox: BTreeMap<String, toml::Value>,
}

fn policy() -> Lists {
    toml::from_str(&fs::read_to_string("policy/settings.toml").unwrap()).unwrap()
}

fn list(table: &BTreeMap<String, toml::Value>, key: &str) -> Vec<String> {
    table[key]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item.as_str().unwrap().to_string())
        .collect()
}

fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item.as_str().unwrap().to_string())
        .collect()
}

#[test]
fn generated_files_match_stored_copies() {
    let stored = Path::new("tests/fixtures/generate");
    for (name, text) in rendered() {
        if std::env::var_os("CERVELLO_REGENERATE").is_some() {
            fs::write(stored.join(name), &text).unwrap();
        }
        let kept = fs::read_to_string(stored.join(name)).unwrap_or_default();
        assert_eq!(
            kept, text,
            "{name} differs from the generated output, review the change and run just regenerate"
        );
    }
}

#[test]
fn protected_and_secret_lists_feed_the_rules_and_the_sandbox() {
    let values = sample();
    let policy = policy();
    let found = settings();
    let deny = strings(&found["permissions"]["deny"]);
    let filesystem = &found["sandbox"]["filesystem"];
    for path in list(&policy.lists, "protected")
        .iter()
        .map(|item| expand(item, &values))
    {
        assert!(
            deny.contains(&format!("Edit({})", rule_path(&path))),
            "{path}"
        );
        assert!(strings(&filesystem["denyWrite"]).contains(&path), "{path}");
    }
    for path in list(&policy.lists, "secrets")
        .iter()
        .map(|item| expand(item, &values))
    {
        assert!(
            deny.contains(&format!("Read({})", rule_path(&read_target(&path)))),
            "{path}"
        );
        assert!(strings(&filesystem["denyRead"]).contains(&path), "{path}");
    }
    for path in list(&policy.lists, "secret_files")
        .iter()
        .map(|item| expand(item, &values))
    {
        assert!(
            deny.contains(&format!("Read({})", rule_path(&path))),
            "{path}"
        );
        assert!(strings(&filesystem["denyRead"]).contains(&path), "{path}");
    }
    assert!(deny.contains(&"Read(//**/.env)".to_string()));
    assert!(deny.contains(&"Read(//**/.env.*)".to_string()));
}

#[test]
fn documentation_sites_stay_out_of_the_rules_and_the_command_network() {
    let found = settings();
    let allow = strings(&found["permissions"]["allow"]);
    assert!(allow.contains(&"WebSearch".to_string()));
    assert!(!allow.iter().any(|rule| rule.starts_with("WebFetch")));
    let network = strings(&found["sandbox"]["network"]["allowedDomains"]);
    assert_eq!(network, list(&policy().sandbox, "allowed_domains"));
    assert!(!network.contains(&"api.github.com".to_string()));
    assert!(network.contains(&"github.com".to_string()));
}

#[test]
fn settings_follow_section_11_of_the_plan() {
    let found = settings();
    assert_eq!(found["permissions"]["defaultMode"], "auto");
    assert!(
        strings(&found["permissions"]["deny"]).contains(&"Agent(claude-code-guide)".to_string())
    );
    assert!(strings(&found["permissions"]["deny"]).contains(&"Agent(model:haiku)".to_string()));
    assert!(found.get("autoMemoryEnabled").is_none());
    assert_eq!(
        found["modelSettings"]["claude-sonnet-5-5"]["effortLevel"],
        "medium"
    );
    assert_eq!(
        found["modelSettings"]["claude-opus-5-5"]["effortLevel"],
        "high"
    );
    assert_eq!(found["allowManagedPermissionRulesOnly"], true);
    assert_eq!(found["sandbox"]["network"]["allowManagedDomainsOnly"], true);
    assert_eq!(
        found["sandbox"]["filesystem"]["allowManagedReadPathsOnly"],
        true
    );
    assert_eq!(found["cleanupPeriodDays"], 30);
    for model in found["modelSettings"].as_object().unwrap().values() {
        assert_eq!(model["autoCompactWindow"], 1_000_000);
    }
    assert_eq!(found["env"]["DISABLE_TELEMETRY"], "1");
    assert_eq!(found["env"]["DISABLE_ERROR_REPORTING"], "1");
    assert!(
        found["env"]["ANTHROPIC_DEFAULT_HAIKU_MODEL"]
            .as_str()
            .unwrap()
            .contains("sonnet")
    );
    assert!(
        !strings(&found["availableModels"])
            .join(" ")
            .contains("haiku")
    );
    assert_eq!(found["sandbox"]["network"]["strictAllowlist"], true);
    assert_eq!(found["sandbox"]["allowUnsandboxedCommands"], false);
}

#[test]
fn commands_outside_the_sandbox_are_named_by_their_installed_path() {
    let found = settings();
    let program = format!("{RELEASE}/bin/cervello");
    for command in strings(&found["sandbox"]["excludedCommands"]) {
        assert!(command.starts_with(&format!("{program} ")), "{command}");
    }
    assert!(
        strings(&found["sandbox"]["excludedCommands"]).contains(&format!("{program} compute *"))
    );
    assert!(strings(&found["permissions"]["allow"]).contains(&format!("Bash({program} ci *)")));
}

#[test]
fn every_hook_runs_its_program_directly_and_the_guard_blocks_on_failure() {
    let found = settings();
    for entries in found["hooks"].as_object().unwrap().values() {
        let hook = &entries[0]["hooks"][0];
        assert!(hook["args"].is_array(), "{hook}");
    }
    let guard = &found["hooks"]["PreToolUse"][0]["hooks"][0];
    assert_eq!(guard["onFailure"], "block");
    assert!(guard["timeout"].as_u64().unwrap() <= 10);
    let skill = &found["hooks"]["PreSkillShellCommand"][0];
    assert_eq!(skill["matcher"], "Bash|PowerShell");
    assert_eq!(&skill["hooks"][0], guard);
    assert_eq!(found["requiredMinimumVersion"], "2.1.332");
}

#[test]
fn f10_a_quote_in_a_path_keeps_the_settings_whole() {
    let mut values = sample();
    for (key, value) in values.iter_mut() {
        if key == "release" || key == "vault" {
            *value = format!("{value}/o'neil \"q\"");
        }
    }
    let text = &generate::render(&root(), &values).unwrap()["managed-settings.json"];
    let found: Value = serde_json::from_str(text).expect("still JSON");
    let line = found["statusLine"]["command"].as_str().unwrap();
    assert_eq!(
        line,
        format!(
            "{} status-line",
            quoted(&format!("{RELEASE}/o'neil \"q\"/bin/cervello"))
        )
    );
    assert!(strings(&found["permissions"]["additionalDirectories"])[0].ends_with("o'neil \"q\""));
}
