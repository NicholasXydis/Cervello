use crate::paths::plain;

pub fn matches(pattern: &str, text: &str) -> bool {
    let pattern: Vec<char> = plain(pattern).chars().collect();
    let text: Vec<char> = plain(text).chars().collect();
    walk(&pattern, &text)
}

fn walk(pattern: &[char], text: &[char]) -> bool {
    let Some(&first) = pattern.first() else {
        return text.is_empty();
    };
    if pattern.starts_with(&['*', '*']) {
        let rest = &pattern[2..];
        if rest.first() == Some(&'/') && walk(&rest[1..], text) {
            return true;
        }
        return (0..=text.len()).any(|skip| walk(rest, &text[skip..]));
    }
    match first {
        '*' => (0..=text.len())
            .take_while(|&skip| skip == 0 || text[skip - 1] != '/')
            .any(|skip| walk(&pattern[1..], &text[skip..])),
        '?' => text.first().is_some_and(|&char| char != '/') && walk(&pattern[1..], &text[1..]),
        _ => text.first() == Some(&first) && walk(&pattern[1..], &text[1..]),
    }
}
