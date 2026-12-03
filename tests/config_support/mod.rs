#![allow(dead_code)]

use std::cell::RefCell;
use std::path::{Path, PathBuf};

use cervello::install::options::{self, Asked};
use cervello::install::switch;
use cervello_core::models::Layout;
use cervello_core::options::Source;
use toml::{Table, Value};

use super::install_support::{Setup, plain, refuse};

pub struct Case {
    pub setup: Setup,
    pub said: RefCell<Vec<String>>,
    pub admin: RefCell<usize>,
}

impl Case {
    pub fn new() -> Case {
        let setup = Setup::new();
        assert_eq!(setup.install(), 0);
        Case {
            setup,
            said: RefCell::new(Vec::new()),
            admin: RefCell::new(0),
        }
    }

    pub fn layout(&self) -> Layout {
        self.setup.layout()
    }

    pub fn home(&self) -> PathBuf {
        self.setup.home.clone()
    }

    pub fn all(&self) -> String {
        self.said.borrow().join("\n")
    }

    pub fn admin(&self) -> usize {
        *self.admin.borrow()
    }

    pub fn go_in(
        &self,
        cwd: &Path,
        words: &[&str],
        allow: bool,
        answer: &str,
    ) -> Result<String, String> {
        let privileged = |script: &str| {
            *self.admin.borrow_mut() += 1;
            if allow { plain(script) } else { refuse(script) }
        };
        let say = |text: &str| self.said.borrow_mut().push(text.to_string());
        let ask = |_: &str, _: &str| answer.to_string();
        let asked = Asked {
            privileged: &privileged,
            say: &say,
            ask: &ask,
            cwd,
        };
        if let ["preset", "use", name] = words {
            return switch::preset_use(&self.layout(), name, &asked).map(|code| code.to_string());
        }
        options::config(&self.layout(), words, &asked)
    }

    pub fn go(&self, words: &[&str]) -> Result<String, String> {
        self.go_in(&self.home(), words, true, "yes")
    }

    pub fn value_in(&self, cwd: &Path, key: &str, flags: Table) -> (Value, Source) {
        options::resolved(&self.layout(), cwd, flags)
            .unwrap()
            .values[key]
            .clone()
    }

    pub fn text_in(&self, cwd: &Path, key: &str, flags: Table) -> (String, Source) {
        let (value, source) = self.value_in(cwd, key, flags);
        (value.as_str().unwrap_or_default().to_string(), source)
    }

    pub fn text(&self, key: &str) -> String {
        self.text_in(&self.home(), key, Table::new()).0
    }
}
