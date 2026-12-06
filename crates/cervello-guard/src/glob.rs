use crate::paths::plain;

pub fn matches(pattern: &str, text: &str) -> bool {
    let pattern: Vec<char> = plain(pattern).chars().collect();
    let text: Vec<char> = plain(text).chars().collect();
    let mut seen = vec![None; (pattern.len() + 1) * (text.len() + 1)];
    Matcher {
        pattern: &pattern,
        text: &text,
        seen: &mut seen,
    }
    .walk(0, 0)
}

struct Matcher<'a> {
    pattern: &'a [char],
    text: &'a [char],
    seen: &'a mut Vec<Option<bool>>,
}

impl Matcher<'_> {
    fn walk(&mut self, at: usize, from: usize) -> bool {
        let key = at * (self.text.len() + 1) + from;
        if let Some(known) = self.seen[key] {
            return known;
        }
        let found = self.step(at, from);
        self.seen[key] = Some(found);
        found
    }

    fn step(&mut self, at: usize, from: usize) -> bool {
        let Some(&first) = self.pattern.get(at) else {
            return from == self.text.len();
        };
        if self.pattern[at..].starts_with(&['*', '*']) {
            let rest = at + 2;
            if self.pattern.get(rest) == Some(&'/') && self.walk(rest + 1, from) {
                return true;
            }
            return (from..=self.text.len()).any(|skip| self.walk(rest, skip));
        }
        match first {
            '*' => {
                let mut skip = from;
                loop {
                    if self.walk(at + 1, skip) {
                        return true;
                    }
                    if skip == self.text.len() || self.text[skip] == '/' {
                        return false;
                    }
                    skip += 1;
                }
            }
            '?' => {
                self.text.get(from).is_some_and(|&char| char != '/') && self.walk(at + 1, from + 1)
            }
            _ => self.text.get(from) == Some(&first) && self.walk(at + 1, from + 1),
        }
    }
}
