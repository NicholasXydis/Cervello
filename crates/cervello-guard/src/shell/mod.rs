mod ansi;
mod grammar;
mod input;
mod known;
mod lex;
mod runners;
mod scan;
mod script;
mod unwrap;
mod word;
mod wrappers;

use std::collections::BTreeMap;
use std::fmt;

pub use lex::Word;
use lex::{Raw, Script};

const MAX_DEPTH: usize = 6;
const EXEC_FLAGS: [&str; 4] = ["-exec", "-execdir", "-ok", "-okdir"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError(String);

impl ParseError {
    pub fn new(message: &str) -> ParseError {
        ParseError(message.to_string())
    }
}

impl fmt::Display for ParseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Part {
    pub argv: Vec<String>,
    pub dynamic_name: bool,
    pub dynamic_args: bool,
    pub runtime: Vec<bool>,
    pub inputs: Vec<String>,
    pub name_span: Option<(usize, usize)>,
    pub depth: usize,
    pub wrapped: bool,
    pub assigns: bool,
    pub writes: bool,
    pub piped: bool,
    pub heads: Vec<String>,
    pub fed: Vec<String>,
}

impl Part {
    pub fn name(&self) -> String {
        self.argv
            .first()
            .map(|first| basename(first))
            .unwrap_or_default()
    }

    pub fn top_level(&self) -> bool {
        self.depth == 0 && !self.wrapped && self.name_span.is_some()
    }
}

#[derive(Debug, Clone, Default)]
pub struct Split {
    pub parts: Vec<Part>,
    pub plain: bool,
}

pub fn basename(path: &str) -> String {
    path.rsplit(['/', '\\']).next().unwrap_or(path).to_string()
}

pub fn split(text: &str) -> Result<Split, ParseError> {
    let script = lex::lex(text)?;
    let plain = script.commands.len() == 1
        && script.operators == 0
        && script
            .commands
            .iter()
            .all(|raw| !raw.redirected && raw.subs.is_empty() && raw.stdin.is_empty());
    let parts = expand(script, 0)?;
    Ok(Split { parts, plain })
}

pub fn split_nested(text: &str, depth: usize) -> Result<Vec<Part>, ParseError> {
    if depth > MAX_DEPTH {
        return Err(ParseError::new("the command nests too deeply"));
    }
    expand(lex::lex(text)?, depth)
}

fn expand(script: Script, depth: usize) -> Result<Vec<Part>, ParseError> {
    let mut parts = Vec::new();
    let mut later = Vec::new();
    let mut pipelines: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    for raw in &script.commands {
        let mut inner = Vec::new();
        for sub in &raw.subs {
            inner.extend(split_nested(sub, depth + 1)?);
        }
        let mut fed: Vec<String> = inner.iter().map(Part::name).collect();
        if raw.piped {
            fed.extend(pipelines.get(&raw.pipeline).cloned().unwrap_or_default());
        }
        let mut found = unwrap::unwrap(raw, depth)?;
        let seen = pipelines.entry(raw.pipeline).or_default();
        for (index, part) in found.iter_mut().enumerate() {
            part.piped = index == 0 && raw.piped;
            part.writes = raw.writes;
            part.fed.extend(fed.iter().cloned());
            seen.push(part.name());
            seen.extend(part.heads.iter().cloned());
        }
        for part in found {
            let execs = exec_parts(&part, depth)?;
            parts.push(part);
            parts.extend(execs);
        }
        later.extend(inner);
    }
    parts.extend(later);
    Ok(parts)
}

fn exec_parts(part: &Part, depth: usize) -> Result<Vec<Part>, ParseError> {
    let name = part.name();
    let find = name == "find";
    if !find && name != "fd" && name != "fdfind" {
        return Ok(Vec::new());
    }
    if depth > MAX_DEPTH {
        return Err(ParseError::new("the command nests too deeply"));
    }
    let argv = &part.argv;
    let mut found = Vec::new();
    let mut index = 1;
    while let Some(arg) = argv.get(index) {
        let flag = if find {
            EXEC_FLAGS.contains(&arg.as_str()).then_some(None)
        } else {
            fd_exec(arg)
        };
        let Some(attached) = flag else {
            index += 1;
            continue;
        };
        let start = index + 1;
        let end = exec_end(argv, start, find);
        let marks: Vec<bool> = (start..end)
            .map(|at| part.runtime.get(at).copied().unwrap_or(false))
            .collect();
        let attached_mark = part.runtime.get(index).copied().unwrap_or(false);
        let raw = exec_raw(
            attached.as_deref().map(|text| (text, attached_mark)),
            &argv[start..end],
            &marks,
        );
        for mut inner in unwrap::unwrap(&raw, depth + 1)? {
            inner.wrapped = true;
            inner.name_span = None;
            let deeper = exec_parts(&inner, depth + 1)?;
            found.push(inner);
            found.extend(deeper);
        }
        index = end + 1;
    }
    Ok(found)
}

fn exec_end(argv: &[String], start: usize, find: bool) -> usize {
    (start..argv.len())
        .find(|&at| {
            argv[at] == ";" || (find && argv[at] == "+" && at > start && argv[at - 1] == "{}")
        })
        .unwrap_or(argv.len())
}

fn exec_raw(attached: Option<(&str, bool)>, rest: &[String], marks: &[bool]) -> Raw {
    let words = attached
        .into_iter()
        .chain(rest.iter().map(String::as_str).zip(marks.iter().copied()))
        .map(|(text, mark)| {
            let mut word = Word::plain(text);
            word.dynamic =
                text.contains(['$', '`', '*', '?', '[']) || text.contains("{}") || text == "_";
            word.runtime = mark || text.contains(['$', '`']) || text.contains("{}");
            word
        })
        .collect();
    Raw {
        words,
        ..Raw::default()
    }
}

const FD_VALUED: [char; 9] = ['d', 't', 'e', 'E', 'S', 'c', 'j', 'o', 'C'];

fn fd_exec(arg: &str) -> Option<Option<String>> {
    if arg == "--exec" || arg == "--exec-batch" {
        return Some(None);
    }
    if let Some(value) = arg
        .strip_prefix("--exec=")
        .or_else(|| arg.strip_prefix("--exec-batch="))
    {
        return Some(Some(value.to_string()));
    }
    let cluster = arg
        .strip_prefix('-')
        .filter(|rest| !rest.starts_with('-'))?;
    for (at, char) in cluster.char_indices() {
        if char == 'x' || char == 'X' {
            let rest = &cluster[at + 1..];
            return Some((!rest.is_empty()).then(|| rest.to_string()));
        }
        if FD_VALUED.contains(&char) {
            return None;
        }
    }
    None
}
