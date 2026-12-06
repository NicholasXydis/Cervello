#![no_main]

use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;

use cervello_core::files::read_toml;
use cervello_core::paths::expand;
use cervello_guard::context::{Class, Context, Event};
use cervello_guard::policy::{GuardPolicy, Settings, Sites};
use libfuzzer_sys::fuzz_target;
use serde_json::json;

const TOOLS: [(&str, &str); 12] = [
    ("Bash", "command"),
    ("Monitor", "command"),
    ("PowerShell", "command"),
    ("Write", "file_path"),
    ("Edit", "file_path"),
    ("Read", "file_path"),
    ("NotebookEdit", "notebook_path"),
    ("Grep", "path"),
    ("Glob", "pattern"),
    ("WebFetch", "url"),
    ("Agent", "subagent_type"),
    ("BrandNewTool", "anything"),
];

fn context() -> Context {
    let policy = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../policy"));
    let root = std::env::temp_dir().join("cervello-fuzz-guard");
    std::fs::create_dir_all(root.join("home/vault")).unwrap();
    let home = cervello_guard::paths::real(&root.join("home"));
    let vault = cervello_guard::paths::real(&root.join("home/vault"));
    let settings: Settings = read_toml(&policy.join("settings.toml")).unwrap();
    let sites: Sites = cervello_guard::policy::read_sites(&policy).unwrap();
    let values = vec![
        ("home".to_string(), home.to_string_lossy().to_string()),
        ("vault".to_string(), vault.to_string_lossy().to_string()),
    ];
    Context {
        policy: read_toml::<GuardPolicy>(&policy.join("guard.toml")).unwrap(),
        protected: settings
            .lists
            .protected
            .iter()
            .map(|item| expand(item, &values))
            .collect(),
        sites: sites.into_values().flatten().collect::<HashSet<String>>(),
        home: home.clone(),
        vault: vault.clone(),
        program: home
            .join(".cervello/releases/current/bin/cervello")
            .to_string_lossy()
            .to_string(),
        healthy: true,
        folders: vec![(vault, Class::Own), (home.join("shared"), Class::Shared)],
        job: false,
        job_dir: None,
        helpers: 0,
        tiers: BTreeMap::new(),
        scanner: None,
    }
}

thread_local! {
    static CONTEXT: Context = context();
}

fuzz_target!(|data: &[u8]| CONTEXT.with(|context| {
    if let Ok(event) = serde_json::from_slice::<Event>(data) {
        let _ = cervello_guard::decide(&event, context);
    }
    let Some((&pick, rest)) = data.split_first() else {
        return;
    };
    let Ok(text) = std::str::from_utf8(rest) else {
        return;
    };
    let (tool, field) = TOOLS[usize::from(pick) % TOOLS.len()];
    let mut input = json!({ field: text });
    if matches!(tool, "Write" | "Edit") {
        input["content"] = json!(text);
        input["new_string"] = json!(text);
    }
    let event = Event {
        tool_name: tool.to_string(),
        tool_input: input,
        cwd: context.vault.to_string_lossy().to_string(),
        session_id: "fuzz".to_string(),
        tool_use_id: "fuzz".to_string(),
    };
    let _ = cervello_guard::decide(&event, context);
}));
