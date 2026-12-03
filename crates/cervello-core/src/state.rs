use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::errors::{CoreError, Result};
use crate::files;

pub struct State {
    dir: PathBuf,
}

impl State {
    pub fn new(dir: impl Into<PathBuf>) -> State {
        State { dir: dir.into() }
    }

    pub fn path(&self, kind: &str, session: &str) -> PathBuf {
        self.dir
            .join(safe(kind))
            .join(format!("{}.json", safe(session)))
    }

    fn lock(&self, kind: &str, session: &str) -> PathBuf {
        self.dir
            .join(safe(kind))
            .join(format!(".{}.lock", safe(session)))
    }

    pub fn read<T: DeserializeOwned>(&self, kind: &str, session: &str) -> Option<T> {
        let text = fs::read_to_string(self.path(kind, session)).ok()?;
        serde_json::from_str(&text).ok()
    }

    pub fn write<T: Serialize>(&self, kind: &str, session: &str, value: &T) -> Result<()> {
        let path = self.path(kind, session);
        let text = to_json(&path, value)?;
        files::with_lock(&self.lock(kind, session), || {
            files::atomic_write(&path, &text)
        })
    }

    pub fn update<T, F>(&self, kind: &str, session: &str, change: F) -> Result<T>
    where
        T: Serialize + DeserializeOwned,
        F: FnOnce(Option<T>) -> T,
    {
        let path = self.path(kind, session);
        files::with_lock(&self.lock(kind, session), || {
            let next = change(self.read(kind, session));
            files::atomic_write(&path, &to_json(&path, &next)?)?;
            Ok(next)
        })
    }

    pub fn remove(&self, kind: &str, session: &str) -> Result<()> {
        let path = self.path(kind, session);
        files::with_lock(&self.lock(kind, session), || match fs::remove_file(&path) {
            Err(source) if source.kind() != std::io::ErrorKind::NotFound => Err(CoreError::Write {
                path: path.clone(),
                source,
            }),
            _ => Ok(()),
        })
    }
}

fn to_json<T: Serialize>(path: &Path, value: &T) -> Result<String> {
    serde_json::to_string(value).map_err(|error| CoreError::Json {
        path: path.to_path_buf(),
        message: error.to_string(),
    })
}

pub fn safe(session: &str) -> String {
    let kept: String = session
        .chars()
        .filter(|char| char.is_alphanumeric() || *char == '-')
        .collect();
    if kept.is_empty() {
        "none".to_string()
    } else {
        kept
    }
}
