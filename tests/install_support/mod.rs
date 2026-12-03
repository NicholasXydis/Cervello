#![allow(dead_code)]

use std::cell::RefCell;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use cervello::install::init::{self, Options};
use cervello_core::models::Layout;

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
        script(&setup.guard, "#!/bin/sh\nexit 2\n");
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
