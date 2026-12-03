use crate::context::{Context, Event};
use crate::decision::Decision;
use crate::policy::Cervello;
use crate::shell::{Part, Split};

pub fn check(event: &Event, ctx: &Context, command: &str, split: &Split) -> Vec<Decision> {
    let mut found = Vec::new();
    let mut spans = Vec::new();
    for part in &split.parts {
        if part.name().to_lowercase() != "cervello" {
            continue;
        }
        match verb(
            part,
            event,
            &ctx.policy.cervello,
            &ctx.policy.server.checks,
            split.plain,
        ) {
            Some(decision) if decision.kind == crate::decision::Kind::Deny => found.push(decision),
            other => {
                found.extend(other);
                if let Some(span) = part.name_span {
                    spans.push(span);
                }
            }
        }
    }
    if found
        .iter()
        .all(|decision| decision.kind != crate::decision::Kind::Deny)
        && !spans.is_empty()
    {
        found.push(rewrite(event, command, spans, &ctx.program));
    }
    found
}

fn placement(part: &Part, event: &Event) -> Option<Decision> {
    let reason = if part.argv[0].contains(['/', '\\']) {
        "run cervello by its name, not by a path, so the installed program runs"
    } else if part.assigns {
        "a variable in front of cervello is not allowed"
    } else if part.dynamic_args
        || part.argv[1..]
            .iter()
            .any(|arg| arg.contains(['$', '`', '*', '?', '[']))
    {
        "give cervello plain words only, with no variable, substitution or wildcard, so the guard sees the real verb and flags"
    } else if !part.top_level() {
        "run cervello as a plain command, not inside another command, so the guard can point it at the installed program"
    } else if event.tool_name == "Monitor" {
        "run cervello with the Bash tool, since the guard points it at the installed program only there"
    } else {
        return None;
    };
    Some(Decision::deny("G3", reason))
}

fn owner_only(part: &Part, verb: &str, rules: &Cervello) -> Option<Decision> {
    if rules.owner.iter().any(|item| item == verb) {
        return Some(Decision::deny(
            "G14",
            format!("cervello {verb} is the owner's to run. Give the owner the exact line"),
        ));
    }
    let pair = rules.owner_flags.iter().find(|pair| {
        pair.len() == 2
            && pair[0] == verb
            && part
                .argv
                .iter()
                .any(|arg| arg == &pair[1] || arg.starts_with(&format!("{}=", pair[1])))
    })?;
    Some(Decision::deny(
        "G14",
        format!(
            "cervello {} {} is the owner's to run in their own terminal",
            pair[0], pair[1]
        ),
    ))
}

fn verb(
    part: &Part,
    event: &Event,
    rules: &Cervello,
    checks: &[String],
    plain: bool,
) -> Option<Decision> {
    if let Some(found) = placement(part, event) {
        return Some(found);
    }
    let verb = part.argv.get(1).map(String::as_str).unwrap_or_default();
    if let Some(found) = owner_only(part, verb, rules) {
        return Some(found);
    }
    if !rules.verbs.iter().any(|item| item == verb) {
        let shown = if verb.is_empty() {
            "with no verb"
        } else {
            verb
        };
        return Some(Decision::deny(
            "G6",
            format!(
                "cervello {shown} is not a verb agents may run. Agents may run cervello {}",
                rules.verbs.join(", ")
            ),
        ));
    }
    if rules.excluded.iter().any(|item| item == verb) {
        let reason = if !plain {
            format!("run cervello {verb} as a command on its own, with nothing before or after it")
        } else if !shape_fits(part, verb, rules, checks) {
            format!(
                "cervello {verb} runs outside the sandbox, so it takes only its fixed arguments"
            )
        } else {
            String::new()
        };
        if !reason.is_empty() {
            return Some(Decision::deny("G6", reason));
        }
    }
    rules.ask.iter().any(|item| item == verb).then(|| {
        Decision::ask(
            "G6",
            format!("cervello {verb} needs your yes before it runs"),
        )
    })
}

fn shape_fits(part: &Part, verb: &str, rules: &Cervello, checks: &[String]) -> bool {
    let args: Vec<&String> = part.argv[2..]
        .iter()
        .filter(|arg| !rules.plain_flags.contains(arg))
        .collect();
    let Some(shape) = rules.shapes.get(verb) else {
        return false;
    };
    args.len() == shape.len()
        && shape
            .iter()
            .zip(&args)
            .all(|(slot, arg)| match slot.as_str() {
                "{check}" => checks.contains(arg),
                "{port}" => arg
                    .parse::<u32>()
                    .is_ok_and(|port| (1..=65535).contains(&port)),
                "{name}" => {
                    arg.chars()
                        .next()
                        .is_some_and(|char| char.is_ascii_lowercase() || char.is_ascii_digit())
                        && arg.chars().all(|char| {
                            char.is_ascii_lowercase() || char.is_ascii_digit() || char == '-'
                        })
                }
                literal => literal == arg.as_str(),
            })
}

fn quoted(program: &str, powershell: bool) -> Option<String> {
    let plain = program
        .chars()
        .all(|char| char.is_ascii_alphanumeric() || "/._-+:@%,=\\".contains(char));
    if plain {
        return Some(program.to_string());
    }
    if powershell {
        return None;
    }
    Some(format!("'{}'", program.replace('\'', "'\\''")))
}

fn rewrite(
    event: &Event,
    command: &str,
    mut spans: Vec<(usize, usize)>,
    program: &str,
) -> Decision {
    let Some(path) = quoted(program, event.tool_name == "PowerShell") else {
        return Decision::deny(
            "G3",
            "the installed program's path needs quotes, which PowerShell cannot take here. Run cervello with the Bash tool",
        );
    };
    spans.sort_unstable();
    let mut text = command.to_string();
    for (start, end) in spans.into_iter().rev() {
        text.replace_range(start..end, &path);
    }
    Decision::rewrite(text)
}
