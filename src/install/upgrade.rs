use std::path::Path;
use std::process::Command;

pub fn wheel(path: &Path) -> Result<(), String> {
    let name = path
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().to_string());
    if !path.is_file() || !name.starts_with("cervello-") || !name.ends_with(".whl") {
        return Err(format!(
            "{} is not a Cervello wheel. Build one with maturin build --release and give the file in target/wheels",
            path.display()
        ));
    }
    Ok(())
}

pub fn run(
    path: &Path,
    ask: &dyn Fn(&str, &str) -> String,
    say: &dyn Fn(&str),
    program: super::init::Act,
) -> Result<u8, String> {
    wheel(path)?;
    say(&format!(
        "This installs {} as your cervello program with uv, then runs cervello init from it. That init checks the new guard, shows every change and asks before anything goes live",
        path.display()
    ));
    let answer = ask("Upgrade, yes or no", "no");
    if !matches!(answer.trim().to_lowercase().as_str(), "y" | "yes") {
        say("Nothing changed");
        return Ok(1);
    }
    let shown = path.to_string_lossy().to_string();
    program("uv", &["tool", "install", "--force", &shown])
        .map_err(|error| format!("uv could not install the wheel, {error}. Nothing changed"))?;
    match program("cervello", &["init"]) {
        Ok(()) => Ok(0),
        Err(error) => Err(format!(
            "the new cervello init did not finish, {error}. The release that was live stays live. To go back to the old program too, reinstall its wheel with uv tool install --force"
        )),
    }
}

pub fn launch(program: &str, args: &[&str]) -> Result<(), String> {
    let status = Command::new(program)
        .args(args)
        .status()
        .map_err(|error| format!("{program} did not start, {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{program} stopped with an error"))
    }
}
