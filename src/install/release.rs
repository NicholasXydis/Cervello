use std::fs;
use std::path::{Path, PathBuf};

use cervello_core::models::Layout;
use sha2::{Digest, Sha256};

include!(concat!(env!("OUT_DIR"), "/release_files.rs"));

pub fn files_under(prefix: &str) -> impl Iterator<Item = (&'static str, &'static [u8])> + '_ {
    FILES
        .iter()
        .copied()
        .filter(move |(path, _)| path.starts_with(prefix))
}

pub fn release_id(program: &[u8]) -> String {
    let mut hasher = Sha256::new();
    for (path, bytes) in FILES {
        hasher.update(path.as_bytes());
        hasher.update([0]);
        hasher.update(bytes);
    }
    hasher.update(b"bin/cervello");
    hasher.update([0]);
    hasher.update(program);
    hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>()[..12]
        .to_string()
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    fs::write(path, bytes)
        .map_err(|error| format!("{}:1 cannot be written, {error}", path.display()))
}

pub fn place(layout: &Layout, program: &Path) -> Result<PathBuf, String> {
    let bytes = fs::read(program)
        .map_err(|error| format!("{}:1 cannot be read, {error}", program.display()))?;
    let name = release_id(&bytes);
    let target = layout.releases().join(&name);
    if target.exists() {
        return Ok(target);
    }
    let temporary = layout.releases().join(format!(".{name}.tmp"));
    let _ = fs::remove_dir_all(&temporary);
    for (path, content) in FILES {
        write(&temporary.join(path), content)?;
    }
    write(&temporary.join("bin").join("cervello"), &bytes)?;
    super::tools::executable(&temporary.join("bin").join("cervello"))?;
    fs::rename(&temporary, &target).map_err(|error| error.to_string())?;
    Ok(target)
}

#[cfg(unix)]
pub fn switch(link: &Path, target: &Path) -> Result<(), String> {
    let temporary = link.with_file_name(format!(
        "{}.new",
        link.file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().to_string())
    ));
    let _ = fs::remove_file(&temporary);
    std::os::unix::fs::symlink(target, &temporary).map_err(|error| error.to_string())?;
    fs::rename(&temporary, link).map_err(|error| error.to_string())
}

#[cfg(not(unix))]
pub fn switch(_link: &Path, _target: &Path) -> Result<(), String> {
    cervello_core::platform::require_built(
        cervello_core::platform::System::current(),
        "the release switch",
    )
    .map_err(|error| error.to_string())
}

pub fn live(layout: &Layout) -> Option<PathBuf> {
    fs::canonicalize(layout.current()).ok()
}

pub fn activate(layout: &Layout, target: &Path) -> Result<(), String> {
    if let Some(current) = live(layout).filter(|current| current != target) {
        fs::write(
            layout.releases().join("previous"),
            current.to_string_lossy().as_bytes(),
        )
        .map_err(|error| error.to_string())?;
    }
    switch(&layout.current(), target)
}

pub fn which(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|folder| folder.join(name))
        .find(|candidate| candidate.is_file())
}
