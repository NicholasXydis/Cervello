use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn skills() -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = fs::read_dir("skills")
        .unwrap()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();
    found.sort();
    found
}

fn paths(text: &str, prefix: &str) -> Vec<String> {
    text.match_indices(prefix)
        .map(|(at, _)| {
            text[at + prefix.len()..]
                .chars()
                .take_while(|char| !char.is_whitespace() && *char != '`')
                .collect::<String>()
        })
        .collect()
}

#[test]
fn t1_17_every_skill_has_a_valid_front_matter() {
    for skill in skills() {
        let text = fs::read_to_string(skill.join("SKILL.md")).unwrap();
        let name = skill.file_name().unwrap().to_string_lossy().to_string();
        let mut lines = text.lines();
        assert_eq!(lines.next(), Some("---"), "{name}");
        assert_eq!(
            lines.next(),
            Some(format!("name: {name}").as_str()),
            "{name}"
        );
        let description = lines
            .next()
            .and_then(|line| line.strip_prefix("description: "))
            .unwrap_or_default();
        assert!(description.len() > 40, "{name}");
        assert_eq!(lines.next(), Some("---"), "{name}");
    }
}

#[test]
fn every_path_a_skill_names_exists() {
    for skill in skills() {
        let text = fs::read_to_string(skill.join("SKILL.md")).unwrap();
        for relative in paths(&text, "~/.cervello/releases/current/") {
            assert!(
                Path::new(&relative).exists(),
                "{} names {relative}",
                skill.display()
            );
        }
        for relative in paths(&text, "~/.claude/skills/") {
            assert!(
                Path::new("skills").join(&relative).exists(),
                "{} names {relative}",
                skill.display()
            );
        }
    }
}

#[test]
fn skill_scripts_compile_where_python_is_present() {
    if Command::new("python3").arg("--version").output().is_err() {
        return;
    }
    for skill in skills() {
        for entry in fs::read_dir(&skill)
            .unwrap()
            .flatten()
            .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "py"))
        {
            let status = Command::new("python3")
                .args(["-I", "-m", "py_compile"])
                .arg(entry.path())
                .status()
                .unwrap();
            assert!(status.success(), "{}", entry.path().display());
        }
    }
}
