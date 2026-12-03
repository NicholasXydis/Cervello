use std::fmt;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub path: String,
    pub line: usize,
    pub message: String,
}

impl Problem {
    pub fn new(path: impl Into<String>, line: usize, message: impl Into<String>) -> Problem {
        Problem {
            path: path.into(),
            line,
            message: message.into(),
        }
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}:{} {}", self.path, self.line, self.message)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct InstallRecord {
    pub home: PathBuf,
    pub vault: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    pub home: PathBuf,
    pub vault: PathBuf,
    pub managed: PathBuf,
}

impl Layout {
    pub fn new(
        home: impl Into<PathBuf>,
        vault: impl Into<PathBuf>,
        managed: impl Into<PathBuf>,
    ) -> Layout {
        Layout {
            home: home.into(),
            vault: vault.into(),
            managed: managed.into(),
        }
    }

    pub fn base(&self) -> PathBuf {
        self.home.join(".cervello")
    }

    pub fn state(&self) -> PathBuf {
        self.base().join("state")
    }

    pub fn releases(&self) -> PathBuf {
        self.base().join("releases")
    }

    pub fn current(&self) -> PathBuf {
        self.releases().join("current")
    }

    pub fn config(&self) -> PathBuf {
        self.base().join("config.toml")
    }

    pub fn preset(&self) -> PathBuf {
        self.base().join("preset")
    }

    pub fn private(&self) -> PathBuf {
        self.base().join("private")
    }

    pub fn secrets(&self) -> PathBuf {
        self.base().join("secrets")
    }

    pub fn tools(&self) -> PathBuf {
        self.base().join("tools")
    }

    pub fn agents(&self) -> PathBuf {
        self.home.join(".agents")
    }

    pub fn cache(&self) -> PathBuf {
        self.home.join(".cache").join("cervello")
    }

    pub fn cervello_root(&self) -> PathBuf {
        self.managed.join("cervello")
    }

    pub fn all(&self) -> Vec<PathBuf> {
        vec![
            self.home.clone(),
            self.vault.clone(),
            self.managed.clone(),
            self.base(),
            self.state(),
            self.releases(),
            self.current(),
            self.config(),
            self.preset(),
            self.private(),
            self.secrets(),
            self.tools(),
            self.agents(),
            self.cache(),
            self.cervello_root(),
        ]
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Record {
    Health {
        session: String,
        at: String,
        floor: String,
        sandbox: String,
        login: String,
        version: String,
    },
    Check {
        repo: String,
        command: String,
        definition: String,
        exit: i32,
        files: String,
        platform: String,
        at: String,
        log: String,
    },
    Context {
        session: String,
        used_percent: u8,
        at: String,
    },
    Event {
        session: String,
        #[serde(rename = "type")]
        event_type: String,
        text: String,
        at: String,
    },
    Helpers {
        session: String,
        #[serde(default)]
        pending: Vec<String>,
        running: Vec<String>,
        at: String,
    },
    GuardOff {
        until: String,
        minutes: u32,
        at: String,
    },
    Decision {
        session: String,
        tool: String,
        step: String,
        decision: String,
        reason: String,
        input: String,
        rewrite: String,
        at: String,
    },
}

impl Record {
    pub fn kind(&self) -> &'static str {
        match self {
            Record::Health { .. } => "health",
            Record::Check { .. } => "check",
            Record::Context { .. } => "context",
            Record::Event { .. } => "event",
            Record::Helpers { .. } => "helpers",
            Record::GuardOff { .. } => "guard-off",
            Record::Decision { .. } => "decision",
        }
    }
}
