use std::fs;
use std::path::PathBuf;

use cervello_core::models::Layout;

fn rules_file(layout: &Layout) -> PathBuf {
    layout.preset().join("rules").join("owner.md")
}

fn file_lines(layout: &Layout) -> Result<Vec<String>, String> {
    let path = rules_file(layout);
    match fs::read_to_string(&path) {
        Ok(text) => Ok(text.lines().map(str::to_string).collect()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(format!("{}:1 cannot be read, {error}", path.display())),
    }
}

fn rules_of(lines: &[String]) -> Vec<(usize, String)> {
    lines
        .iter()
        .enumerate()
        .filter_map(|(at, line)| line.strip_prefix("- ").map(|rule| (at, rule.to_string())))
        .collect()
}

fn save(layout: &Layout, lines: &[String]) -> Result<(), String> {
    let text: String = lines.iter().map(|line| format!("{line}\n")).collect();
    cervello_core::files::atomic_write(&rules_file(layout), &text)
        .map_err(|error| error.to_string())
}

fn one_line(line: &str) -> Result<&str, String> {
    let line = line.trim();
    if line.is_empty() || line.contains(['\n', '\r']) {
        Err("A rule is one line of text".to_string())
    } else {
        Ok(line)
    }
}

pub fn run(layout: &Layout, words: &[&str]) -> Result<String, String> {
    let usage = "Use cervello rules list, rules add \"<line>\" or rules remove <number>";
    let mut lines = file_lines(layout)?;
    let rules = rules_of(&lines);
    match words {
        [] | ["list"] if rules.is_empty() => Ok("You have no rules of your own yet".to_string()),
        [] | ["list"] => Ok(rules
            .iter()
            .enumerate()
            .map(|(number, (_, rule))| format!("{}. {rule}", number + 1))
            .collect::<Vec<_>>()
            .join("\n")),
        ["add", line] => {
            let line = one_line(line)?;
            if rules.iter().any(|(_, known)| known == line) {
                return Ok("That rule is already there, nothing changed".to_string());
            }
            lines.push(format!("- {line}"));
            save(layout, &lines)?;
            Ok(format!("Rule {} added", rules.len() + 1))
        }
        ["remove", number] => {
            let at: usize = number
                .parse()
                .ok()
                .filter(|at| *at >= 1 && *at <= rules.len())
                .ok_or_else(|| format!("{number} is not a rule number. {usage}"))?;
            let (index, gone) = rules[at - 1].clone();
            lines.remove(index);
            save(layout, &lines)?;
            Ok(format!("Removed rule {at}, {gone}"))
        }
        _ => Err(usage.to_string()),
    }
}

pub fn add_all(layout: &Layout, new: &[String]) -> Result<usize, String> {
    let mut lines = file_lines(layout)?;
    let mut known: Vec<String> = rules_of(&lines).into_iter().map(|(_, rule)| rule).collect();
    let mut added = 0;
    for line in new {
        if let Ok(line) = one_line(line)
            && !known.iter().any(|rule| rule == line)
        {
            lines.push(format!("- {line}"));
            known.push(line.to_string());
            added += 1;
        }
    }
    if added > 0 {
        save(layout, &lines)?;
    }
    Ok(added)
}
