use crate::decision::Decision;
use crate::policy::GuardPolicy;
use crate::shell::{Part, basename};

fn packages(args: &[String]) -> bool {
    let mut skip = false;
    for arg in args {
        if skip {
            skip = false;
        } else if matches!(
            arg.as_str(),
            "-r" | "-e" | "-c" | "--requirement" | "--constraint" | "--editable"
        ) || VALUED.contains(&arg.as_str())
        {
            skip = true;
        } else if !arg.starts_with('-') {
            return true;
        }
    }
    false
}

fn subsequence(wanted: &[String], args: &[String]) -> bool {
    let mut rest = args.iter();
    wanted.iter().all(|item| rest.any(|arg| arg == item))
}

const PYTHON_VALUED: [&str; 3] = ["-W", "-X", "--check-hash-based-pycs"];

const VALUED: [&str; 34] = [
    "--prefix",
    "-w",
    "--workspace",
    "--registry",
    "--cache",
    "--userconfig",
    "--filter",
    "-F",
    "-C",
    "--dir",
    "--cwd",
    "--index-url",
    "-i",
    "--extra-index-url",
    "--proxy",
    "--cache-dir",
    "--log",
    "--trusted-host",
    "--cert",
    "--timeout",
    "--python",
    "-Z",
    "--config",
    "--color",
    "--directory",
    "--project",
    "--config-file",
    "-p",
    "--manifest-path",
    "--target-dir",
    "--retries",
    "--index",
    "--default-index",
    "--globalconfig",
];

pub(super) fn installer(part: &Part) -> (String, &[String]) {
    if !part.name().starts_with("python") {
        return (part.name(), &part.argv[..]);
    }
    let mut index = 1;
    while let Some(arg) = part.argv.get(index) {
        if arg == "-m" {
            return part
                .argv
                .get(index + 1)
                .map_or((part.name(), &part.argv[..]), |module| {
                    (basename(module), &part.argv[index + 1..])
                });
        }
        if let Some(module) = arg.strip_prefix("-m").filter(|rest| !rest.is_empty()) {
            return (basename(module), &part.argv[index..]);
        }
        if !arg.starts_with("--") && arg.len() > 2 && arg.ends_with('m') {
            return part
                .argv
                .get(index + 1)
                .map_or((part.name(), &part.argv[..]), |module| {
                    (basename(module), &part.argv[index + 1..])
                });
        }
        if !arg.starts_with('-') || arg == "-c" || arg == "-" {
            break;
        }
        index += if PYTHON_VALUED.contains(&arg.as_str()) {
            2
        } else {
            1
        };
    }
    (part.name(), &part.argv[..])
}

fn verb_at(argv: &[String]) -> usize {
    let mut index = 1;
    while let Some(arg) = argv.get(index) {
        if arg == "global" {
            index += 1;
        } else if VALUED.contains(&arg.as_str()) {
            index += 2;
        } else if arg.starts_with('-') || arg.starts_with('+') {
            index += 1;
        } else {
            return index;
        }
    }
    argv.len()
}

fn dependency(part: &Part, policy: &GuardPolicy) -> Option<Decision> {
    let (tool, argv) = installer(part);
    let tool = tool
        .trim_end_matches(|char: char| char.is_ascii_digit() || char == '.')
        .to_string();
    let verb = verb_at(argv);
    let second = argv.get(verb).map(String::as_str).unwrap_or_default();
    let adds = policy
        .ask
        .dependency
        .iter()
        .any(|pair| pair.len() == 2 && pair[0] == tool && pair[1] == second);
    let skip = if tool == "uv" && second == "pip" {
        2
    } else {
        1
    };
    let rest = argv.get(verb + skip..).unwrap_or_default();
    (adds && packages(rest)).then(|| {
        Decision::ask(
            "G7",
            format!("{tool} {second} adds a dependency, which needs your yes"),
        )
    })
}

pub(super) fn asks(part: &Part, policy: &GuardPolicy) -> Vec<Decision> {
    let ask = &policy.ask;
    let name = part.name();
    let mut found: Vec<Decision> = dependency(part, policy).into_iter().collect();
    let uploads = ask.upload.iter().any(|entry| {
        entry.first() == Some(&name)
            && subsequence(&entry[1..], part.argv.get(1..).unwrap_or_default())
    });
    if uploads {
        found.push(Decision::ask(
            "G7",
            format!("{name} writes to a board, which needs your yes"),
        ));
    }
    let shell =
        ask.shells.contains(&name) || part.heads.iter().any(|head| ask.shells.contains(head));
    if shell && part.fed.iter().any(|feeder| ask.fetchers.contains(feeder)) {
        found.push(Decision::ask(
            "G7",
            "a download fed into a shell needs your yes",
        ));
    }
    found
}
