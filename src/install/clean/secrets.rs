use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use cervello_core::models::Layout;

const LIMIT: Duration = Duration::from_secs(10);

fn holds_secret(program: &Path, text: &[u8]) -> Result<bool, String> {
    let mut child = Command::new(program)
        .arg("stdin")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("the secret scanner did not start, {error}"))?;
    if let Some(mut input) = child.stdin.take() {
        let _ = input.write_all(text);
    }
    let started = Instant::now();
    loop {
        if let Some(status) = child.try_wait().map_err(|error| error.to_string())? {
            return match status.code() {
                Some(0) => Ok(false),
                Some(1) => Ok(true),
                other => Err(format!("the secret scanner ended with {other:?}")),
            };
        }
        if started.elapsed() > LIMIT {
            let _ = child.kill();
            let _ = child.wait();
            return Err("the secret scanner took longer than ten seconds".to_string());
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn files(path: &Path, found: &mut Vec<PathBuf>) -> Result<(), String> {
    let meta = fs::symlink_metadata(path)
        .map_err(|error| format!("{} cannot be read, {error}", path.display()))?;
    if meta.file_type().is_symlink() {
        return Ok(());
    }
    if meta.is_dir() {
        for entry in fs::read_dir(path)
            .map_err(|error| format!("{} cannot be read, {error}", path.display()))?
        {
            let entry = entry.map_err(|error| error.to_string())?;
            files(&entry.path(), found)?;
        }
        return Ok(());
    }
    found.push(path.to_path_buf());
    Ok(())
}

pub fn found_in(layout: &Layout, path: &Path, text: Option<&str>) -> Result<Vec<PathBuf>, String> {
    let program = layout.cervello_root().join("bin").join("betterleaks");
    if let Some(text) = text {
        let found = holds_secret(&program, text.as_bytes())?;
        return Ok(if found {
            vec![path.to_path_buf()]
        } else {
            Vec::new()
        });
    }
    let mut all = Vec::new();
    files(path, &mut all)?;
    let mut found = Vec::new();
    for file in all {
        let bytes = fs::read(&file)
            .map_err(|error| format!("{} cannot be read, {error}", file.display()))?;
        if holds_secret(&program, &bytes)? {
            found.push(file);
        }
    }
    Ok(found)
}
