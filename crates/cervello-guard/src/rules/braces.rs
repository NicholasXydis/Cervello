pub(super) const MOST_NAMES: usize = 1024;
const LONGEST: usize = 1024;

pub(super) fn starred(text: &str) -> String {
    let mut found = String::new();
    let mut depth = 0usize;
    for char in text.chars() {
        match char {
            '{' => {
                if depth == 0 && !found.ends_with('*') {
                    found.push('*');
                }
                depth += 1;
            }
            '}' if depth > 0 => depth -= 1,
            _ if depth > 0 => {}
            _ => found.push(char),
        }
    }
    found
}

pub(super) fn braces(text: &str, budget: usize) -> Option<Vec<String>> {
    if !text.contains('{') {
        return Some(vec![text.to_string()]);
    }
    if text.len() > LONGEST || budget == 0 {
        return None;
    }
    let mut done = Vec::new();
    let mut waiting = vec![text.to_string()];
    while let Some(word) = waiting.pop() {
        match split_braces(&word) {
            Some(parts) => waiting.extend(parts),
            None => done.push(word),
        }
        if done.len() + waiting.len() > budget {
            return None;
        }
    }
    Some(done)
}

fn split_braces(word: &str) -> Option<Vec<String>> {
    let chars: Vec<char> = word.chars().collect();
    let mut open = Vec::new();
    let mut pairs = Vec::new();
    for (at, char) in chars.iter().enumerate() {
        match char {
            '{' => open.push(at),
            '}' => {
                if let Some(start) = open.pop() {
                    pairs.push((start, at));
                }
            }
            _ => {}
        }
    }
    pairs.sort_unstable();
    pairs.into_iter().find_map(|(start, close)| {
        let pieces = pieces(&chars, start, close)?;
        let head: String = chars[..start].iter().collect();
        let tail: String = chars[close + 1..].iter().collect();
        Some(
            pieces
                .into_iter()
                .map(|piece| format!("{head}{piece}{tail}"))
                .collect(),
        )
    })
}

fn pieces(chars: &[char], start: usize, close: usize) -> Option<Vec<String>> {
    let mut depth = 0usize;
    let mut cuts = vec![start];
    for (at, char) in chars.iter().enumerate().take(close).skip(start + 1) {
        match char {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => cuts.push(at),
            _ => {}
        }
    }
    if cuts.len() == 1 {
        let inner: String = chars[start + 1..close].iter().collect();
        return sequence(&inner);
    }
    cuts.push(close);
    Some(
        cuts.windows(2)
            .map(|pair| chars[pair[0] + 1..pair[1]].iter().collect())
            .collect(),
    )
}

fn sequence(inner: &str) -> Option<Vec<String>> {
    let (from, to) = inner.split_once("..")?;
    let to = to.split("..").next().unwrap_or(to);
    if let (Ok(first), Ok(last)) = (from.parse::<i64>(), to.parse::<i64>()) {
        let count = first.abs_diff(last);
        if count >= MOST_NAMES as u64 {
            return Some(vec!["$".to_string(); MOST_NAMES + 1]);
        }
        let step = if first <= last { 1 } else { -1 };
        return Some(
            (0..=count as i64)
                .map(|at| (first + at * step).to_string())
                .collect(),
        );
    }
    let (mut first, mut last) = (from.chars(), to.chars());
    match (first.next(), first.next(), last.next(), last.next()) {
        (Some(start), None, Some(end), None) => {
            let (low, high) = (start.min(end), start.max(end));
            Some((low..=high).map(String::from).collect())
        }
        _ => None,
    }
}
