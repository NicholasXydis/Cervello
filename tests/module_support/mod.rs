#![allow(dead_code)]

use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};

use cervello::modules::{self, Asked, sync};
use cervello_core::models::Layout;

pub const GOOD: &str = "name = \"demo\"\nversion = \"1\"\nkind = \"stack\"\nstate = \"in\"\ndetect = [\"demo.toml\"]\npaths = [\"**/*.demo\"]\ncheck = \"demo check\"\nrules = \"rules.md\"\n";

pub struct Home {
    pub _folder: tempfile::TempDir,
    pub layout: Layout,
    pub release: PathBuf,
}

impl Home {
    pub fn new() -> Home {
        let folder = tempfile::tempdir().unwrap();
        let layout = Layout::new(
            folder.path().join("home"),
            folder.path().join("vault"),
            folder.path().join("managed"),
        );
        fs::create_dir_all(layout.state()).unwrap();
        fs::create_dir_all(layout.preset()).unwrap();
        Home {
            _folder: folder,
            layout,
            release: PathBuf::from(env!("CARGO_MANIFEST_DIR")),
        }
    }

    pub fn run(
        &self,
        answer: &str,
        work: impl Fn(&Layout, &Path, &Asked) -> Result<u8, String>,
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
            stamp: "test",
        };
        let result = work(&self.layout, &self.release, &asked);
        (result, said.borrow().join("\n"))
    }

    pub fn add(&self, name: &str) -> String {
        let (result, said) = self.run("y", |layout, release, asked| {
            modules::add(layout, release, name, asked)
        });
        assert_eq!(result, Ok(0), "{said}");
        said
    }

    pub fn sheet(&self, name: &str) -> PathBuf {
        sync::rules_folder(&self.layout).join(format!("{name}.md"))
    }
}
