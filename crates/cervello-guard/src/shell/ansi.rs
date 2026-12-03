use super::ParseError;
use super::lex::Word;

fn number(chars: &[char], index: &mut usize, radix: u32, most: usize) -> Option<char> {
    let start = *index;
    while *index < chars.len() && *index - start < most && chars[*index].is_digit(radix) {
        *index += 1;
    }
    if *index == start {
        return None;
    }
    let digits: String = chars[start..*index].iter().collect();
    u32::from_str_radix(&digits, radix)
        .ok()
        .and_then(char::from_u32)
}

fn escaped(chars: &[char], index: &mut usize) -> String {
    let char = chars[*index];
    *index += 1;
    let simple = match char {
        'n' => Some('\n'),
        't' => Some('\t'),
        'r' => Some('\r'),
        'a' => Some('\u{7}'),
        'b' => Some('\u{8}'),
        'e' | 'E' => Some('\u{1b}'),
        'f' => Some('\u{c}'),
        'v' => Some('\u{b}'),
        '\\' | '\'' | '"' | '?' => Some(char),
        _ => None,
    };
    if let Some(found) = simple {
        return found.to_string();
    }
    let coded = match char {
        'x' => number(chars, index, 16, 2),
        'u' => number(chars, index, 16, 4),
        'U' => number(chars, index, 16, 8),
        '0'..='7' => {
            *index -= 1;
            number(chars, index, 8, 3)
        }
        _ => None,
    };
    coded.map_or_else(|| format!("\\{char}"), |found| found.to_string())
}

pub fn ansi_quote(src: &str, pos: &mut usize, word: &mut Word) -> Result<(), ParseError> {
    let body = &src[*pos + 1..];
    let chars: Vec<char> = body.chars().collect();
    let mut index = 0;
    let mut text = String::new();
    while index < chars.len() {
        match chars[index] {
            '\'' => {
                let used: usize = chars[..=index].iter().map(|char| char.len_utf8()).sum();
                *pos += 1 + used;
                word.text.push_str(&text);
                word.quoted = true;
                return Ok(());
            }
            '\\' if index + 1 < chars.len() => {
                index += 1;
                text.push_str(&escaped(&chars, &mut index));
            }
            char => {
                text.push(char);
                index += 1;
            }
        }
    }
    Err(ParseError::new("a quote is never closed"))
}
