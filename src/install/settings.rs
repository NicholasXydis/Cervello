use std::collections::BTreeMap;

use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct Settings {
    pub lists: Lists,
    pub permissions: Permissions,
    pub sandbox: Sandbox,
    pub models: Models,
    pub env: BTreeMap<String, String>,
    pub session: Session,
    pub hooks: Hooks,
}

#[derive(Debug, Deserialize)]
pub struct Lists {
    pub protected: Vec<String>,
    pub secrets: Vec<String>,
    pub secret_files: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct Permissions {
    pub disable_bypass: String,
    pub default_mode: String,
    pub deny_extra: Vec<String>,
    pub allow: Vec<String>,
    pub additional_directories: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct Sandbox {
    pub enabled: bool,
    pub fail_if_unavailable: bool,
    pub allow_unsandboxed_commands: bool,
    pub excluded_commands: Vec<String>,
    pub allow_write: Vec<String>,
    pub allow_local_binding: bool,
    pub strict_allowlist: bool,
    pub allow_managed_domains_only: bool,
    pub allow_managed_read_paths_only: bool,
    pub allowed_domains: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct Models {
    pub available: Vec<String>,
    pub default: String,
    pub ids: Vec<String>,
    pub effort: BTreeMap<String, String>,
    pub small: String,
}

#[derive(Debug, Deserialize)]
pub struct Session {
    pub force_login_method: String,
    pub auto_compact_window: u64,
    pub bash_output_max_chars: u64,
    pub attribution: bool,
    pub allow_managed_hooks_only: bool,
    pub allow_managed_permission_rules_only: bool,
    pub cleanup_period_days: u64,
    pub required_minimum_version: String,
}

#[derive(Debug, Deserialize)]
pub struct Hooks {
    pub guard_timeout: u64,
    pub dispatcher_timeout: u64,
    pub dispatcher_events: Vec<String>,
}
