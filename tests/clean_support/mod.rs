#![allow(dead_code)]

use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};

use super::install_support::Setup;
use cervello::install::clean::{self, restore};
use cervello::install::probe::Probe;
use cervello::install::repos::{self, Entry};

pub struct Home {
    pub setup: Setup,
    pub own: PathBuf,
    pub shared: PathBuf,
    pub said: RefCell<Vec<String>>,
}

pub fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn entry(path: &Path, class: &str) -> Entry {
    Entry {
        path: path.to_string_lossy().to_string(),
        class: class.to_string(),
        comments: "none".to_string(),
        agents: Vec::new(),
        ends: None,
    }
}

impl Home {
    pub fn new() -> Home {
        let setup = Setup::new();
        let claude = setup.home.join(".claude");
        write(
            &claude.join("CLAUDE.md"),
            "# Mine\n- Write short sentences\n",
        );
        assert_eq!(setup.install(), 0);
        let memory = claude.join("projects/-code-app/memory");
        write(
            &memory.join("MEMORY.md"),
            "# Memory\n- The owner likes tests first\n- Keep notes in /var/notes\n- This line is far too long to ever fit inside a single lesson because it keeps going on and on and on and on and on and on and on\n",
        );
        write(&claude.join("projects/-code-app/abc.jsonl"), "{}\n");
        write(&claude.join("settings.json"), "{\"theme\": \"dark\"}\n");
        write(&claude.join("skills/mine/SKILL.md"), "my skill\n");
        write(&claude.join("agents/old.md"), "old agent\n");
        let own = setup.home.join("code/app");
        let shared = setup.home.join("code/theirs");
        write(&own.join("CLAUDE.md"), "Use tabs\n");
        write(&shared.join("CLAUDE.md"), "Their rules\n");
        let layout = setup.layout();
        let mut registry = repos::load(&layout).unwrap();
        registry.repos.insert("app".to_string(), entry(&own, "own"));
        registry
            .repos
            .insert("theirs".to_string(), entry(&shared, "shared"));
        repos::save(&layout, &registry).unwrap();
        Home {
            setup,
            own,
            shared,
            said: RefCell::new(Vec::new()),
        }
    }

    pub fn claude(&self, name: &str) -> PathBuf {
        self.setup.home.join(".claude").join(name)
    }

    pub fn all(&self) -> String {
        self.said.borrow().join("\n")
    }

    pub fn run(&self, answers: &[(&str, &str)], probe: &dyn Probe) -> Result<u8, String> {
        let say = |text: &str| self.said.borrow_mut().push(text.to_string());
        let ask = |question: &str, default: &str| {
            answers
                .iter()
                .find(|(key, _)| question.contains(key))
                .map_or_else(|| default.to_string(), |(_, answer)| (*answer).to_string())
        };
        let asked = clean::Asked {
            say: &say,
            ask: &ask,
            probe,
            machine: machine(),
            now: 1_764_756_000,
        };
        clean::run(&self.setup.layout(), &asked)
    }

    pub fn restore(&self, date: Option<&str>, answer: &str) -> Result<u8, String> {
        let say = |text: &str| self.said.borrow_mut().push(text.to_string());
        let ask = |_: &str, _: &str| answer.to_string();
        let asked = restore::Asked {
            say: &say,
            ask: &ask,
            machine: machine(),
            now: 1_764_756_600,
        };
        restore::run(&self.setup.layout(), date, &asked)
    }
}

pub const OWNER: [(&str, &str); 7] = [
    ("to memory", "archive, remove"),
    ("to agent-setup", "archive"),
    ("to project-rules", "archive, import"),
    ("to sessions", "remove"),
    ("Write the archive", "yes"),
    ("Make these imports", "yes"),
    ("Type remove", "remove"),
];

pub fn machine() -> &'static str {
    cervello::install::first::nickname(cervello_core::platform::System::current())
}
