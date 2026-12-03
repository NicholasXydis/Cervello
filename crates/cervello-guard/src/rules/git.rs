use crate::decision::Decision;
use crate::policy::GuardPolicy;
use crate::shell::Part;

const FORMS: &str = "status, diff, log, show, blame, ls-files, rev-parse, describe, cat-file, grep, shortlog, remote -v, config --get and branch listing";

fn deny(reason: String) -> Option<Decision> {
    Some(Decision::deny("G4", reason))
}

pub fn check(part: &Part, policy: &GuardPolicy) -> Option<Decision> {
    if part.name().to_lowercase() != "git" {
        return None;
    }
    if part.assigns {
        return deny("git runs with nothing set in front of it, since a variable can make git run another program".to_string());
    }
    let args = part.argv.get(1..).unwrap_or_default();
    let Some(sub) = args.first() else {
        return deny(format!(
            "git needs a subcommand. Agents may run git {FORMS}"
        ));
    };
    if sub.starts_with('-') {
        return deny(format!(
            "git global options such as {sub} are not allowed. Agents may run git {FORMS}"
        ));
    }
    if !policy.git.allowed.contains(sub) {
        return deny(format!(
            "git {sub} is not on the read list. Agents may run git {FORMS}. The owner does every git write"
        ));
    }
    let specs = policy.git.flags.get(sub).cloned().unwrap_or_default();
    let (used, positionals) = match read_args(&args[1..], &specs) {
        Ok(found) => found,
        Err(flag) => {
            return deny(format!(
                "git {sub} does not allow {flag}. Each read command has its own list of allowed flags"
            ));
        }
    };
    shape(sub, &used, &positionals, policy)
}

fn shape(
    sub: &str,
    used: &[String],
    positionals: &[String],
    policy: &GuardPolicy,
) -> Option<Decision> {
    if let Some(required) = policy.git.required.get(sub) {
        if !used.iter().any(|flag| required.contains(flag)) {
            return deny(format!(
                "git {sub} runs only as {sub} {}",
                required.join(" or ")
            ));
        }
        if !positionals.is_empty() {
            return deny(format!(
                "git {sub} takes nothing more here, so it cannot change anything"
            ));
        }
    }
    let listing = used.iter().any(|flag| policy.git.list_flags.contains(flag));
    if sub == "branch" && !positionals.is_empty() && !listing {
        return deny(
            "git branch with a name makes a branch. Use git branch --list to search".to_string(),
        );
    }
    None
}

fn spec(specs: &[String], flag: &str, suffix: &str) -> bool {
    specs.contains(&format!("{flag}{suffix}"))
}

fn read_args(args: &[String], specs: &[String]) -> Result<(Vec<String>, Vec<String>), String> {
    let mut used = Vec::new();
    let mut positionals = Vec::new();
    let mut index = 0;
    while let Some(arg) = args.get(index) {
        index += 1;
        if arg == "--" {
            positionals.extend(args[index..].iter().cloned());
            break;
        }
        if let Some(long) = arg.strip_prefix("--") {
            let (name, value) = long
                .split_once('=')
                .map_or((long, None), |(name, value)| (name, Some(value)));
            let flag = format!("--{name}");
            let plain = spec(specs, &flag, "") && value.is_none();
            let optional = spec(specs, &flag, "?");
            let valued = spec(specs, &flag, "=");
            if !(plain || optional || valued) {
                return Err(flag);
            }
            if valued && !plain && !optional && value.is_none() {
                args.get(index).ok_or_else(|| flag.clone())?;
                index += 1;
            }
            used.push(flag);
        } else if arg.len() > 1 && arg.starts_with('-') {
            index += read_cluster(arg, args.get(index), specs, &mut used)?;
        } else {
            positionals.push(arg.clone());
        }
    }
    Ok((used, positionals))
}

fn read_cluster(
    arg: &str,
    next: Option<&String>,
    specs: &[String],
    used: &mut Vec<String>,
) -> Result<usize, String> {
    let letters = &arg[1..];
    if letters.chars().all(|char| char.is_ascii_digit()) && spec(specs, "-NUM", "") {
        used.push("-NUM".to_string());
        return Ok(0);
    }
    for (offset, letter) in letters.char_indices() {
        let flag = format!("-{letter}");
        let rest = &letters[offset + letter.len_utf8()..];
        used.push(flag.clone());
        if spec(specs, &flag, "=") {
            if rest.is_empty() {
                next.ok_or_else(|| flag.clone())?;
                return Ok(1);
            }
            return Ok(0);
        }
        if spec(specs, &flag, "?") {
            return Ok(0);
        }
        if !spec(specs, &flag, "") {
            return Err(flag);
        }
    }
    Ok(0)
}
