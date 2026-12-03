use std::fs;
use std::path::{Path, PathBuf};

use cervello_core::models::Layout;

use super::repos::{self, Registry};

pub fn folders(home: &Path, extra: &[PathBuf]) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = Vec::new();
    for folder in repos::FOLDERS
        .iter()
        .map(|name| home.join(name))
        .chain(extra.iter().cloned())
    {
        if let Ok(real) = fs::canonicalize(&folder)
            && real.is_dir()
            && !found.contains(&real)
        {
            found.push(real);
        }
    }
    found
}

fn children(folder: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_dir()
                && !path
                    .file_name()
                    .is_some_and(|name| name.to_string_lossy().starts_with('.'))
        })
        .collect();
    found.sort();
    found
}

pub fn repositories(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for child in children(folder) {
        if child.join(".git").exists() {
            found.push(child);
        } else {
            found.extend(
                children(&child)
                    .into_iter()
                    .filter(|inner| inner.join(".git").exists()),
            );
        }
    }
    found
}

pub enum Remote {
    None,
    Urls(Vec<String>),
    Unreadable,
}

pub fn remotes(repo: &Path) -> Remote {
    let git = repo.join(".git");
    if !git.is_dir() {
        return Remote::Unreadable;
    }
    let Ok(text) = fs::read_to_string(git.join("config")) else {
        return Remote::Unreadable;
    };
    let mut inside = false;
    let mut urls = Vec::new();
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            inside = line.starts_with("[remote ");
        } else if inside
            && let Some((key, value)) = line.split_once('=')
            && key.trim().eq_ignore_ascii_case("url")
        {
            urls.push(value.trim().trim_matches('"').to_string());
        }
    }
    if urls.is_empty() {
        Remote::None
    } else {
        Remote::Urls(urls)
    }
}

pub fn owner(url: &str) -> Option<String> {
    let (scheme, rest) = match url.split_once("://") {
        Some((scheme, rest)) => (scheme, rest),
        None if url.starts_with('/') || url.starts_with('.') || url.starts_with('~') => {
            return None;
        }
        None => ("ssh", url),
    };
    if scheme == "file" {
        return None;
    }
    let rest = rest.split_once('@').map_or(rest, |(_, rest)| rest);
    let (_, path) = rest.split_once([':', '/'])?;
    let mut parts = path.split('/').filter(|part| !part.is_empty());
    let first = parts.next()?;
    let port = scheme != "ssh" || url.contains("://");
    let found = if port
        && first.chars().all(|char| char.is_ascii_digit())
        && rest.contains(&format!(":{first}"))
    {
        parts.next()?
    } else {
        first
    };
    Some(found.to_lowercase())
}

pub fn proposed(repo: &Path, accounts: &[String]) -> &'static str {
    match remotes(repo) {
        Remote::None => "own",
        Remote::Unreadable => "unknown",
        Remote::Urls(urls) => {
            let yours = urls
                .iter()
                .all(|url| owner(url).is_some_and(|owner| accounts.contains(&owner)));
            if yours { "own" } else { "unknown" }
        }
    }
}

pub fn fresh(layout: &Layout, registry: &Registry, folders: &[PathBuf]) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = Vec::new();
    for repo in folders.iter().flat_map(|folder| repositories(folder)) {
        if !found.contains(&repo) && !repos::listed(layout, registry, &repo) {
            found.push(repo);
        }
    }
    found
}
