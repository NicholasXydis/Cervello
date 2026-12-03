#![allow(dead_code)]

use std::cell::RefCell;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use cervello::install::init::{self, Options};
use cervello::install::probe::Probe;
use cervello::install::rollback::Asked;
use cervello_core::models::Layout;
use cervello_core::platform::System;

pub struct Ready {
    pub login: &'static str,
    pub obsidian: bool,
}

impl Probe for Ready {
    fn run(&self, program: &str, args: &[&str]) -> Option<(i32, String)> {
        let answer = match (program, args.first().copied().unwrap_or_default()) {
            ("claude", "--version") => "2.1.335 (Claude Code)".to_string(),
            ("claude", "auth") => format!("{{\"authMethod\": \"{}\"}}", self.login),
            ("id", _) => "staff admin".to_string(),
            ("sw_vers", _) => "26.1".to_string(),
            ("bwrap", _) => String::new(),
            ("df", _) => "Filesystem 1024-blocks Used Available Capacity Mounted\n/dev/disk3 100 1 99999999 1% /\n".to_string(),
            _ => return None,
        };
        Some((0, answer))
    }

    fn read(&self, _path: &Path) -> Option<String> {
        Some("PRETTY_NAME=\"Ubuntu 24.04 LTS\"\n".to_string())
    }

    fn exists(&self, _path: &Path) -> bool {
        self.obsidian
    }

    fn found(&self, program: &str) -> bool {
        program != "obsidian" || self.obsidian
    }
}

pub const READY: Ready = Ready {
    login: "claude.ai",
    obsidian: true,
};

pub fn no_act(program: &str, _args: &[&str]) -> Result<(), String> {
    Err(format!("{program} does not run in tests"))
}

pub struct Setup {
    dir: tempfile::TempDir,
    pub home: PathBuf,
    pub managed: PathBuf,
    pub vault: PathBuf,
    pub scanner: PathBuf,
    pub guard: PathBuf,
    pub program: PathBuf,
    pub said: RefCell<Vec<String>>,
}

pub fn guard_text(extra: &str) -> String {
    let deny = r#"{"hookSpecificOutput":{"permissionDecision":"deny"}}"#;
    format!(
        "#!/bin/sh\ncase \"$(cat)\" in\n*commit*|*BrandNewTool*) echo '{deny}' ;;\nesac\n{extra}exit 0\n"
    )
}

pub fn plain(script: &str) -> Result<(), String> {
    let status = Command::new("/bin/sh")
        .args(["-c", script])
        .status()
        .map_err(|error| error.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err("the script failed".to_string())
    }
}

pub fn refuse(_script: &str) -> Result<(), String> {
    Err("the admin step was refused".to_string())
}

pub fn no_fetch(url: &str, _target: &Path) -> Result<(), String> {
    Err(format!("no network in tests, {url}"))
}

fn script(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

impl Setup {
    pub fn new() -> Setup {
        Setup::with_vault("vault")
    }

    pub fn with_vault(name: &str) -> Setup {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().to_path_buf();
        let setup = Setup {
            home: base.join("home"),
            managed: base.join("managed"),
            vault: base.join(name),
            scanner: base.join("tools/betterleaks"),
            guard: base.join("tools/cervello-guard"),
            program: base.join("tools/cervello"),
            said: RefCell::new(Vec::new()),
            dir,
        };
        script(&setup.scanner, "#!/bin/sh\nexit 0\n");
        script(&setup.guard, &guard_text(""));
        script(&setup.program, "#!/bin/sh\necho one\n");
        setup
    }

    pub fn answer(&self, question: &str, default: &str, sudo: &str) -> String {
        if question.contains("vault") {
            return self.vault.to_string_lossy().to_string();
        }
        if question.contains("sudo") {
            return sudo.to_string();
        }
        if question.contains("Claude Code setup") {
            "yes".to_string()
        } else {
            default.to_string()
        }
    }

    pub fn run_with(
        &self,
        ask: &dyn Fn(&str, &str) -> String,
        privileged: &dyn Fn(&str) -> Result<(), String>,
    ) -> Result<u8, String> {
        self.run_full(ask, privileged, &READY, None)
    }

    pub fn run_full(
        &self,
        ask: &dyn Fn(&str, &str) -> String,
        privileged: &dyn Fn(&str) -> Result<(), String>,
        probe: &dyn Probe,
        preset: Option<PathBuf>,
    ) -> Result<u8, String> {
        let say = |text: &str| self.said.borrow_mut().push(text.to_string());
        let options = Options {
            home: self.home.clone(),
            managed: self.managed.clone(),
            program: Some(self.program.clone()),
            guard: Some(self.guard.clone()),
            scanner: Some(self.scanner.clone()),
            owner: None,
            ask,
            say: &say,
            privileged,
            fetch: &no_fetch,
            probe,
            system: System::current(),
            preset,
            act: &no_act,
            apps: false,
        };
        init::run(&options)
    }

    pub fn install(&self) -> u8 {
        self.run_with(
            &|question, default| self.answer(question, default, "yes"),
            &plain,
        )
        .unwrap()
    }

    pub fn new_program(&self, text: &str) {
        script(&self.program, &format!("#!/bin/sh\necho {text}\n"));
    }

    pub fn layout(&self) -> Layout {
        Layout::new(&self.home, &self.vault, &self.managed)
    }

    pub fn current(&self) -> String {
        fs::canonicalize(self.layout().current()).map_or_else(
            |_| String::new(),
            |path| path.file_name().unwrap().to_string_lossy().to_string(),
        )
    }

    pub fn protected_version(&self) -> String {
        fs::read_to_string(self.managed.join("cervello/version"))
            .unwrap_or_default()
            .trim()
            .to_string()
    }
}

pub fn agreed() -> Asked<'static> {
    Asked {
        privileged: &plain,
        say: &|_| {},
        ask: &|_, _| "yes".to_string(),
    }
}
