//! Search in the text of a book: case does not matter, "ё" is "е", runs of
//! spaces match any space. Offsets are in characters, like positions.

fn fold(c: char) -> char {
    match c {
        'ё' | 'Ё' => 'е',
        c if c.is_whitespace() => ' ',
        c => c.to_lowercase().next().unwrap_or(c),
    }
}

/// Folded characters of a text, with the character offset of each.
fn folded(text: &str) -> Vec<(char, usize)> {
    let mut out = Vec::with_capacity(text.len());
    let mut space = false;
    for (offset, c) in text.chars().enumerate() {
        let f = fold(c);
        if f == ' ' {
            if space {
                continue;
            }
            space = true;
        } else {
            space = false;
        }
        out.push((f, offset));
    }
    out
}

/// Character offsets where `query` starts in `text`, at most `limit` of them,
/// with the length of each match in characters of `text`.
pub fn find(text: &str, query: &str, limit: usize) -> Vec<(usize, usize)> {
    let needle: Vec<char> = folded(query.trim()).into_iter().map(|(c, _)| c).collect();
    if needle.is_empty() {
        return Vec::new();
    }
    let hay = folded(text);
    let mut hits = Vec::new();
    let mut i = 0;
    while i + needle.len() <= hay.len() && hits.len() < limit {
        if hay[i..i + needle.len()].iter().map(|(c, _)| *c).eq(needle.iter().copied()) {
            let start = hay[i].1;
            let end = hay[i + needle.len() - 1].1 + 1;
            hits.push((start, end - start));
            i += needle.len();
        } else {
            i += 1;
        }
    }
    hits
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn case_yo_and_spaces_do_not_matter() {
        let text = "Ёлка. Ещё одна ЁЛКА,\nи  ёлка";
        assert_eq!(find(text, "елка", 10), [(0, 4), (15, 4), (24, 4)]);
        assert_eq!(find(text, "ещё одна", 10), [(6, 8)]);
        assert_eq!(find(text, "и ёлка", 10), [(21, 7)]);
        assert_eq!(find(text, "ёлка", 2).len(), 2);
        assert!(find(text, "  ", 10).is_empty());
    }
}
