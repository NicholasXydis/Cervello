pub fn lines(before: &str, after: &str, name: &str) -> Vec<String> {
    if before == after {
        return Vec::new();
    }
    let old: Vec<&str> = before.lines().collect();
    let new: Vec<&str> = after.lines().collect();
    let mut table = vec![vec![0usize; new.len() + 1]; old.len() + 1];
    for left in (0..old.len()).rev() {
        for right in (0..new.len()).rev() {
            table[left][right] = if old[left] == new[right] {
                table[left + 1][right + 1] + 1
            } else {
                table[left + 1][right].max(table[left][right + 1])
            };
        }
    }
    let mut found = vec![format!("--- installed {name}"), format!("+++ new {name}")];
    if old == new {
        found.push("  only the line endings or the last line break changed".to_string());
        return found;
    }
    let (mut left, mut right) = (0, 0);
    while left < old.len() || right < new.len() {
        if left < old.len() && right < new.len() && old[left] == new[right] {
            left += 1;
            right += 1;
        } else if right < new.len()
            && (left == old.len() || table[left][right + 1] >= table[left + 1][right])
        {
            found.push(format!("+{}", new[right]));
            right += 1;
        } else {
            found.push(format!("-{}", old[left]));
            left += 1;
        }
    }
    found
}
