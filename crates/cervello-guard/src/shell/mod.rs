mod ansi;
mod grammar;
mod input;
mod known;
mod lex;
mod runners;
mod scan;
mod unwrap;
mod word;
mod wrappers;

use std::collections::BTreeMap;
use std::fmt;

pub use lex::Word;
use lex::{Raw, Script};

const MAX_DEPTH: usize = 6;
const EXEC_FLAGS: [&str; 4] = ["-exec", "-execdir", "-ok", "-okdir"];
const FD_EXEC_FLAGS: [&str; 4] = ["-x", "--exec", "-X", "--exec-batch"];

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
    let flags: &[&str] = match name.as_str() {
        "find" => &EXEC_FLAGS,
        "fd" | "fdfind" => &FD_EXEC_FLAGS,
        _ => return Ok(Vec::new()),
    };
    let mut found = Vec::new();
    for (index, arg) in part.argv.iter().enumerate() {
        let attached = attached_exec(&name, arg);
        if flags.contains(&arg.as_str()) || attached.is_some() {
            let mut rest: Vec<String> = attached.into_iter().collect();
            rest.extend(part.argv[index + 1..].iter().cloned());
            let end = rest
                .iter()
                .position(|item| item == ";" || item == "+")
                .unwrap_or(rest.len());
            let words: Vec<Word> = rest[..end]
                .iter()
                .map(|text| {
                    let mut word = Word::plain(text);
                    word.dynamic = text.contains(['$', '`']) || text == "_";
                    word
                })
                .collect();
            let raw = Raw {
                words,
                ..Raw::default()
            };
            for mut inner in unwrap::unwrap(&raw, depth + 1)? {
                inner.wrapped = true;
                inner.name_span = None;
                found.push(inner);
            }
        }
    }
    Ok(found)
}

fn attached_exec(name: &str, arg: &str) -> Option<String> {
    if name != "fd" && name != "fdfind" {
        return None;
    }
    let value = arg
        .strip_prefix("--exec=")
        .or_else(|| arg.strip_prefix("--exec-batch="))
        .or_else(|| arg.strip_prefix("-x").filter(|rest| !rest.is_empty()))
        .or_else(|| arg.strip_prefix("-X").filter(|rest| !rest.is_empty()))?;
    Some(value.to_string())
}
