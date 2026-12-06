use super::ParseError;
use super::grammar::Grammar;
use super::scan::collect_subs;

const REDIRECTS: [&str; 12] = [
    "&>>", "&>", "<<<", "<<-", "<<", ">>", ">&", "<&", ">|", "<>", ">", "<",
];
const CONTROLS: [&str; 11] = ["&&", "||", "|&", ";;&", ";;", ";&", ";", "&", "|", "(", ")"];
const WRITES: [&str; 6] = [">", ">>", ">|", "&>", "&>>", "<>"];

#[derive(Debug, Clone, Default)]
pub struct Word {
    pub text: String,
    pub dynamic: bool,
    pub runtime: bool,
    pub quoted: bool,
    pub start: usize,
    pub end: usize,
}

impl Word {
    pub fn plain(text: &str) -> Word {
        Word {
            text: text.to_string(),
            ..Word::default()
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Raw {
    pub words: Vec<Word>,
    pub piped: bool,
    pub pipeline: usize,
    pub writes: bool,
    pub redirected: bool,
    pub subs: Vec<String>,
    pub stdin: Vec<String>,
    pub inputs: Vec<String>,
}

#[derive(Debug, Default)]
pub struct Script {
    pub commands: Vec<Raw>,
    pub operators: usize,
}

struct Heredoc {
    command: usize,
    delimiter: String,
    strip_tabs: bool,
    expand: bool,
}

pub(super) struct Lexer<'a> {
    pub(super) src: &'a str,
    pub(super) pos: usize,
    script: Script,
    pub(super) current: Raw,
    pipeline: usize,
    piped: bool,
    pending: Vec<Heredoc>,
    grammar: Grammar,
}

pub fn lex(src: &str) -> Result<Script, ParseError> {
    let lexer = Lexer {
        src,
        pos: 0,
        script: Script::default(),
        current: Raw::default(),
        pipeline: 0,
        piped: false,
        pending: Vec::new(),
        grammar: Grammar::default(),
    };
    lexer.run()
}

impl Lexer<'_> {
    fn run(mut self) -> Result<Script, ParseError> {
        loop {
            self.skip_blank();
            let Some(char) = self.peek() else { break };
            if char == '\n' {
                self.pos += 1;
                self.finish();
                self.read_heredocs()?;
                self.new_pipeline();
            } else if char == '#' {
                self.skip_comment();
            } else if let Some(op) = self.starts(&REDIRECTS).filter(|_| !self.process_sub()) {
                self.redirect(op)?;
            } else if let Some(op) = self.starts(&CONTROLS) {
                self.control(op)?;
            } else {
                let word = self.word()?;
                if !self.is_fd(&word) {
                    self.grammar.word(&word.text, word.quoted);
                    self.current.words.push(word);
                }
            }
        }
        self.finish();
        if !self.pending.is_empty() {
            return Err(ParseError::new("a heredoc is never closed"));
        }
        self.grammar.end()?;
        Ok(self.script)
    }

    pub(super) fn rest(&self) -> &str {
        &self.src[self.pos..]
    }

    pub(super) fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    pub(super) fn peek_second(&self) -> Option<char> {
        self.rest().chars().nth(1)
    }

    fn starts(&self, ops: &[&'static str]) -> Option<&'static str> {
        ops.iter().copied().find(|op| self.rest().starts_with(op))
    }

    pub(super) fn process_sub(&self) -> bool {
        self.rest().starts_with("<(") || self.rest().starts_with(">(")
    }

    fn skip_blank(&mut self) {
        loop {
            if self.rest().starts_with("\\\n") {
                self.pos += 2;
            } else if matches!(self.peek(), Some(' ' | '\t' | '\r')) {
                self.pos += 1;
            } else {
                return;
            }
        }
    }

    fn skip_comment(&mut self) {
        let end = self.rest().find('\n').unwrap_or(self.rest().len());
        self.pos += end;
    }

    fn finish(&mut self) {
        let raw = &self.current;
        if raw.words.is_empty() && !raw.redirected && raw.subs.is_empty() {
            return;
        }
        let mut raw = std::mem::take(&mut self.current);
        raw.piped = self.piped;
        raw.pipeline = self.pipeline;
        self.script.commands.push(raw);
        self.piped = false;
    }

    fn new_pipeline(&mut self) {
        self.pipeline += 1;
        self.piped = false;
    }

    fn qualifier(&self) -> bool {
        let before = self.src[..self.pos].chars().next_back();
        let rest = &self.src[self.pos + 1..];
        let glued = before.is_some_and(|char| !char.is_whitespace() && !"=|&;(<>$".contains(char));
        let keyword = self.current.words.last().is_some_and(|word| {
            word.end == self.pos
                && matches!(
                    word.text.as_str(),
                    "for" | "while" | "until" | "if" | "elif" | "time" | "select" | "function"
                )
        });
        let test = self
            .current
            .words
            .first()
            .is_some_and(|word| word.text == "[[");
        if !glued || keyword || test || rest.starts_with(')') {
            return false;
        }
        super::word::runs_code(rest.split(')').next().unwrap_or_default())
    }

    fn control(&mut self, op: &'static str) -> Result<(), ParseError> {
        if op == "(" && self.qualifier() {
            return Err(ParseError::new(
                "a zsh glob qualifier can run code. Write the files plainly",
            ));
        }
        let empty = self.current.words.is_empty() && !self.current.redirected;
        self.grammar.control(op, empty)?;
        self.pos += op.len();
        self.finish();
        self.script.operators += 1;
        if op == "|" || op == "|&" {
            self.piped = true;
        } else if op != "(" || !self.piped {
            self.new_pipeline();
        }
        Ok(())
    }

    fn is_fd(&self, word: &Word) -> bool {
        !word.quoted
            && !word.text.is_empty()
            && word.text.chars().all(|char| char.is_ascii_digit())
            && word.end == self.pos
            && matches!(self.peek(), Some('<' | '>'))
    }

    fn redirect(&mut self, op: &str) -> Result<(), ParseError> {
        self.pos += op.len();
        self.grammar.redirect();
        self.current.redirected = true;
        self.skip_blank();
        let starts_word = self
            .peek()
            .is_some_and(|char| !matches!(char, '\n' | ';' | '&' | '|' | '(' | ')' | '<' | '>'));
        if !starts_word && !self.process_sub() {
            return Err(ParseError::new("a redirect has no target"));
        }
        let target = self.word()?;
        match op {
            "<<" | "<<-" => self.pending.push(Heredoc {
                command: self.script.commands.len(),
                delimiter: target.text,
                strip_tabs: op == "<<-",
                expand: !target.quoted,
            }),
            "<<<" => self.current.stdin.push(target.text),
            _ => {
                if matches!(op, "<" | "<>") {
                    self.current.inputs.push(target.text.clone());
                }
                let quiet = target.text == "/dev/null" || target.text == "-";
                if WRITES.contains(&op) && !quiet {
                    self.current.writes = true;
                }
            }
        }
        Ok(())
    }

    fn read_heredocs(&mut self) -> Result<(), ParseError> {
        for doc in std::mem::take(&mut self.pending) {
            let mut body = Vec::new();
            loop {
                if self.pos >= self.src.len() {
                    return Err(ParseError::new("a heredoc is never closed"));
                }
                let end = self.rest().find('\n').unwrap_or(self.rest().len());
                let line = &self.src[self.pos..self.pos + end];
                self.pos = (self.pos + end + 1).min(self.src.len());
                let checked = if doc.strip_tabs {
                    line.trim_start_matches('\t')
                } else {
                    line
                };
                if checked == doc.delimiter {
                    break;
                }
                body.push(checked.to_string());
            }
            let text = body.join("\n");
            let Some(command) = self.script.commands.get_mut(doc.command) else {
                return Err(ParseError::new("a heredoc has no command"));
            };
            if doc.expand {
                command.subs.extend(collect_subs(&text)?);
            }
            command.stdin.push(text);
        }
        Ok(())
    }
}
