use super::preflight::{Line, line};
use super::probe::Probe;
use serde_json::Value;

pub fn lines(probe: &dyn Probe) -> Vec<Line> {
    let Some((0, version)) = probe.run("claude", &["--version"]) else {
        return vec![line(
            "Claude Code",
            false,
            "not found. Install it from code.claude.com/docs/en/setup, then run this again",
            true,
        )];
    };
    let found = version
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .to_string();
    let tested = tested_version();
    let installed = if older(&found, &tested) {
        line(
            "Claude Code",
            false,
            format!(
                "{found} is older than {tested}, the version Cervello is tested with. Update Claude Code first"
            ),
            true,
        )
    } else {
        line("Claude Code", true, version.trim().to_string(), true)
    };
    vec![installed, login(probe)]
}

fn login(probe: &dyn Probe) -> Line {
    let status = probe.run("claude", &["auth", "status"]);
    let method = status
        .as_ref()
        .and_then(|(_, text)| serde_json::from_str::<Value>(text).ok())
        .and_then(|json| json["authMethod"].as_str().map(str::to_string))
        .unwrap_or_default();
    match (status.map(|(code, _)| code), method.as_str()) {
        (Some(0), "claude.ai" | "oauth_token") => line(
            "Claude login",
            true,
            "signed in with a Claude account. Cervello cannot read the plan, it needs Pro, Max, Team or Enterprise",
            true,
        ),
        (Some(0), "api_key" | "api_key_helper" | "third_party") => line(
            "Claude login",
            false,
            "signed in with an API key or a cloud account. Open claude and sign in with your Claude account instead",
            true,
        ),
        _ => line(
            "Claude login",
            false,
            "not signed in. Open claude and sign in with your Claude account",
            true,
        ),
    }
}

pub fn tested_version() -> String {
    super::release::files_under("policy/tools.toml")
        .next()
        .and_then(|(_, bytes)| toml::from_str::<toml::Table>(&String::from_utf8_lossy(bytes)).ok())
        .and_then(|table| {
            table.get("tool")?.as_array()?.iter().find_map(|tool| {
                (tool.get("name")?.as_str()? == "claude-code")
                    .then(|| tool.get("version")?.as_str().map(str::to_string))?
            })
        })
        .unwrap_or_default()
}

pub fn older(found: &str, tested: &str) -> bool {
    let parts = |text: &str| -> Vec<u64> {
        text.split('.')
            .map(|part| part.parse().unwrap_or(0))
            .collect()
    };
    !tested.is_empty() && parts(found) < parts(tested)
}
