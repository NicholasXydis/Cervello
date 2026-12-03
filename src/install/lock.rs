use std::fs::{self, File, OpenOptions, TryLockError};
use std::path::{Path, PathBuf};

pub fn path(home: &Path) -> PathBuf {
    home.join(".cervello").join(".install.lock")
}

fn open(home: &Path) -> Result<File, String> {
    let lock = path(home);
    if let Some(parent) = lock.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("{} cannot be made, {error}", parent.display()))?;
    }
    OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(&lock)
        .map_err(|error| format!("{} cannot be opened, {error}", lock.display()))
}

pub fn exclusive<T>(home: &Path, work: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    let file = open(home)?;
    match file.try_lock() {
        Ok(()) => {}
        Err(TryLockError::WouldBlock) => {
            return Err(
                "another cervello init, upgrade, rollback or uninstall is running. Let it finish, then try again"
                    .to_string(),
            );
        }
        Err(TryLockError::Error(error)) => return Err(error.to_string()),
    }
    let result = work();
    let _ = file.unlock();
    result
}
