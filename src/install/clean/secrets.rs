use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use cervello_core::models::Layout;

const LIMIT: Duration = Duration::from_secs(10);

enum Input<'a> {
    Text(&'a [u8]),
    File(&'a Path),
}

fn holds_secret(program: &Path, input: Input<'_>) -> Result<bool, String> {
    let mut child = Command::new(program)
        .arg("stdin")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("the secret scanner did not start, {error}"))?;
    let started = Instant::now();
    let feeder = child.stdin.take().map(|mut pipe| {
        let source = match input {
            Input::Text(text) => Ok(text.to_vec()),
            Input::File(path) => Err(path.to_path_buf()),
        };
        std::thread::spawn(move || match source {
            Ok(text) => pipe.write_all(&text).map_err(|error| error.to_string()),
            Err(path) => feed(&path, &mut pipe),
        })
    });
    loop {
        if let Some(status) = child.try_wait().map_err(|error| error.to_string())? {
            if let Some(feeder) = feeder
                && let Ok(Err(error)) = feeder.join()
                && error.contains("cannot be read")
            {
                return Err(error);
            }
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

fn feed(path: &Path, pipe: &mut impl Write) -> Result<(), String> {
    let unreadable = |error: std::io::Error| format!("{} cannot be read, {error}", path.display());
    let mut file = fs::File::open(path).map_err(unreadable)?;
    let mut chunk = vec![0; 65536];
    loop {
        let count = std::io::Read::read(&mut file, &mut chunk).map_err(unreadable)?;
        if count == 0 || pipe.write_all(&chunk[..count]).is_err() {
            return Ok(());
        }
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
    if meta.is_file() {
        found.push(path.to_path_buf());
    }
    Ok(())
}

pub fn found_in(layout: &Layout, path: &Path, text: Option<&str>) -> Result<Vec<PathBuf>, String> {
    let program = layout
        .cervello_root()
        .join("bin")
        .join(cervello_core::files::SCANNER);
    if let Some(text) = text {
        let found = holds_secret(&program, Input::Text(text.as_bytes()))?;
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
        if holds_secret(&program, Input::File(&file))? {
            found.push(file);
        }
    }
    Ok(found)
}
