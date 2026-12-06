use super::ParseError;
use super::lex::{Lexer, Word};
use super::scan::{collect_subs, find_brace, find_close, find_tick};

impl Lexer<'_> {
    pub(super) fn word(&mut self) -> Result<Word, ParseError> {
        let mut word = Word {
            start: self.pos,
            ..Word::default()
        };
        while let Some(char) = self.peek() {
            match char {
                '(' if assignment(&word.text) && !word.quoted => self.array(&mut word)?,
                '(' if !word.quoted && word.text.ends_with(['!', '@', '+', '?', '*']) => {
                    self.glob_group(&mut word)?
                }
                '=' if word.text.is_empty() && self.peek_second() == Some('(') => {
                    self.pos += 1;
                    self.substitution(&mut word, 1)?;
                }
                ' ' | '\t' | '\r' | '\n' | ';' | '&' | '|' | '(' | ')' => break,
                '<' | '>' if self.peek_second() == Some('(') => self.substitution(&mut word, 2)?,
                '<' | '>' => break,
                '\'' => self.single_quote(&mut word)?,
                '"' => {
                    self.pos += 1;
                    self.double_quote(&mut word)?;
                }
                '\\' => self.escape(&mut word),
                '$' => self.dollar(&mut word, false)?,
                '`' => self.backtick(&mut word)?,
                '*' | '?' | '[' | ']' | '{' | '}' => {
                    word.dynamic = true;
                    word.text.push(char);
                    self.pos += 1;
                }
                _ => {
                    word.text.push(char);
                    self.pos += char.len_utf8();
                }
            }
        }
        word.end = self.pos;
        Ok(word)
    }

    fn single_quote(&mut self, word: &mut Word) -> Result<(), ParseError> {
        let Some(end) = self.src[self.pos + 1..].find('\'') else {
            return Err(ParseError::new("a quote is never closed"));
        };
        word.text
            .push_str(&self.src[self.pos + 1..self.pos + 1 + end]);
        word.quoted = true;
        self.pos += end + 2;
        Ok(())
    }

    fn double_quote(&mut self, word: &mut Word) -> Result<(), ParseError> {
        word.quoted = true;
        loop {
            let Some(char) = self.peek() else {
                return Err(ParseError::new("a quote is never closed"));
            };
            match char {
                '"' => {
                    self.pos += 1;
                    return Ok(());
                }
                '\\' => {
                    let next = self.peek_second();
                    match next {
                        Some('\n') => self.pos += 2,
                        Some(escaped @ ('$' | '`' | '"' | '\\')) => {
                            word.text.push(escaped);
                            self.pos += 2;
                        }
                        _ => {
                            word.text.push('\\');
                            self.pos += 1;
                        }
                    }
                }
                '$' => self.dollar(word, true)?,
                '`' => self.backtick(word)?,
                _ => {
                    word.text.push(char);
                    self.pos += char.len_utf8();
                }
            }
        }
    }

    fn escape(&mut self, word: &mut Word) {
        word.quoted = true;
        match self.peek_second() {
            Some('\n') => self.pos += 2,
            Some(char) => {
                word.text.push(char);
                self.pos += 1 + char.len_utf8();
            }
            None => {
                word.text.push('\\');
                self.pos += 1;
            }
        }
    }

    fn dollar(&mut self, word: &mut Word, in_quotes: bool) -> Result<(), ParseError> {
        let rest = self.rest();
        if rest.starts_with("$((") {
            let end = find_close(self.src, self.pos + 2)?;
            self.current
                .subs
                .extend(collect_subs(&self.src[self.pos + 3..end])?);
            word.text.push_str(&self.src[self.pos..end]);
            word.dynamic = true;
            word.runtime = true;
            self.pos = end;
        } else if rest.starts_with("$(") {
            self.substitution(word, 2)?;
        } else if rest.starts_with("${") {
            let end = find_brace(self.src, self.pos + 2)?;
            let inner = &self.src[self.pos + 2..end];
            let flags = inner
                .strip_prefix('(')
                .and_then(|rest| rest.split_once(')'))
                .map(|(flags, _)| flags);
            if flags.is_some_and(|flags| flags.contains('e')) {
                return Err(ParseError::new(
                    "a zsh expansion flag can run code. Write the value plainly",
                ));
            }
            self.current
                .subs
                .extend(collect_subs(&self.src[self.pos + 2..end - 1])?);
            word.text.push_str(&self.src[self.pos..end]);
            word.dynamic = true;
            word.runtime = true;
            self.pos = end;
        } else if rest.starts_with("$'") && !in_quotes {
            self.pos += 1;
            super::ansi::ansi_quote(self.src, &mut self.pos, word)?;
        } else if rest.starts_with("$\"") && !in_quotes {
            self.pos += 2;
            self.double_quote(word)?;
        } else {
            self.variable(word);
        }
        Ok(())
    }

    fn variable(&mut self, word: &mut Word) {
        word.text.push('$');
        self.pos += 1;
        let Some(next) = self.peek() else { return };
        if next.is_ascii_alphabetic() || next == '_' {
            word.dynamic = true;
            word.runtime = true;
            while let Some(char) = self
                .peek()
                .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
            {
                word.text.push(char);
                self.pos += 1;
            }
        } else if next.is_ascii_digit() || "@*#?$!-".contains(next) {
            word.dynamic = true;
            word.runtime = true;
            word.text.push(next);
            self.pos += 1;
        }
    }

    fn substitution(&mut self, word: &mut Word, open: usize) -> Result<(), ParseError> {
        let end = find_close(self.src, self.pos + open)?;
        self.current
            .subs
            .push(self.src[self.pos + open..end - 1].to_string());
        word.text.push('_');
        word.dynamic = true;
        word.runtime = true;
        self.pos = end;
        Ok(())
    }

    fn backtick(&mut self, word: &mut Word) -> Result<(), ParseError> {
        let (inner, end) = find_tick(self.src, self.pos + 1)?;
        self.current.subs.push(inner);
        word.text.push('_');
        word.dynamic = true;
        word.runtime = true;
        self.pos = end;
        Ok(())
    }
}

fn assignment(text: &str) -> bool {
    let Some(name) = text.strip_suffix('=') else {
        return false;
    };
    let name = name.strip_suffix('+').unwrap_or(name);
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
        && chars.all(|char| char.is_ascii_alphanumeric() || char == '_')
}

pub(super) fn runs_code(text: &str) -> bool {
    let mut chars = text.chars().peekable();
    let mut runs = text.contains('+');
    while let Some(char) = chars.next() {
        if char == 'e'
            && chars
                .peek()
                .is_some_and(|next| !next.is_ascii_alphanumeric())
        {
            runs = true;
        }
    }
    runs
}

impl Lexer<'_> {
    fn glob_group(&mut self, word: &mut Word) -> Result<(), ParseError> {
        let end = find_close(self.src, self.pos + 1)?;
        if runs_code(&self.src[self.pos + 1..end - 1]) {
            return Err(ParseError::new(
                "a zsh glob qualifier can run code. Write the files plainly",
            ));
        }
        word.text.push_str(&self.src[self.pos..end]);
        word.dynamic = true;
        self.pos = end;
        Ok(())
    }

    fn array(&mut self, word: &mut Word) -> Result<(), ParseError> {
        let end = find_close(self.src, self.pos + 1)?;
        self.current
            .subs
            .extend(collect_subs(&self.src[self.pos + 1..end - 1])?);
        word.text.push_str(&self.src[self.pos..end]);
        self.pos = end;
        Ok(())
    }
}
