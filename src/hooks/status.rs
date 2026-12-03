use std::io::Read;

use cervello_core::clock;
use cervello_core::models::{Layout, Record};
use cervello_core::state::State;
use cervello_guard::off::root_owned_text;
use serde_json::Value;

use super::text;

pub fn status_line() -> String {
    line().unwrap_or_else(|| "cervello status unavailable".to_string())
}

fn line() -> Option<String> {
    let mut input = String::new();
    std::io::stdin().read_to_string(&mut input).ok()?;
    let data: Value = serde_json::from_str(&input).ok()?;
    let layout = cervello_core::paths::resolve().ok()?;
    let now = clock::now();
    let session = text(&data, "session_id");
    let percent = |value: &Value| value.get("used_percentage").and_then(Value::as_f64);
    let used = percent(&data["context_window"]);
    if let Some(used) = used {
        let record = Record::Context {
            session: session.to_string(),
            used_percent: used.round().clamp(0.0, 100.0) as u8,
            at: clock::stamp(now),
        };
        let _ = State::new(layout.state()).write("context", session, &record);
    }
    let limits = &data["rate_limits"];
    let mut parts: Vec<String> = [
        ("ctx", used),
        ("5h", percent(&limits["five_hour"])),
        ("7d", percent(&limits["seven_day"])),
    ]
    .into_iter()
    .filter_map(|(label, value)| value.map(|value| format!("{label} {}%", value.round())))
    .collect();
    parts.push(guard(&layout, session, now).to_string());
    Some(parts.join(" | "))
}

fn guard(layout: &Layout, session: &str, now: u64) -> &'static str {
    let state = State::new(layout.state());
    let off = root_owned_text(&state.path("guard-off", ""))
        .and_then(|text| serde_json::from_str::<Record>(&text).ok())
        .is_some_and(|record| {
            matches!(record, Record::GuardOff { until, .. }
                if clock::parse(&until).is_some_and(|until| until > now))
        });
    if off {
        return "guard off";
    }
    match state.read::<Record>("health", session) {
        Some(Record::Health { floor, sandbox, .. }) if floor == "ok" && sandbox == "ok" => {
            "guard on"
        }
        _ => "start check failed",
    }
}
