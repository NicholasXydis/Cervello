use super::ParseError;

fn char_at(src: &str, at: usize) -> Option<char> {
    src.get(at..).and_then(|rest| rest.chars().next())
}

fn skip_single(src: &str, at: usize) -> Result<usize, ParseError> {
    src[at + 1..]
        .find('\'')
        .map(|end| at + 1 + end + 1)
        .ok_or_else(|| ParseError::new("a quote is never closed"))
}

fn skip_double(src: &str, at: usize) -> Result<usize, ParseError> {
    let mut index = at + 1;
    while let Some(char) = char_at(src, index) {
        match char {
            '"' => return Ok(index + 1),
            '\\' => index += 1 + char_at(src, index + 1).map_or(0, char::len_utf8),
            '`' => index = find_tick(src, index + 1)?.1,
            '$' if char_at(src, index + 1) == Some('(') => index = find_close(src, index + 2)?,
            _ => index += char.len_utf8(),
        }
    }
    Err(ParseError::new("a quote is never closed"))
}

fn word_start(src: &str, at: usize) -> bool {
    at == 0 || src[..at].ends_with(|char: char| char.is_whitespace() || ";&|(".contains(char))
}

pub fn find_close(src: &str, from: usize) -> Result<usize, ParseError> {
    let mut depth = 1;
    let mut index = from;
    while let Some(char) = char_at(src, index) {
        match char {
            '\\' => index += 1 + char_at(src, index + 1).map_or(0, char::len_utf8),
            '\'' => index = skip_single(src, index)?,
            '"' => index = skip_double(src, index)?,
            '`' => index = find_tick(src, index + 1)?.1,
            '#' if word_start(src, index) => {
                index += src[index..].find('\n').unwrap_or(src.len() - index);
            }
            '(' => {
                depth += 1;
                index += 1;
            }
            ')' => {
                depth -= 1;
                index += 1;
                if depth == 0 {
                    return Ok(index);
                }
            }
            _ => index += char.len_utf8(),
        }
    }
    Err(ParseError::new("a substitution is never closed"))
}

pub fn find_brace(src: &str, from: usize) -> Result<usize, ParseError> {
    let mut depth = 1;
    let mut index = from;
    while let Some(char) = char_at(src, index) {
        match char {
            '\\' => index += 1 + char_at(src, index + 1).map_or(0, char::len_utf8),
            '\'' => index = skip_single(src, index)?,
            '"' => index = skip_double(src, index)?,
            '{' if src[..index].ends_with('$') => {
                depth += 1;
                index += 1;
            }
            '{' => {
                return Err(ParseError::new(
                    "a brace inside a ${...} value is read differently by bash and zsh. Write the value plainly",
                ));
            }
            '}' => {
                depth -= 1;
                index += 1;
                if depth == 0 {
                    return Ok(index);
                }
            }
            _ => index += char.len_utf8(),
        }
    }
    Err(ParseError::new("a brace is never closed"))
}

pub fn find_tick(src: &str, from: usize) -> Result<(String, usize), ParseError> {
    let mut inner = String::new();
    let mut index = from;
    while let Some(char) = char_at(src, index) {
        match char {
            '`' => return Ok((inner, index + 1)),
            '\\' => {
                match char_at(src, index + 1) {
                    Some(next @ ('`' | '\\' | '$')) => inner.push(next),
                    Some(next) => {
                        inner.push('\\');
                        inner.push(next);
                    }
                    None => inner.push('\\'),
                }
                index += 1 + char_at(src, index + 1).map_or(0, char::len_utf8);
            }
            _ => {
                inner.push(char);
                index += char.len_utf8();
            }
        }
    }
    Err(ParseError::new("a backtick is never closed"))
}

pub fn collect_subs(text: &str) -> Result<Vec<String>, ParseError> {
    let mut found = Vec::new();
    let mut index = 0;
    while let Some(char) = char_at(text, index) {
        match char {
            '\\' => index += 1 + char_at(text, index + 1).map_or(0, char::len_utf8),
            '`' => {
                let (inner, end) = find_tick(text, index + 1)?;
                found.push(inner);
                index = end;
            }
            '$' if text[index..].starts_with("$((") => {
                let end = find_close(text, index + 2)?;
                found.extend(collect_subs(&text[index + 3..end])?);
                index = end;
            }
            '$' if text[index..].starts_with("$(") => {
                let end = find_close(text, index + 2)?;
                found.push(text[index + 2..end - 1].to_string());
                index = end;
            }
            _ => index += char.len_utf8(),
        }
    }
    Ok(found)
}
