pub struct Import {
    pub line: usize,
    pub module: String,
    pub level: usize,
    pub names: Vec<String>,
}

const PRAGMAS: [&str; 5] = ["type:", "noqa", "pragma", "pyright:", "fmt:"];

fn indent(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

fn starts_string(text: &str) -> bool {
    let rest = text.trim_start_matches(|char: char| "rRbBuUfF".contains(char));
    text.len() - rest.len() <= 2 && (rest.starts_with('"') || rest.starts_with('\''))
}

fn header(line: &str) -> Option<&str> {
    let text = line.trim_start();
    let text = text.strip_prefix("async ").unwrap_or(text);
    text.strip_prefix("def ")
        .or_else(|| text.strip_prefix("class "))
}

fn header_end(lines: &[&str], start: usize) -> usize {
    let mut depth: i32 = 0;
    for (index, line) in lines.iter().enumerate().skip(start) {
        depth += line.matches(['(', '[', '{']).count() as i32;
        depth -= line.matches([')', ']', '}']).count() as i32;
        if depth <= 0 && line.trim_end().ends_with(':') {
            return index;
        }
    }
    start
}

pub fn functions(text: &str) -> Vec<(String, usize, usize)> {
    let lines: Vec<&str> = text.lines().collect();
    let mut found = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let trimmed = line.trim_start();
        let trimmed = trimmed.strip_prefix("async ").unwrap_or(trimmed);
        let Some(rest) = trimmed.strip_prefix("def ") else {
            continue;
        };
        let name: String = rest
            .chars()
            .take_while(|char| char.is_alphanumeric() || *char == '_')
            .collect();
        let body = header_end(&lines, index) + 1;
        let end = lines
            .iter()
            .enumerate()
            .skip(body)
            .take_while(|(_, next)| next.trim().is_empty() || indent(next) > indent(line))
            .filter(|(_, next)| !next.trim().is_empty())
            .map(|(at, _)| at)
            .last()
            .unwrap_or(index);
        found.push((name, index + 1, end - index + 1));
    }
    found
}

fn triple(chars: &[char], at: usize, mark: char) -> bool {
    chars
        .get(at..at + 3)
        .is_some_and(|run| run.iter().all(|char| *char == mark))
}

fn comment_at(chars: &[char], number: usize, at: usize) -> bool {
    let comment: String = chars[at + 1..].iter().collect();
    let shebang = number == 1 && at == 0 && comment.starts_with('!');
    !shebang
        && !PRAGMAS
            .iter()
            .any(|pragma| comment.trim_start().starts_with(pragma))
}

pub fn comments(text: &str) -> Vec<(usize, &'static str)> {
    let mut found = Vec::new();
    let mut quote: Option<(char, bool)> = None;
    for (index, line) in text.lines().enumerate() {
        let number = index + 1;
        let chars: Vec<char> = line.chars().collect();
        let mut at = 0;
        while at < chars.len() {
            let char = chars[at];
            match quote {
                Some(_) if char == '\\' => at += 2,
                Some((mark, true)) if char == mark && triple(&chars, at, mark) => {
                    quote = None;
                    at += 3;
                }
                Some((mark, false)) if char == mark => {
                    quote = None;
                    at += 1;
                }
                Some(_) => at += 1,
                None if char == '"' || char == '\'' => {
                    let long = triple(&chars, at, char);
                    quote = Some((char, long));
                    at += if long { 3 } else { 1 };
                }
                None if char == '#' => {
                    if comment_at(&chars, number, at) {
                        found.push((number, "comment, remove it and keep facts in docs"));
                    }
                    break;
                }
                None => at += 1,
            }
        }
        if matches!(quote, Some((_, false))) {
            quote = None;
        }
    }
    found.extend(
        docstrings(text)
            .into_iter()
            .map(|line| (line, "docstring, remove it")),
    );
    found
}

fn docstrings(text: &str) -> Vec<usize> {
    let lines: Vec<&str> = text.lines().collect();
    let first = |from: usize| {
        lines
            .iter()
            .enumerate()
            .skip(from)
            .find(|(_, line)| !line.trim().is_empty() && !line.trim_start().starts_with('#'))
    };
    let mut found = Vec::new();
    if let Some((at, line)) = first(0)
        && starts_string(line.trim_start())
    {
        found.push(at + 1);
    }
    for (index, line) in lines.iter().enumerate() {
        if header(line).is_none() {
            continue;
        }
        if let Some((at, next)) = first(header_end(&lines, index) + 1)
            && indent(next) > indent(line)
            && starts_string(next.trim_start())
        {
            found.push(at + 1);
        }
    }
    found
}

fn logical(text: &str) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    let mut open: Option<(usize, String, i32)> = None;
    for (index, line) in text.lines().enumerate() {
        let (start, mut joined, mut depth) = open.take().unwrap_or((index + 1, String::new(), 0));
        joined.push(' ');
        joined.push_str(line.trim_end_matches('\\'));
        depth += line.matches('(').count() as i32 - line.matches(')').count() as i32;
        if depth > 0 || line.trim_end().ends_with('\\') {
            open = Some((start, joined, depth));
        } else {
            found.push((start, joined.trim().to_string()));
        }
    }
    found
}

fn names(list: &str) -> Vec<String> {
    list.trim_matches(|char| char == '(' || char == ')' || char == ' ')
        .split(',')
        .map(|item| {
            item.split_whitespace()
                .next()
                .unwrap_or_default()
                .to_string()
        })
        .filter(|item| !item.is_empty())
        .collect()
}

pub fn imports(text: &str) -> Vec<Import> {
    let mut found = Vec::new();
    for (line, statement) in logical(text) {
        if let Some(rest) = statement.strip_prefix("import ") {
            for name in names(rest) {
                found.push(Import {
                    line,
                    module: name,
                    level: 0,
                    names: Vec::new(),
                });
            }
        } else if let Some(rest) = statement.strip_prefix("from ")
            && let Some((source, list)) = rest.split_once(" import ")
        {
            let source = source.trim();
            let module = source.trim_start_matches('.');
            found.push(Import {
                line,
                module: module.to_string(),
                level: source.len() - module.len(),
                names: names(list),
            });
        }
    }
    found
}
