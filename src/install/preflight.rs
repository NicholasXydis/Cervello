use std::path::Path;

use cervello_core::platform::System;

use super::probe::{Probe, free_bytes};

const NEEDED_BYTES: u64 = 2 * 1024 * 1024 * 1024;
const OLDEST_MACOS: u32 = 13;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Pass,
    Fail,
    Later,
}

#[derive(Debug, Clone)]
pub struct Line {
    pub mark: Mark,
    pub name: &'static str,
    pub found: String,
    pub stops: bool,
}

const BWRAP_PROBE: [&str; 6] = [
    "--ro-bind",
    "/",
    "/",
    "--unshare-user",
    "--unshare-net",
    "true",
];

pub(super) fn line(
    name: &'static str,
    passed: bool,
    found: impl Into<String>,
    stops: bool,
) -> Line {
    Line {
        mark: if passed { Mark::Pass } else { Mark::Fail },
        name,
        found: found.into(),
        stops,
    }
}

fn later(name: &'static str, found: &str) -> Line {
    Line {
        mark: Mark::Later,
        name,
        found: found.to_string(),
        stops: false,
    }
}

fn admin(probe: &dyn Probe, system: System) -> Line {
    if system == System::Windows {
        return later("Admin rights", "checked by the Windows install in phase 1b");
    }
    let groups = probe
        .run("id", &["-Gn"])
        .map(|(_, text)| text)
        .unwrap_or_default();
    let wanted: &[&str] = if system == System::MacOs {
        &["admin"]
    } else {
        &["sudo", "wheel", "admin"]
    };
    let found = groups
        .split_whitespace()
        .any(|group| wanted.contains(&group));
    let text = if found {
        "this account can use sudo once for the safety floor"
    } else {
        "this account cannot use sudo. Hardened mode needs an admin account once, ask the computer's owner"
    };
    line("Admin rights", found, text, true)
}

fn macos(probe: &dyn Probe) -> Line {
    let version = probe
        .run("sw_vers", &["-productVersion"])
        .map(|(_, text)| text.trim().to_string())
        .unwrap_or_default();
    let major: u32 = version
        .split('.')
        .next()
        .and_then(|part| part.parse().ok())
        .unwrap_or(0);
    if major >= OLDEST_MACOS {
        line("System", true, format!("macOS {version}"), true)
    } else {
        line(
            "System",
            false,
            format!("macOS {version}. Claude Code needs macOS 13 or newer, update macOS first"),
            true,
        )
    }
}

fn linux(probe: &dyn Probe) -> Vec<Line> {
    let release = probe.read(Path::new("/etc/os-release")).unwrap_or_default();
    let name = release
        .lines()
        .find_map(|row| row.strip_prefix("PRETTY_NAME="))
        .map_or_else(
            || "Linux".to_string(),
            |text| text.trim_matches('"').to_string(),
        );
    let missing: Vec<&str> = ["bwrap", "socat"]
        .into_iter()
        .filter(|program| !probe.found(program))
        .collect();
    let starts = matches!(probe.run("bwrap", &BWRAP_PROBE), Some((0, _)));
    let tools = if missing.is_empty() && starts {
        line(
            "Sandbox tools",
            true,
            "bubblewrap and socat are installed and bubblewrap starts",
            true,
        )
    } else if missing.is_empty() {
        line(
            "Sandbox tools",
            false,
            "bubblewrap is installed but cannot start, most often because of Ubuntu's AppArmor rule on user namespaces. Add the AppArmor profile for bubblewrap from code.claude.com/docs/en/sandboxing, then run cervello init again",
            true,
        )
    } else {
        line(
            "Sandbox tools",
            false,
            format!(
                "{} missing. Run sudo apt-get install bubblewrap socat, or sudo dnf install bubblewrap socat",
                missing.join(" and ")
            ),
            true,
        )
    };
    vec![line("System", true, name, true), tools]
}

fn system_lines(probe: &dyn Probe, system: System) -> Vec<Line> {
    match system {
        System::MacOs => vec![macos(probe)],
        System::Linux => linux(probe),
        System::Windows => vec![
            later(
                "System",
                "the Windows install with WSL2 arrives in phase 1b",
            ),
            later(
                "Virtualization",
                "checked by the Windows install in phase 1b",
            ),
        ],
    }
}

fn disk(probe: &dyn Probe, home: &Path) -> Line {
    match free_bytes(probe, home) {
        Some(bytes) => {
            let shown = format!("{:.1} GB free", bytes as f64 / 1_073_741_824.0);
            if bytes >= NEEDED_BYTES {
                line("Disk space", true, shown, true)
            } else {
                line(
                    "Disk space",
                    false,
                    format!("{shown}. Free at least 2 GB first"),
                    true,
                )
            }
        }
        None => later("Disk space", "could not be read here, about 2 GB is needed"),
    }
}

fn obsidian(probe: &dyn Probe, system: System, home: &Path) -> Line {
    let found = match system {
        System::MacOs => [
            Path::new("/Applications/Obsidian.app").to_path_buf(),
            home.join("Applications").join("Obsidian.app"),
        ]
        .iter()
        .any(|path| probe.exists(path)),
        _ => probe.found("obsidian"),
    };
    let text = if found {
        "installed"
    } else {
        "not installed. cervello init offers to install it, or get it from obsidian.md"
    };
    line("Obsidian", found, text, false)
}

pub fn run(probe: &dyn Probe, system: System, home: &Path) -> Vec<Line> {
    let mut lines = super::claude::lines(probe);
    let uv = probe.found("uv");
    lines.push(line(
        "uv",
        uv,
        if uv {
            "installed"
        } else {
            "not found. Run curl -LsSf https://astral.sh/uv/install.sh | sh"
        },
        false,
    ));
    lines.push(admin(probe, system));
    lines.extend(system_lines(probe, system));
    lines.push(disk(probe, home));
    lines.push(obsidian(probe, system, home));
    lines.push(later("Passkey", "arrives with the app in phase 2"));
    lines.push(later("Tailscale", "only for a second device, from phase 4"));
    lines
}

pub fn blocked(lines: &[Line]) -> bool {
    lines
        .iter()
        .any(|line| line.stops && line.mark == Mark::Fail)
}

pub fn show(lines: &[Line]) -> String {
    let mut rows: Vec<String> = lines
        .iter()
        .map(|line| {
            let mark = match line.mark {
                Mark::Pass => "pass ",
                Mark::Fail => "fail ",
                Mark::Later => "later",
            };
            format!("{mark}  {:<14} {}", line.name, line.found)
        })
        .collect();
    let failed = lines.iter().any(|line| line.mark == Mark::Fail);
    rows.push(if blocked(lines) {
        "Fix each line marked fail, then run cervello init --check again".to_string()
    } else if failed {
        "Nothing here stops cervello init. It offers to fix the lines marked fail".to_string()
    } else {
        "Everything Cervello needs is here".to_string()
    });
    rows.join("\n")
}
