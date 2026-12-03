use std::path::{Path, PathBuf};

use crate::errors::{CoreError, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum System {
    MacOs,
    Linux,
    Windows,
}

impl System {
    pub fn current() -> System {
        match std::env::consts::OS {
            "macos" => System::MacOs,
            "windows" => System::Windows,
            _ => System::Linux,
        }
    }

    pub fn parse(name: &str) -> Option<System> {
        match name {
            "macos" => Some(System::MacOs),
            "linux" => Some(System::Linux),
            "windows" => Some(System::Windows),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            System::MacOs => "macos",
            System::Linux => "linux",
            System::Windows => "windows",
        }
    }
}

pub fn managed_dir(system: System) -> PathBuf {
    match system {
        System::MacOs => PathBuf::from("/Library/Application Support/ClaudeCode"),
        System::Linux => PathBuf::from("/etc/claude-code"),
        System::Windows => PathBuf::from(r"C:\Program Files\ClaudeCode"),
    }
}

pub fn require_built(system: System, what: &str) -> Result<()> {
    match system {
        System::MacOs => Ok(()),
        other => Err(CoreError::NotBuiltYet {
            what: what.to_string(),
            system: other.name().to_string(),
        }),
    }
}

#[cfg(unix)]
pub fn sync_dir(dir: &Path) -> std::io::Result<()> {
    std::fs::File::open(dir)?.sync_all()
}

#[cfg(not(unix))]
pub fn sync_dir(_dir: &Path) -> std::io::Result<()> {
    Ok(())
}
