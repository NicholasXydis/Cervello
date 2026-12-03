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
    if whole(&target, &bytes) {
        return Ok(target);
    }
    let temporary = layout.releases().join(format!(".{name}.tmp"));
    let _ = fs::remove_dir_all(&temporary);
    for (path, content) in FILES {
        write(&temporary.join(path), content)?;
    }
    write(&temporary.join("bin").join("cervello"), &bytes)?;
    super::tools::executable(&temporary.join("bin").join("cervello"))?;
    if target.exists() {
        let damaged = layout.releases().join(format!(".{name}.damaged"));
        let _ = fs::remove_dir_all(&damaged);
        fs::rename(&target, &damaged).map_err(|error| error.to_string())?;
        fs::rename(&temporary, &target).map_err(|error| error.to_string())?;
        let _ = fs::remove_dir_all(&damaged);
        return Ok(target);
    }
    fs::rename(&temporary, &target).map_err(|error| error.to_string())?;
    Ok(target)
}

pub fn whole(target: &Path, program: &[u8]) -> bool {
    target.is_dir()
        && fs::read(target.join("bin").join("cervello")).is_ok_and(|found| found == program)
        && FILES
            .iter()
            .all(|(path, content)| fs::read(target.join(path)).is_ok_and(|found| found == *content))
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
    let record = layout.releases().join("previous");
    let Some(current) = live(layout).filter(|current| current != target) else {
        return switch(&layout.current(), target);
    };
    let waiting = layout.releases().join(".previous.new");
    fs::write(&waiting, current.to_string_lossy().as_bytes()).map_err(|error| error.to_string())?;
    if let Err(error) = switch(&layout.current(), target) {
        let _ = fs::remove_file(&waiting);
        return Err(error);
    }
    fs::rename(&waiting, &record).map_err(|error| error.to_string())
}

pub fn running() -> Result<PathBuf, String> {
    std::env::current_exe()
        .and_then(fs::canonicalize)
        .map_err(|error| format!("the running cervello program cannot be found, {error}"))
}

pub fn beside(program: &Path, name: &str) -> PathBuf {
    program.with_file_name(format!("{name}{}", std::env::consts::EXE_SUFFIX))
}

pub fn which(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .filter(|folder| folder.is_absolute())
        .map(|folder| folder.join(name))
        .find(|candidate| runnable(candidate))
}

#[cfg(unix)]
pub fn runnable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    fs::metadata(path).is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
pub fn runnable(path: &Path) -> bool {
    path.is_file()
}
