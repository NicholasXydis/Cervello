use std::path::PathBuf;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("{}:1 missing policy file, restore it from the release", .0.display())]
    MissingPolicy(PathBuf),
    #[error("{}:1 cannot be read, {source}", path.display())]
    Read {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("{}:1 cannot be written, {source}", path.display())]
    Write {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("{}:1 is not valid TOML, {message}", path.display())]
    Toml { path: PathBuf, message: String },
    #[error("{}:1 cannot be saved as JSON, {message}", path.display())]
    Json { path: PathBuf, message: String },
    #[error("{}:1 git could not list the files, {message}", path.display())]
    Git { path: PathBuf, message: String },
    #[error("{what} is not built yet for {system}, it arrives in phase 1b")]
    NotBuiltYet { what: String, system: String },
}

pub type Result<T> = std::result::Result<T, CoreError>;
