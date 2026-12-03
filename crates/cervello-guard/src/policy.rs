use std::collections::BTreeMap;

use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct GuardPolicy {
    pub tools: Tools,
    pub git: Git,
    pub blocked: Blocked,
    pub cervello: Cervello,
    pub ask: Ask,
    pub run_later: RunLater,
    pub vault: Vault,
    pub reads: Reads,
    pub helpers: Helpers,
    pub server: Server,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Tools {
    pub read: Vec<String>,
    pub edit: Vec<String>,
    pub shell: Vec<String>,
    pub helper: Vec<String>,
    pub web: Vec<String>,
    pub connector_prefix: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Git {
    pub allowed: Vec<String>,
    pub list_flags: Vec<String>,
    pub flags: BTreeMap<String, Vec<String>>,
    pub required: BTreeMap<String, Vec<String>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Blocked {
    pub tools: Vec<String>,
    pub pairs: Vec<Vec<String>>,
    pub stdin_shells: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Cervello {
    pub verbs: Vec<String>,
    pub owner: Vec<String>,
    pub owner_flags: Vec<Vec<String>>,
    pub ask: Vec<String>,
    pub excluded: Vec<String>,
    pub plain_flags: Vec<String>,
    pub shapes: BTreeMap<String, Vec<String>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Ask {
    pub dependency: Vec<Vec<String>>,
    pub shells: Vec<String>,
    pub fetchers: Vec<String>,
    pub upload: Vec<Vec<String>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RunLater {
    pub paths: Vec<String>,
    pub tables: Vec<TableRule>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TableRule {
    pub file: String,
    pub keys: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Vault {
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Reads {
    pub lockfiles: Vec<Vec<String>>,
    pub minified: Vec<String>,
    pub folders: Vec<String>,
    pub binary: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Helpers {
    pub limit: usize,
    pub allowed: Vec<Vec<String>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Server {
    pub checks: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Settings {
    pub lists: Lists,
}

pub type Sites = BTreeMap<String, Vec<String>>;

#[derive(Debug, Clone, Deserialize)]
pub struct Lists {
    pub protected: Vec<String>,
}
