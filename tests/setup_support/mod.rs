#![allow(dead_code)]

use std::cell::RefCell;
use std::fs;
use std::path::Path;

use cervello::setup::{self, Asked, Runner};

use crate::module_support::Home;

pub struct Recorder {
    pub calls: RefCell<Vec<String>>,
    pub missing: Vec<&'static str>,
    pub diff: String,
    pub failing: Option<&'static str>,
    pub home: std::path::PathBuf,
    pub managed: Option<String>,
    pub replies: Vec<(&'static str, &'static str)>,
}

impl Recorder {
    pub fn new(home: &Path) -> Recorder {
        Recorder {
            calls: RefCell::new(Vec::new()),
            missing: Vec::new(),
            diff: String::new(),
            failing: None,
            home: home.to_path_buf(),
            managed: None,
            replies: Vec::new(),
        }
    }

    fn line(program: &str, args: &[String]) -> String {
        format!("{program} {}", args.join(" "))
    }

    pub fn calls(&self) -> Vec<String> {
        self.calls.borrow().clone()
    }
}

impl Runner for Recorder {
    fn output(&self, program: &str, args: &[String]) -> Result<String, String> {
        let line = Recorder::line(program, args);
        self.calls.borrow_mut().push(line.clone());
        if self.missing.iter().any(|gone| line.contains(gone)) {
            return Err(format!("{line} failed"));
        }
        if let Some((_, reply)) = self.replies.iter().find(|(asked, _)| line.contains(asked)) {
            return Ok(reply.to_string());
        }
        if line.contains("chezmoi diff") {
            return Ok(self.diff.clone());
        }
        if line.contains("chezmoi managed") {
            if let Some(managed) = &self.managed {
                return Ok(managed.clone());
            }
            return Ok(format!("{}\n", self.home.join(".zshrc").display()));
        }
        Ok(String::new())
    }

    fn shown(&self, program: &str, args: &[String]) -> Result<(), String> {
        let line = Recorder::line(program, args);
        self.calls.borrow_mut().push(line.clone());
        if self.failing.is_some_and(|word| line.contains(word)) {
            return Err(format!("{line} failed"));
        }
        if line.contains("chezmoi apply") {
            fs::write(self.home.join(".zshrc"), "from dotfiles\n").unwrap();
        }
        Ok(())
    }
}

pub fn run(
    home: &Home,
    runner: &Recorder,
    answer: &str,
    groups: &[&str],
) -> (Result<u8, String>, String) {
    run_on(home, runner, answer, groups, "none")
}

pub fn run_on(
    home: &Home,
    runner: &Recorder,
    answer: &str,
    groups: &[&str],
    system: &str,
) -> (Result<u8, String>, String) {
    let said = RefCell::new(Vec::new());
    let say = |text: &str| said.borrow_mut().push(text.to_string());
    let ask = |question: &str, _: &str| {
        said.borrow_mut().push(question.to_string());
        answer.to_string()
    };
    let asked = Asked {
        say: &say,
        ask: &ask,
        stamp: "100",
        system,
    };
    let chosen: Vec<String> = groups.iter().map(ToString::to_string).collect();
    let result = setup::run(&home.layout, &home.release, &chosen, runner, &asked);
    (result, said.borrow().join("\n"))
}

pub fn undo(home: &Home, answer: &str) -> (Result<u8, String>, String) {
    let said = RefCell::new(Vec::new());
    let say = |text: &str| said.borrow_mut().push(text.to_string());
    let ask = |_: &str, _: &str| answer.to_string();
    let asked = Asked {
        say: &say,
        ask: &ask,
        stamp: "200",
        system: "none",
    };
    let result = setup::undo(&home.layout, &asked);
    (result, said.borrow().join("\n"))
}
