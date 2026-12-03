use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use cervello_core::paths::expand;
use serde_json::{Map, Value, json};

use super::settings::Settings;

pub type Values = Vec<(String, String)>;

pub fn rule_path(path: &str) -> String {
    if path.starts_with('/') {
        format!("/{path}")
    } else {
        path.to_string()
    }
}

pub fn read_target(path: &str) -> String {
    if path.contains('*') {
        path.to_string()
    } else {
        format!("{path}/**")
    }
}

pub fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

fn value<'a>(values: &'a Values, key: &str) -> &'a str {
    values
        .iter()
        .find(|(name, _)| name == key)
        .map_or("", |(_, value)| value.as_str())
}

fn all(list: &[String], values: &Values) -> Vec<String> {
    list.iter().map(|item| expand(item, values)).collect()
}

fn permissions(settings: &Settings, values: &Values) -> Value {
    let lists = &settings.lists;
    let perms = &settings.permissions;
    let mut deny: Vec<String> = all(&lists.protected, values)
        .iter()
        .map(|path| format!("Edit({})", rule_path(path)))
        .collect();
    deny.extend(
        all(&lists.secrets, values)
            .iter()
            .map(|path| format!("Read({})", rule_path(&read_target(path)))),
    );
    deny.extend(
        all(&lists.secret_files, values)
            .iter()
            .map(|path| format!("Read({})", rule_path(path))),
    );
    deny.extend(all(&perms.deny_extra, values));
    json!({
        "deny": deny,
        "allow": all(&perms.allow, values),
        "additionalDirectories": all(&perms.additional_directories, values),
        "disableBypassPermissionsMode": perms.disable_bypass,
        "defaultMode": perms.default_mode,
    })
}

fn sandbox(settings: &Settings, values: &Values) -> Value {
    let lists = &settings.lists;
    let box_ = &settings.sandbox;
    let mut deny_read = all(&lists.secrets, values);
    deny_read.extend(all(&lists.secret_files, values));
    json!({
        "enabled": box_.enabled,
        "failIfUnavailable": box_.fail_if_unavailable,
        "allowUnsandboxedCommands": box_.allow_unsandboxed_commands,
        "excludedCommands": all(&box_.excluded_commands, values),
        "filesystem": {
            "denyWrite": all(&lists.protected, values),
            "allowWrite": all(&box_.allow_write, values),
            "denyRead": deny_read,
            "allowManagedReadPathsOnly": box_.allow_managed_read_paths_only,
        },
        "network": {
            "allowedDomains": box_.allowed_domains,
            "allowLocalBinding": box_.allow_local_binding,
            "strictAllowlist": box_.strict_allowlist,
            "allowManagedDomainsOnly": box_.allow_managed_domains_only,
        },
    })
}

pub const MARKETPLACE: &str = "cervello";
pub const PLUGIN: &str = "cervello";

fn hooks(settings: &Settings, values: &Values) -> Value {
    let guard = json!({"type": "command", "command": format!("{}/bin/cervello-guard", value(values, "root")), "args": [], "timeout": settings.hooks.guard_timeout, "onFailure": "block"});
    json!({
        "PreToolUse": [{"hooks": [guard.clone()]}],
        "PreSkillShellCommand": [{"matcher": "Bash|PowerShell", "hooks": [guard]}],
    })
}

fn plugin_hooks(settings: &Settings, values: &Values) -> Value {
    let timing = &settings.hooks;
    let dispatch = json!({"type": "command", "command": format!("{}/bin/cervello", value(values, "release")), "args": ["hook"], "timeout": timing.dispatcher_timeout});
    let mut wired = Map::new();
    for event in &timing.dispatcher_events {
        wired.insert(event.clone(), json!([{"hooks": [dispatch.clone()]}]));
    }
    json!({"description": "Cervello's session hooks", "hooks": Value::Object(wired)})
}

fn plugin() -> Value {
    json!({
        "name": PLUGIN,
        "version": env!("CARGO_PKG_VERSION"),
        "description": "Cervello's session hooks and its helper and checker agents",
        "author": {"name": "Cervello"},
        "license": "MIT",
    })
}

fn marketplace() -> Value {
    json!({
        "name": MARKETPLACE,
        "description": "Cervello's own plugin, installed from the root owned folder",
        "owner": {"name": "Cervello"},
        "plugins": [{"name": PLUGIN, "source": format!("./plugins/{PLUGIN}"), "description": "Cervello's session hooks and helper agents"}],
    })
}

pub fn marketplace_folder(values: &Values) -> String {
    format!("{}/marketplace", value(values, "root"))
}

fn efforts(settings: &Settings) -> Map<String, Value> {
    let models = &settings.models;
    let session = &settings.session;
    models
        .ids
        .iter()
        .map(|model| {
            (
                model.clone(),
                json!({
                    "effortLevel": models.effort.get(model),
                    "autoCompactWindow": session.auto_compact_window,
                }),
            )
        })
        .collect()
}

fn managed(settings: &Settings, values: &Values) -> Value {
    let models = &settings.models;
    let session = &settings.session;
    let mut env: BTreeMap<String, String> = settings
        .env
        .iter()
        .map(|(name, item)| (name.clone(), expand(item, values)))
        .collect();
    env.insert(
        "ANTHROPIC_DEFAULT_HAIKU_MODEL".to_string(),
        models.small.clone(),
    );
    let efforts = efforts(settings);
    let program = format!("{}/bin/cervello", value(values, "release"));
    let mut found = json!({
        "permissions": permissions(settings, values),
        "allowManagedHooksOnly": session.allow_managed_hooks_only,
        "allowManagedPermissionRulesOnly": session.allow_managed_permission_rules_only,
        "sandbox": sandbox(settings, values),
        "forceLoginMethod": session.force_login_method,
        "availableModels": models.available,
        "model": models.default,
        "modelSettings": efforts,
        "autoCompactWindow": session.auto_compact_window,
        "env": env,
        "attribution": session.attribution,
        "bashOutputMaxChars": session.bash_output_max_chars,
        "cleanupPeriodDays": session.cleanup_period_days,
        "requiredMinimumVersion": session.required_minimum_version,
        "hooks": hooks(settings, values),
        "extraKnownMarketplaces": {MARKETPLACE: {"source": {"source": "directory", "path": marketplace_folder(values)}}},
        "enabledPlugins": {format!("{PLUGIN}@{MARKETPLACE}"): true},
        "statusLine": {"type": "command", "command": format!("{} status-line", quoted(&program))},
    });
    if value(values, "fresh") == "yes" {
        found["autoMemoryEnabled"] = json!(false);
    }
    found
}

pub fn render(release: &Path, values: &Values) -> Result<BTreeMap<&'static str, String>, String> {
    let settings: Settings =
        cervello_core::files::read_toml(&release.join("policy").join("settings.toml"))
            .map_err(|error| error.to_string())?;
    let rules = fs::read_to_string(release.join("rules").join("hard.md")).map_err(|error| {
        format!(
            "{}:1 cannot be read, {error}",
            release.join("rules/hard.md").display()
        )
    })?;
    let settings_text = serde_json::to_string_pretty(&managed(&settings, values))
        .map_err(|error| error.to_string())?;
    let mut rendered = BTreeMap::new();
    rendered.insert("managed-settings.json", format!("{settings_text}\n"));
    rendered.insert("CLAUDE.md", rules);
    rendered.insert(
        "user-CLAUDE.md",
        format!("@{}/rules/working.md\n", value(values, "release")),
    );
    for (name, found) in [
        ("plugin-hooks.json", plugin_hooks(&settings, values)),
        ("plugin.json", plugin()),
        ("marketplace.json", marketplace()),
    ] {
        let text = serde_json::to_string_pretty(&found).map_err(|error| error.to_string())?;
        rendered.insert(name, format!("{text}\n"));
    }
    Ok(rendered)
}
