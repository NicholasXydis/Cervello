use cervello_core::files;
use cervello_core::models::Layout;
use serde::Deserialize;
use serde_json::{Value, json};

use super::text;

#[derive(Deserialize)]
struct Settings {
    hooks: Hooks,
}

#[derive(Deserialize)]
struct Hooks {
    #[serde(default)]
    sandbox_markers: Vec<String>,
}

pub fn named(event: &Value, layout: &Layout) -> Result<String, String> {
    let settings: Settings =
        files::read_toml(&layout.cervello_root().join("policy").join("settings.toml"))
            .map_err(|error| error.to_string())?;
    let error = text(event, "error");
    let Some(marker) = settings
        .hooks
        .sandbox_markers
        .iter()
        .find(|marker| error.contains(marker.as_str()))
    else {
        return Ok(String::new());
    };
    let message = format!(
        "Cervello: this failure looks like a sandbox block ({marker}). The sandbox keeps commands to the project, the vault and the listed download sites. Do not work around it. If the work needs more, stop and tell the owner what to allow."
    );
    Ok(json!({
        "hookSpecificOutput": {
            "hookEventName": "PostToolUseFailure",
            "additionalContext": message,
        }
    })
    .to_string())
}
