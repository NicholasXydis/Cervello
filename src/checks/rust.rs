pub struct Scanned {
    pub code: Vec<char>,
    pub comments: Vec<usize>,
}

struct Lexer {
    chars: Vec<char>,
    index: usize,
    line: usize,
    code: Vec<char>,
    comments: Vec<usize>,
}

fn ident(char: char) -> bool {
    char.is_alphanumeric() || char == '_'
}

impl Lexer {
    fn at(&self, offset: usize) -> Option<char> {
        self.chars.get(self.index + offset).copied()
    }

    fn take(&mut self, keep: bool) {
        let char = self.chars[self.index];
        if char == '\n' {
            self.line += 1;
        }
        self.code
            .push(if keep || char == '\n' { char } else { ' ' });
        self.index += 1;
    }

    fn skip(&mut self, count: usize) {
        for _ in 0..count {
            if self.index < self.chars.len() {
                self.take(false);
            }
        }
    }

    fn line_comment(&mut self) {
        self.comments.push(self.line);
        while self.at(0).is_some_and(|char| char != '\n') {
            self.take(false);
        }
    }

    fn block_comment(&mut self) {
        self.comments.push(self.line);
        let mut depth = 0;
        while self.index < self.chars.len() {
            if self.at(0) == Some('/') && self.at(1) == Some('*') {
                depth += 1;
                self.skip(2);
            } else if self.at(0) == Some('*') && self.at(1) == Some('/') {
                depth -= 1;
                self.skip(2);
                if depth == 0 {
                    return;
                }
            } else {
                self.take(false);
            }
        }
    }

    fn string(&mut self) {
        self.skip(1);
        while let Some(char) = self.at(0) {
            match char {
                '\\' => self.skip(2),
                '"' => {
                    self.skip(1);
                    return;
                }
                _ => self.take(false),
            }
        }
    }

    fn raw_string(&mut self, prefix: usize) -> bool {
        let mut hashes = 0;
        while self.at(prefix + hashes) == Some('#') {
            hashes += 1;
        }
        if self.at(prefix + hashes) != Some('"') {
            return false;
        }
        self.skip(prefix + hashes + 1);
        while self.index < self.chars.len() {
            if self.at(0) == Some('"') && (1..=hashes).all(|offset| self.at(offset) == Some('#')) {
                self.skip(hashes + 1);
                return true;
            }
            self.take(false);
        }
        true
    }

    fn quote(&mut self) {
        let close = if self.at(1) == Some('\\') {
            (3..12).find(|&offset| self.at(offset) == Some('\''))
        } else if self.at(2) == Some('\'') {
            Some(2)
        } else {
            None
        };
        match close {
            Some(offset) => self.skip(offset + 1),
            None => self.take(true),
        }
    }

    fn literal_prefix(&self) -> Option<usize> {
        let before = self.index.checked_sub(1).and_then(|at| self.chars.get(at));
        if before.is_some_and(|&char| ident(char)) {
            return None;
        }
        match (self.at(0), self.at(1)) {
            (Some('r'), Some('#' | '"')) => Some(1),
            (Some('b' | 'c'), Some('r')) if matches!(self.at(2), Some('#' | '"')) => Some(2),
            _ => None,
        }
    }

    fn step(&mut self) {
        match (self.at(0), self.at(1)) {
            (Some('/'), Some('/')) => self.line_comment(),
            (Some('/'), Some('*')) => self.block_comment(),
            (Some('"'), _) => self.string(),
            (Some('b' | 'c'), Some('"'))
                if self.literal_prefix().is_none() && !self.after_ident() =>
            {
                self.skip(1);
                self.string();
            }
            (Some('\''), _) => self.quote(),
            _ => {
                if let Some(prefix) = self.literal_prefix()
                    && self.raw_string(prefix)
                {
                    return;
                }
                self.take(true);
            }
        }
    }

    fn after_ident(&self) -> bool {
        self.index
            .checked_sub(1)
            .and_then(|at| self.chars.get(at))
            .is_some_and(|&char| ident(char))
    }
}

pub fn scan(text: &str) -> Scanned {
    let mut lexer = Lexer {
        chars: text.chars().collect(),
        index: 0,
        line: 1,
        code: Vec::new(),
        comments: Vec::new(),
    };
    while lexer.index < lexer.chars.len() {
        lexer.step();
    }
    Scanned {
        code: lexer.code,
        comments: lexer.comments,
    }
}

fn line_of(code: &[char], index: usize) -> usize {
    code[..index].iter().filter(|&&char| char == '\n').count() + 1
}

fn word_at(code: &[char], index: usize, word: &str) -> bool {
    let length = word.chars().count();
    let before = index.checked_sub(1).and_then(|at| code.get(at));
    let after = code.get(index + length);
    code.get(index..index + length)
        .is_some_and(|slice| slice.iter().copied().eq(word.chars()))
        && !before.is_some_and(|&char| ident(char))
        && !after.is_some_and(|&char| ident(char))
}

fn body_end(code: &[char], open: usize) -> usize {
    let mut depth = 0;
    for (index, char) in code.iter().enumerate().skip(open) {
        match char {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return index;
                }
            }
            _ => {}
        }
    }
    code.len().saturating_sub(1)
}

pub fn functions(code: &[char]) -> Vec<(String, usize, usize)> {
    let mut found = Vec::new();
    for index in 0..code.len() {
        if !word_at(code, index, "fn") {
            continue;
        }
        let name: String = code[index + 2..]
            .iter()
            .skip_while(|char| char.is_whitespace())
            .take_while(|&&char| ident(char))
            .collect();
        let Some(open) = (index..code.len()).find(|&at| code[at] == '{' || code[at] == ';') else {
            continue;
        };
        if code[open] == ';' || name.is_empty() {
            continue;
        }
        let start = line_of(code, index);
        found.push((name, start, line_of(code, body_end(code, open)) - start + 1));
    }
    found
}

fn statement(code: &[char], from: usize) -> String {
    code[from..]
        .iter()
        .take_while(|&&char| char != ';')
        .collect()
}

fn bound_locally(code: &[char], name: &str) -> bool {
    (0..code.len()).any(|index| {
        if word_at(code, index, "mod") {
            let next: String = code[index + 3..]
                .iter()
                .skip_while(|char| char.is_whitespace())
                .take_while(|&&char| ident(char))
                .collect();
            return next == name;
        }
        if !word_at(code, index, "use") {
            return false;
        }
        let text = statement(code, index + 3);
        let head = text.trim_start();
        ["super", "crate", "self"]
            .iter()
            .any(|start| head.starts_with(start))
            && text
                .split(|char: char| !ident(char))
                .any(|word| word == name)
    })
}

fn rooted(code: &[char], index: usize) -> bool {
    let before: String = code[..index]
        .iter()
        .rev()
        .skip_while(|char| char.is_whitespace())
        .take(3)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    before.ends_with("::") || before.ends_with("use")
}

pub fn uses(code: &[char], name: &str) -> Vec<usize> {
    let pattern = format!("{name}::");
    let local = bound_locally(code, name);
    (0..code.len())
        .filter(|&index| {
            word_at(code, index, name)
                && code[index..]
                    .iter()
                    .copied()
                    .take(pattern.len())
                    .eq(pattern.chars())
                && (!local || rooted(code, index))
        })
        .map(|index| line_of(code, index))
        .collect()
}
