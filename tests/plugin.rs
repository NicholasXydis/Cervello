#![cfg(unix)]

mod install_support;

use std::fs;
use std::path::Path;

use cervello::install::rollback;
use install_support::{Setup, agreed};
use serde_json::Value;

fn json(path: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(path).unwrap_or_else(|_| panic!("{}", path.display())))
        .unwrap()
}

fn events() -> Vec<String> {
    let policy: toml::Table =
        toml::from_str(&fs::read_to_string("policy/settings.toml").unwrap()).unwrap();
    policy["hooks"]["dispatcher_events"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item.as_str().unwrap().to_string())
        .collect()
}

#[test]
fn the_plugin_and_its_marketplace_follow_the_documented_layout() {
    let setup = Setup::new();
    assert_eq!(setup.install(), 0);
    let root = setup.managed.join("cervello/marketplace");
    let market = json(&root.join(".claude-plugin/marketplace.json"));
    assert_eq!(market["name"], "cervello");
    assert!(market["owner"]["name"].is_string());
    let entry = &market["plugins"][0];
    assert_eq!(entry["name"], "cervello");
    let source = entry["source"].as_str().unwrap();
    assert!(source.starts_with("./") && !source.contains(".."));
    let plugin = root.join(source.trim_start_matches("./"));
    let manifest = json(&plugin.join(".claude-plugin/plugin.json"));
    assert_eq!(manifest["name"], entry["name"]);
    assert!(manifest.get("engines").is_none());
    let hooks = json(&plugin.join("hooks/hooks.json"));
    for event in events() {
        let handler = &hooks["hooks"][&event][0]["hooks"][0];
        assert_eq!(handler["args"][0], "hook", "{event}");
        assert!(
            handler["command"]
                .as_str()
                .unwrap()
                .ends_with("/bin/cervello"),
            "{event}"
        );
    }
    for agent in ["helper.md", "checker.md"] {
        assert_eq!(
            fs::read(plugin.join("agents").join(agent)).unwrap(),
            fs::read(Path::new("agents").join(agent)).unwrap()
        );
    }
}

#[test]
fn plugin_and_marketplace_names_avoid_the_forbidden_forms() {
    for name in [
        cervello::install::generate::PLUGIN,
        cervello::install::generate::MARKETPLACE,
    ] {
        assert!(
            !name.starts_with("claude-")
                && !name.starts_with("anthropic-")
                && !name.starts_with("cc-plugin-")
        );
        assert!(!name.contains([' ', '@', ':', '/', '\\']));
        assert!(
            ![
                "claude",
                "claude-code",
                "claude-plugins-official",
                "inline",
                "builtin",
                "skills-dir",
                "synced"
            ]
            .contains(&name)
        );
    }
}

#[test]
fn the_plugin_is_forced_on_and_the_guard_stays_in_the_managed_settings() {
    let setup = Setup::new();
    assert_eq!(setup.install(), 0);
    let settings = json(&setup.managed.join("managed-settings.json"));
    assert_eq!(settings["enabledPlugins"]["cervello@cervello"], true);
    let path = settings["extraKnownMarketplaces"]["cervello"]["source"]["path"]
        .as_str()
        .unwrap();
    assert_eq!(Path::new(path), setup.managed.join("cervello/marketplace"));
    assert_eq!(
        settings["extraKnownMarketplaces"]["cervello"]["source"]["source"],
        "directory"
    );
    let guard = &settings["hooks"]["PreToolUse"][0]["hooks"][0];
    assert_eq!(guard["onFailure"], "block");
    assert!(
        guard["command"]
            .as_str()
            .unwrap()
            .ends_with("/cervello/bin/cervello-guard")
    );
    for event in events() {
        assert!(
            settings["hooks"].get(&event).is_none(),
            "{event} would run twice"
        );
    }
    assert_eq!(settings["allowManagedHooksOnly"], true);
}

#[test]
fn every_plugin_file_is_in_the_integrity_list_and_no_agent_lands_in_the_home_folder() {
    let setup = Setup::new();
    assert_eq!(setup.install(), 0);
    let hashes = json(&setup.managed.join("cervello/hashes.json"));
    for name in [
        "marketplace/.claude-plugin/marketplace.json",
        "marketplace/plugins/cervello/.claude-plugin/plugin.json",
        "marketplace/plugins/cervello/hooks/hooks.json",
        "marketplace/plugins/cervello/agents/helper.md",
        "marketplace/plugins/cervello/agents/checker.md",
    ] {
        assert!(hashes.get(name).is_some(), "{name}");
    }
    assert!(!setup.home.join(".claude/agents").exists());
    assert!(cervello_core::checks::hash_list(&setup.managed.join("cervello")).is_empty());
}

#[test]
fn a_changed_plugin_file_is_shown_as_text_and_rolls_back_with_the_floor() {
    let setup = Setup::new();
    assert_eq!(setup.install(), 0);
    let agent = setup
        .managed
        .join("cervello/marketplace/plugins/cervello/agents/helper.md");
    let first = fs::read_to_string(&agent).unwrap();
    fs::write(&agent, "changed by hand\n").unwrap();
    setup.said.borrow_mut().clear();
    assert_eq!(setup.install(), 0);
    assert_eq!(fs::read_to_string(&agent).unwrap(), first);
    setup.new_program("two");
    assert_eq!(setup.install(), 0);
    fs::write(&agent, "a newer helper\n").unwrap();
    assert_eq!(rollback::run(&setup.layout(), true, &agreed()).unwrap(), 0);
    assert_eq!(fs::read_to_string(&agent).unwrap(), first);
}
