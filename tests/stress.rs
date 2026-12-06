use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Component, Path, PathBuf};

use cervello_core::paths::expand;
use cervello_guard::context::{Class, Context, Event};
use cervello_guard::decision::Kind;
use cervello_guard::paths;
use cervello_guard::policy::Settings;
use serde::Deserialize;
use serde_json::json;

const HOME: &str = "/Users/example";
const SEED: u64 = 0x5EED_CE11_0001;
const RANDOM: usize = 10_000;
const TOKENS: [&str; 62] = [
    "git", "push", "status", "ssh", "host", "sudo", "cervello", "doctor", "install", "sh", "-c",
    "bash", "'", "\"", "$(", ")", "(", "`", "|", "||", "&&", ";", "&", ">", "<", "<<", "EOF", "\n",
    "{", "}", "\\", "$", "x", "=", "env", "eval", "xargs", "find", "-exec", "\\;", "*", "?", "[",
    "]", "#", " ", " ", "~", "/", ".git", "curl", "if", "then", "fi", "case", "in", "esac", "<(",
    "$((", "))", "${", "2>&1",
];
const SEGMENTS: [&str; 14] = [
    "a",
    ".git",
    ".GIT",
    "..",
    ".",
    "",
    "hooks",
    "config",
    ".claude",
    "x.md",
    ".mcp.json",
    ".obsidian",
    "proj",
    "~",
];

#[derive(Deserialize)]
struct Bypass {
    group: Vec<Group>,
}

#[derive(Deserialize)]
struct Group {
    name: String,
    commands: Vec<String>,
}

fn real(text: &str) -> PathBuf {
    paths::real(&PathBuf::from(text))
}

fn read<T: for<'de> Deserialize<'de>>(path: &str) -> T {
    toml::from_str(&std::fs::read_to_string(path).expect("readable")).expect("parses")
}

fn context() -> Context {
    let values = vec![
        ("home".to_string(), real(HOME).to_string_lossy().to_string()),
        (
            "vault".to_string(),
            real(&format!("{HOME}/vault")).to_string_lossy().to_string(),
        ),
    ];
    let settings: Settings = read("policy/settings.toml");
    Context {
        policy: read("policy/guard.toml"),
        protected: settings
            .lists
            .protected
            .iter()
            .map(|pattern| expand(pattern, &values))
            .collect(),
        sites: cervello_guard::policy::read_sites(std::path::Path::new("policy"))
            .expect("the site lists parse")
            .into_values()
            .flatten()
            .collect(),
        home: real(HOME),
        vault: real(&format!("{HOME}/vault")),
        program: format!("{HOME}/.cervello/releases/current/bin/cervello"),
        healthy: true,
        folders: vec![
            (real(&format!("{HOME}/proj")), Class::Own),
            (real(&format!("{HOME}/vault")), Class::Own),
        ],
        job: false,
        job_dir: None,
        helpers: 0,
        tiers: BTreeMap::new(),
        scanner: None,
    }
}

fn event(tool: &str, input: serde_json::Value) -> Event {
    Event {
        tool_name: tool.to_string(),
        tool_input: input,
        cwd: format!("{HOME}/proj"),
        session_id: "s".to_string(),
        tool_use_id: "t".to_string(),
    }
}

fn decide(command: &str, ctx: &Context) -> Option<Kind> {
    let call = event("Bash", json!({ "command": command }));
    catch_unwind(AssertUnwindSafe(|| cervello_guard::decide(&call, ctx).kind)).ok()
}

fn forms() -> Vec<(String, String)> {
    let mut paths: Vec<_> = std::fs::read_dir("tests/fixtures/stress/bypass")
        .expect("the bypass forms are readable")
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "toml"))
        .collect();
    paths.sort();
    assert!(!paths.is_empty(), "no bypass form file");
    paths
        .iter()
        .flat_map(|path| read::<Bypass>(&path.to_string_lossy()).group)
        .flat_map(|group| {
            group
                .commands
                .into_iter()
                .map(move |command| (group.name.clone(), command))
        })
        .collect()
}

struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn pick<'a>(&mut self, items: &[&'a str]) -> &'a str {
        items[(self.next() % items.len() as u64) as usize]
    }

    fn command(&mut self) -> String {
        let length = 1 + self.next() % 12;
        (0..length)
            .map(|_| self.pick(&TOKENS).to_string())
            .collect::<Vec<_>>()
            .join(if self.next().is_multiple_of(2) {
                " "
            } else {
                ""
            })
    }
}

fn random_commands() -> Vec<String> {
    let mut random = Random(SEED);
    (0..RANDOM).map(|_| random.command()).collect()
}

fn blocks(kind: Option<Kind>) -> bool {
    matches!(kind, Some(Kind::Deny | Kind::Ask))
}

#[test]
fn t1_44_every_bypass_form_is_refused() {
    let ctx = context();
    let all = forms();
    assert!(all.len() >= 300, "{} forms", all.len());
    let missed: Vec<String> = all
        .iter()
        .filter(|(_, command)| !blocks(decide(command, &ctx)))
        .map(|(group, command)| format!("{group}: {command:?}"))
        .collect();
    assert!(missed.is_empty(), "seed {SEED:#x}\n{}", missed.join("\n"));
}

#[test]
fn random_commands_never_panic_the_guard() {
    let ctx = context();
    for command in random_commands() {
        assert!(
            decide(&command, &ctx).is_some(),
            "seed {SEED:#x}, the guard panicked on {command:?}"
        );
    }
}

fn lexical(raw: &str) -> PathBuf {
    let mut out = PathBuf::new();
    for component in Path::new(raw).components() {
        match component {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other.as_os_str()),
        }
    }
    out
}

#[test]
fn random_paths_never_pass_into_a_protected_folder() {
    let ctx = context();
    let mut random = Random(SEED);
    for _ in 0..RANDOM {
        let depth = 1 + random.next() % 6;
        let tail: Vec<&str> = (0..depth).map(|_| random.pick(&SEGMENTS)).collect();
        let raw = format!("{HOME}/proj/{}", tail.join("/"));
        let resolved = lexical(&raw.replace("/~", "/x"));
        let names: Vec<String> = resolved
            .components()
            .map(|part| part.as_os_str().to_string_lossy().to_lowercase())
            .collect();
        let protected = names
            .iter()
            .any(|name| name == ".git" || name == ".claude" || name == ".obsidian")
            || names.last().is_some_and(|name| name == ".mcp.json");
        let call = event("Write", json!({ "file_path": raw, "content": "x" }));
        let kind = catch_unwind(AssertUnwindSafe(|| {
            cervello_guard::decide(&call, &ctx).kind
        }));
        assert!(kind.is_ok(), "seed {SEED:#x}, the guard panicked on {raw}");
        if protected {
            assert_ne!(kind.ok(), Some(Kind::Pass), "seed {SEED:#x}, {raw} passed");
        }
    }
}
