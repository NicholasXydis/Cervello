pub(super) fn marker(line: &str) -> &str {
    if let Some(rest) = line.strip_prefix(['-', '*', '+'])
        && rest.starts_with(' ')
    {
        return rest.trim_start();
    }
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    let rest = &line[digits..];
    if digits > 0
        && let Some(after) = rest.strip_prefix(['.', ')'])
        && after.starts_with(' ')
    {
        return after.trim_start();
    }
    line
}

pub(super) fn body(text: &str) -> &str {
    let Some(rest) = text.strip_prefix("---\n") else {
        return text;
    };
    rest.find("\n---\n").map_or(text, |end| &rest[end + 5..])
}

pub(super) fn skipped(line: &str) -> bool {
    line.is_empty() || line.starts_with('#') || line.starts_with('@') || line.starts_with('>')
}

fn paragraphs(text: &str) -> Vec<String> {
    let mut fenced = false;
    let mut found = Vec::new();
    let mut current = String::new();
    for line in body(text).lines() {
        let line = line.trim();
        if line.starts_with("```") || line.starts_with("~~~") {
            fenced = !fenced;
            found.push(std::mem::take(&mut current));
            continue;
        }
        let item = marker(line).len() != line.len();
        if fenced || skipped(line) || item {
            found.push(std::mem::take(&mut current));
        }
        if fenced || skipped(line) {
            continue;
        }
        current.push(' ');
        current.push_str(marker(line));
    }
    found.push(current);
    found
        .into_iter()
        .map(|paragraph| paragraph.replace("**", "").trim().to_string())
        .filter(|paragraph| !paragraph.is_empty())
        .collect()
}

fn metadata(sentence: &str) -> bool {
    sentence.split_once(':').is_some_and(|(key, _)| {
        !key.is_empty()
            && key
                .chars()
                .all(|char| char.is_ascii_lowercase() || char == '_' || char == '-')
    })
}

fn sentences_of(paragraph: &str) -> Vec<String> {
    let chars: Vec<char> = paragraph.chars().collect();
    let mut found = Vec::new();
    let mut current = String::new();
    for (at, char) in chars.iter().enumerate() {
        current.push(*char);
        let ends = matches!(char, '.' | '!' | '?')
            && chars.get(at + 1).is_none_or(|next| next.is_whitespace());
        if ends {
            found.push(current.trim().to_string());
            current.clear();
        }
    }
    found.push(current.trim().to_string());
    found.retain(|sentence| !sentence.is_empty());
    found
}

pub(super) fn guidance(text: &str) -> bool {
    let header = text
        .strip_prefix("---\n")
        .and_then(|rest| rest.split_once("\n---\n"))
        .map_or("", |(header, _)| header);
    let kind = header.lines().find_map(|line| {
        line.trim()
            .strip_prefix("type:")
            .map(|value| value.trim().trim_matches('"').to_lowercase())
    });
    !matches!(kind.as_deref(), Some("project" | "reference"))
}

fn labelled(sentence: &str) -> bool {
    sentence
        .split_once(':')
        .is_some_and(|(label, _)| label.split_whitespace().count() <= 3)
}

pub(super) fn candidates(text: &str) -> Vec<String> {
    paragraphs(text)
        .iter()
        .flat_map(|paragraph| sentences_of(paragraph))
        .filter(|sentence| {
            sentence.chars().next().is_some_and(char::is_uppercase)
                && !sentence.ends_with(':')
                && !sentence.contains("](")
                && !sentence.contains("[[")
                && !metadata(sentence)
                && !labelled(sentence)
        })
        .collect()
}
