//! Fuzzy search (subsequence matching with bonuses), fzf style.

fn fold(c: char) -> char {
    if c.is_ascii() { c.to_ascii_lowercase() } else { c.to_lowercase().next().unwrap_or(c) }
}

pub fn lower(s: &str) -> Vec<char> {
    s.chars().map(fold).collect()
}

/// Find the first match, then tighten and score it backwards without allocating.
pub fn score(hay: &str, needle: &[char], limit: usize) -> Option<i32> {
    if needle.is_empty() {
        return Some(0);
    }
    let mut chars = hay.chars();
    let mut end = 0;
    for &target in needle {
        end += chars.by_ref().take(limit - end).position(|c| fold(c) == target)? + 1;
    }
    let mut rev = hay[..hay.len() - chars.as_str().len()].chars().rev().peekable();
    let mut total = 0;
    for (i, &target) in needle.iter().rev().enumerate() {
        let gap = rev.by_ref().position(|c| fold(c) == target)?;
        end -= gap + 1;
        total += 16;
        if !rev.peek().is_some_and(|&c| fold(c).is_alphanumeric()) {
            total += 12;
        }
        if i > 0 {
            total += if gap == 0 { 20 } else { -(gap.min(10) as i32) };
        }
    }
    Some(total - end.min(30) as i32 / 2)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sc(hay: &str, needle: &str) -> Option<i32> {
        score(hay, &lower(needle), usize::MAX)
    }

    #[test]
    fn empty_needle_matches_with_zero() {
        assert_eq!(sc("anything", ""), Some(0));
        assert_eq!(sc("", ""), Some(0));
    }

    #[test]
    fn non_match_returns_none() {
        assert_eq!(sc("hello world", "xyz"), None);
        assert_eq!(sc("abc", "abcd"), None);
        assert_eq!(sc("abc", "cba"), None);
    }

    #[test]
    fn case_insensitive_and_unicode() {
        assert!(sc("CoffeeCopy Clipboard", "cc").is_some());
        assert!(sc("Água Café", "água").is_some());
        assert_eq!(lower("ÁBC"), vec!['á', 'b', 'c']);
    }

    #[test]
    fn unicode_limit_and_exact_scores() {
        assert_eq!(score("🦀Ábc", &lower("ábc"), 3), None);
        assert_eq!(score("🦀Ábc", &lower("ábc"), 4), Some(100));
        assert_eq!(sc("a________abc", "abc"), Some(96));
        assert_eq!(sc("a------------b", "ab"), Some(46));
    }

    #[test]
    fn consecutive_beats_scattered() {
        let tight = sc("hello world", "world").unwrap();
        let spread = sc("w o r l d", "world").unwrap();
        assert!(tight > spread, "expected {tight} > {spread}");
    }

    #[test]
    fn word_boundary_beats_mid_word() {
        let boundary = sc("foo bar", "bar").unwrap();
        let mid = sc("foobar", "bar").unwrap();
        assert!(boundary > mid, "expected {boundary} > {mid}");
    }

    #[test]
    fn backward_pass_tightens_span() {
        // 'a' appears early and again right before "bc"; backward pass should pick the tight "abc"
        let s = sc("a________abc", "abc").unwrap();
        let scattered = sc("a________xbc", "abc").unwrap();
        assert!(s > scattered, "expected {s} > {scattered}");
    }
}
