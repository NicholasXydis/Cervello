use std::path::PathBuf;

use cervello_core::models::Layout;

pub struct Place {
    pub path: PathBuf,
    pub what: &'static str,
    pub later: Option<&'static str>,
}

fn now(path: PathBuf, what: &'static str) -> Place {
    Place {
        path,
        what,
        later: None,
    }
}

fn later(path: PathBuf, what: &'static str, phase: &'static str) -> Place {
    Place {
        path,
        what,
        later: Some(phase),
    }
}

fn floor(layout: &Layout) -> Vec<Place> {
    let root = layout.cervello_root();
    vec![
        now(
            layout.managed.join("managed-settings.json"),
            "the managed settings",
        ),
        now(layout.managed.join("CLAUDE.md"), "the hard rules"),
        now(root.join("bin").join("cervello-guard"), "the guard program"),
        now(
            root.join("bin").join(cervello_core::files::SCANNER),
            "the secret scanner",
        ),
        now(root.join("policy"), "the policy copy"),
        now(root.join("hashes.json"), "the hash list"),
        now(root.join("version"), "the version file"),
        now(root.join("install.toml"), "where this install lives"),
        later(
            root.join("plugin"),
            "the Cervello plugin with its hooks, agents and marketplace",
            "a later step of phase 1a",
        ),
    ]
}

fn home(layout: &Layout) -> Vec<Place> {
    let base = layout.base();
    let cache = layout.cache();
    let user = |name: &str| layout.home.join(name);
    vec![
        now(layout.current(), "the live release"),
        now(layout.config(), "this computer's own settings"),
        now(layout.preset().join("preset.toml"), "your preset"),
        now(
            layout.private().join("registry.toml"),
            "your repositories and their classes",
        ),
        now(layout.secrets(), "secrets agents cannot read"),
        now(layout.state(), "state agents cannot write"),
        now(base.join("tools"), "downloaded tools"),
        now(
            layout.state().join("owned.json"),
            "every file Cervello placed in ~/.claude, with its backup",
        ),
        now(cache.join("npm"), "the npm cache"),
        now(cache.join("uv"), "the uv cache"),
        now(layout.vault.clone(), "your notes"),
        later(cache.join("search.db"), "the search index", "phase 2"),
        later(cache.join("maps"), "project maps", "phase 2"),
        later(cache.join("graphs"), "code graphs", "phase 2"),
        later(cache.join("jobs"), "job output", "phase 2"),
        later(
            layout.agents(),
            "the shared rules and skills of every agent",
            "phase 1b",
        ),
        later(user(".codex"), "Codex's files from Cervello", "phase 1b"),
        later(
            user(".gemini"),
            "Antigravity's files from Cervello",
            "phase 1b",
        ),
        later(user(".t3"), "the hub's files from Cervello", "phase 1b"),
    ]
}

pub fn list(layout: &Layout) -> Vec<Place> {
    let mut places = floor(layout);
    places.extend(home(layout));
    places
}

pub fn show(places: &[Place]) -> (u8, String) {
    let mut missing = false;
    let mut rows: Vec<String> = places
        .iter()
        .map(|place| {
            let mark = match place.later {
                Some(phase) => format!("later    made in {phase},"),
                None if place.path.exists() => "here    ".to_string(),
                None => {
                    missing = true;
                    "missing ".to_string()
                }
            };
            format!("{mark} {}  {}", place.what, place.path.display())
        })
        .collect();
    if missing {
        rows.push(
            "A path marked missing should exist. Run cervello doctor to see the fix".to_string(),
        );
    }
    (u8::from(missing), rows.join("\n"))
}
