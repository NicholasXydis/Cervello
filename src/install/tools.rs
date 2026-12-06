use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use cervello_core::files::file_hash;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct Tools {
    pub tool: Vec<Tool>,
}

#[derive(Debug, Deserialize)]
pub struct Tool {
    pub name: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub sha256: String,
    #[serde(default)]
    pub platform: String,
}

pub fn entry<'a>(tools: &'a Tools, name: &str) -> Result<&'a Tool, String> {
    tools
        .tool
        .iter()
        .find(|tool| tool.name == name)
        .ok_or_else(|| format!("policy/tools.toml:1 has no {name} entry"))
}

pub fn here() -> String {
    let system = match std::env::consts::OS {
        "macos" => "darwin",
        other => other,
    };
    let chip = match std::env::consts::ARCH {
        "aarch64" => "arm64",
        "x86_64" => "x64",
        other => other,
    };
    format!("{system}-{chip}")
}

pub fn entry_for<'a>(tools: &'a Tools, name: &str, platform: &str) -> Result<&'a Tool, String> {
    tools
        .tool
        .iter()
        .find(|tool| tool.name == name && (tool.platform.is_empty() || tool.platform == platform))
        .ok_or_else(|| {
            format!("policy/tools.toml:1 has no {name} for {platform}, so this system is not supported yet")
        })
}

pub fn starts(path: &Path) -> Result<(), String> {
    let ran = Command::new(path)
        .arg("version")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
    match ran {
        Ok(status) if status.success() => Ok(()),
        Ok(_) => Err(format!("{} does not run on this system", path.display())),
        Err(error) => Err(format!(
            "{} does not start on this system, {error}",
            path.display()
        )),
    }
}

pub fn download(url: &str, target: &Path) -> Result<(), String> {
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let status = Command::new("curl")
        .args([
            "--fail",
            "--silent",
            "--show-error",
            "--location",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--max-time",
            "120",
            "--output",
        ])
        .arg(target)
        .arg(url)
        .status()
        .map_err(|error| format!("curl did not start, {error}"))?;
    if !status.success() {
        let _ = fs::remove_file(target);
        return Err(format!(
            "{url} could not be downloaded, check the network and try again"
        ));
    }
    Ok(())
}

pub fn verify(path: &Path, expected: &str) -> Result<(), String> {
    let found = file_hash(path).map_err(|error| error.to_string())?;
    if found != expected {
        let _ = fs::remove_file(path);
        return Err(format!(
            "{}:1 checksum {found} does not match tools.toml, nothing was installed",
            path.display()
        ));
    }
    Ok(())
}

fn find(folder: &Path, member: &str) -> Option<PathBuf> {
    for entry in fs::read_dir(folder).ok()?.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if let Some(found) = find(&path, member) {
                return Some(found);
            }
        } else if entry.file_name() == member {
            return Some(path);
        }
    }
    None
}

pub fn unpack(archive: &Path, member: &str, folder: &Path) -> Result<PathBuf, String> {
    let scratch = folder.join(".unpack");
    let _ = fs::remove_dir_all(&scratch);
    fs::create_dir_all(&scratch).map_err(|error| error.to_string())?;
    let zipped = archive.extension().is_some_and(|kind| kind == "zip");
    let status = Command::new("tar")
        .arg(if zipped { "-xf" } else { "-xzf" })
        .arg(archive)
        .arg("-C")
        .arg(&scratch)
        .status()
        .map_err(|error| format!("tar did not start, {error}"))?;
    let found = status.success().then(|| find(&scratch, member)).flatten();
    let result = match found {
        Some(path) => {
            let target = folder.join(member);
            fs::copy(&path, &target)
                .map_err(|error| error.to_string())
                .and_then(|_| executable(&target))
                .map(|()| target)
        }
        None => Err(format!(
            "{}:1 has no {member}, check the url in tools.toml",
            archive.display()
        )),
    };
    let _ = fs::remove_dir_all(&scratch);
    result
}

#[cfg(unix)]
pub fn executable(path: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).map_err(|error| error.to_string())
}

#[cfg(not(unix))]
pub fn executable(_path: &Path) -> Result<(), String> {
    Ok(())
}

pub fn betterleaks(
    tools: &Tools,
    base: &Path,
    fetch: &dyn Fn(&str, &Path) -> Result<(), String>,
) -> Result<PathBuf, String> {
    let item = entry_for(tools, "betterleaks", &here())?;
    let folder = base
        .join("tools")
        .join(format!("betterleaks-{}-{}", item.version, here()));
    let archive = folder.join(if item.url.ends_with(".zip") {
        "betterleaks.zip"
    } else {
        "betterleaks.tar.gz"
    });
    if !archive.exists() {
        fetch(&item.url, &archive)?;
    }
    verify(&archive, &item.sha256)?;
    let program = unpack(&archive, cervello_core::files::SCANNER, &folder)?;
    starts(&program)?;
    Ok(program)
}
