use std::path::Path;

use cervello_core::checks;
use cervello_core::models::Layout;

use super::repos;

fn release(layout: &Layout) -> String {
    std::fs::canonicalize(layout.current())
        .ok()
        .and_then(|path| {
            path.file_name()
                .map(|name| name.to_string_lossy().to_string())
        })
        .unwrap_or_else(|| "none, run cervello init".to_string())
}

fn floor(layout: &Layout) -> String {
    let problems = checks::hash_list(&layout.cervello_root());
    if problems.is_empty() {
        return format!("{}, every file matches its hash", layout.managed.display());
    }
    let shown: Vec<String> = problems
        .iter()
        .map(|problem| format!("  {} {}", problem.path, problem.message))
        .collect();
    format!(
        "{}, {} problems\n{}",
        layout.managed.display(),
        problems.len(),
        shown.join("\n")
    )
}

fn guard(layout: &Layout, now: u64) -> String {
    if cervello_guard::hook::record::guard_off(layout, now) {
        "off for now, it logs only and turns back on by itself".to_string()
    } else {
        "on, it checks every action before it runs".to_string()
    }
}

fn sandbox(layout: &Layout) -> String {
    match checks::sandbox_on(&layout.managed.join("managed-settings.json")) {
        None => "on and required".to_string(),
        Some(problem) => format!("not required, {}", problem.message),
    }
}

fn folder(layout: &Layout, cwd: &Path, today: &str) -> String {
    let registry = match repos::load(layout) {
        Ok(registry) => registry,
        Err(error) => return error,
    };
    match repos::class_of(layout, &registry, cwd, today) {
        (name, class) if name.is_empty() => format!(
            "{} is not listed, so it counts as {class}. The owner adds it with cervello repo add",
            cwd.display()
        ),
        (name, class) => format!("{} is {name}, class {class}", cwd.display()),
    }
}

fn preset(layout: &Layout) -> String {
    let file = layout.preset().join("preset.toml");
    if file.exists() {
        file.display().to_string()
    } else {
        "none yet, cervello init writes it".to_string()
    }
}

pub fn report(layout: &Layout, cwd: &Path, now: u64) -> String {
    let today = cervello_core::clock::day(now);
    [
        ("Release", release(layout)),
        ("Floor", floor(layout)),
        ("Guard", guard(layout, now)),
        ("Sandbox", sandbox(layout)),
        ("Folder", folder(layout, cwd, &today)),
        ("Preset", preset(layout)),
    ]
    .iter()
    .map(|(name, text)| format!("{name:<8} {text}"))
    .collect::<Vec<_>>()
    .join("\n")
}
