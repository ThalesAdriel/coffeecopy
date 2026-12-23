//! Fuzzy search (subsequence matching with bonuses), fzf style.

/// Lowercase without accents, so "agua" finds "Água" (and the other way around).
fn fold(c: char) -> char {
    if c.is_ascii() {
        c.to_ascii_lowercase()
    } else {
        strip_accent(c.to_lowercase().next().unwrap_or(c))
    }
}

/// Base letter of a lowercase accented Latin letter (and of the Russian ё).
fn strip_accent(c: char) -> char {
    match c {
        'à'..='å' | 'ā' | 'ă' | 'ą' | 'ǎ' | 'ǟ' | 'ǡ' | 'ǻ' | 'ȁ' | 'ȃ' | 'ȧ' | 'ḁ' | 'ạ' | 'ả'
        | 'ấ' | 'ầ' | 'ẩ' | 'ẫ' | 'ậ' | 'ắ' | 'ằ' | 'ẳ' | 'ẵ' | 'ặ' => 'a',
        'ḃ' | 'ḅ' | 'ḇ' => 'b',
        'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' | 'ḉ' => 'c',
        'ď' | 'đ' | 'ḋ' | 'ḍ' | 'ḏ' | 'ḑ' | 'ḓ' => 'd',
        'è'..='ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' | 'ȅ' | 'ȇ' | 'ȩ' | 'ḕ' | 'ḗ' | 'ḙ' | 'ḛ' | 'ḝ'
        | 'ẹ' | 'ẻ' | 'ẽ' | 'ế' | 'ề' | 'ể' | 'ễ' | 'ệ' => 'e',
        'ḟ' => 'f',
        'ĝ' | 'ğ' | 'ġ' | 'ģ' | 'ǧ' | 'ǵ' | 'ḡ' => 'g',
        'ĥ' | 'ħ' | 'ȟ' | 'ḣ' | 'ḥ' | 'ḧ' | 'ḩ' | 'ḫ' | 'ẖ' => 'h',
        'ì'..='ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' | 'ı' | 'ǐ' | 'ȉ' | 'ȋ' | 'ḭ' | 'ḯ' | 'ỉ' | 'ị' => 'i',
        'ĵ' | 'ǰ' => 'j',
        'ķ' | 'ǩ' | 'ḱ' | 'ḳ' | 'ḵ' => 'k',
        'ĺ' | 'ļ' | 'ľ' | 'ł' | 'ḷ' | 'ḹ' | 'ḻ' | 'ḽ' => 'l',
        'ḿ' | 'ṁ' | 'ṃ' => 'm',
        'ñ' | 'ń' | 'ņ' | 'ň' | 'ǹ' | 'ṅ' | 'ṇ' | 'ṉ' | 'ṋ' => 'n',
        'ò'..='ö' | 'ø' | 'ō' | 'ŏ' | 'ő' | 'ơ' | 'ǒ' | 'ǫ' | 'ǭ' | 'ȍ' | 'ȏ' | 'ȫ' | 'ȭ' | 'ȯ'
        | 'ȱ' | 'ṍ' | 'ṏ' | 'ṑ' | 'ṓ' | 'ọ' | 'ỏ' | 'ố' | 'ồ' | 'ổ' | 'ỗ' | 'ộ' | 'ớ' | 'ờ' | 'ở'
        | 'ỡ' | 'ợ' => 'o',
        'ṕ' | 'ṗ' => 'p',
        'ŕ' | 'ŗ' | 'ř' | 'ȑ' | 'ȓ' | 'ṙ' | 'ṛ' | 'ṝ' | 'ṟ' => 'r',
        'ś' | 'ŝ' | 'ş' | 'š' | 'ș' | 'ṡ' | 'ṣ' | 'ṥ' | 'ṧ' | 'ṩ' => 's',
        'ţ' | 'ť' | 'ŧ' | 'ț' | 'ṫ' | 'ṭ' | 'ṯ' | 'ṱ' | 'ẗ' => 't',
        'ù'..='ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' | 'ư' | 'ǔ' | 'ǖ' | 'ǘ' | 'ǚ' | 'ǜ' | 'ȕ'
        | 'ȗ' | 'ṳ' | 'ṵ' | 'ṷ' | 'ṹ' | 'ṻ' | 'ụ' | 'ủ' | 'ứ' | 'ừ' | 'ử' | 'ữ' | 'ự' => 'u',
        'ṽ' | 'ṿ' => 'v',
        'ŵ' | 'ẁ' | 'ẃ' | 'ẅ' | 'ẇ' | 'ẉ' | 'ẘ' => 'w',
        'ẋ' | 'ẍ' => 'x',
        'ý' | 'ÿ' | 'ŷ' | 'ȳ' | 'ẏ' | 'ẙ' | 'ỳ' | 'ỵ' | 'ỷ' | 'ỹ' => 'y',
        'ź' | 'ż' | 'ž' | 'ẑ' | 'ẓ' | 'ẕ' => 'z',
        'ё' => 'е',
        _ => c,
    }
}

/// Accents stored as separate characters after the letter (common in text that comes from a Mac).
fn is_combining(c: char) -> bool {
    ('\u{300}'..='\u{36f}').contains(&c)
}

pub fn lower(s: &str) -> Vec<char> {
    s.chars().filter(|&c| !is_combining(c)).map(fold).collect()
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
        assert_eq!(lower("ÁBC"), vec!['a', 'b', 'c']);
    }

    #[test]
    fn accents_are_ignored_on_both_sides() {
        for (hay, needle) in [
            ("Água", "agua"), ("agua", "água"), ("AÇÃO", "acao"), ("Configurações", "configuracoes"),
            ("você já pôde", "voce ja pode"), ("El Niño", "nino"), ("Crème brûlée", "creme brulee"),
            ("Łódź", "lodz"), ("Tiếng Việt", "tieng viet"), ("Ёлка", "елка"),
        ] {
            assert!(sc(hay, needle).is_some(), "{needle:?} should find {hay:?}");
        }
        // an accent changes nothing in the score
        assert_eq!(sc("São João", "sao joao"), sc("Sao Joao", "sao joao"));
        // accents stored as separate characters, in the text or in the search
        assert!(sc("A\u{301}gua", "agua").is_some());
        assert!(sc("Água", "a\u{301}gua").is_some());
    }

    #[test]
    fn different_letters_stay_different() {
        assert_eq!(sc("água", "ague"), None);
        assert_eq!(sc("мой", "мои"), None); // й is a letter of its own, not an accented и
        assert_eq!(lower("日本語 中文 한글 ß æ"), "日本語 中文 한글 ß æ".chars().collect::<Vec<_>>());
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
