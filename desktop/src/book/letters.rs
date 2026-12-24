//! Letters: how they are compared, and the signs a printer would use for what was typed.

/// Stands in the text of a chapter where a picture is.
pub const PICTURE: char = '\u{fffc}';
/// Set instead of characters that are not seen: soft hyphens, the second and third dot of an ellipsis.
pub const NOTHING: char = '\u{200b}';

/// A character as it is compared: case does not matter, nor the two dots of the Russian "yo"; all dashes, quotation marks and
/// spaces are alike. `None` for what nobody sees, soft hyphens and accents.
pub fn fold_char(c: char) -> Option<char> {
    Some(match c {
        '\u{ad}' | '\u{200b}'..='\u{200d}' | '\u{2060}' | '\u{feff}' | '\u{300}' | '\u{301}' => return None,
        // "yo" is "ye", as people type it.
        '\u{451}' | '\u{401}' => '\u{435}',
        '\u{2010}'..='\u{2015}' | '\u{2212}' => '-',
        '\u{ab}' | '\u{bb}' | '\u{201c}'..='\u{201f}' => '"',
        '\u{2018}'..='\u{201b}' | '\u{2bc}' => '\'',
        c if c.is_whitespace() => ' ',
        c if c.is_ascii() => c.to_ascii_lowercase(),
        c => c.to_lowercase().next().unwrap_or(c),
    })
}

/// For names that are compared and for the search on the shelf.
pub fn fold(text: &str) -> String {
    text.chars().filter_map(fold_char).collect()
}

/// The characters to set for a paragraph: the same number of them, but with the signs a printer would use.
pub fn dress(chars: &[char], out: &mut Vec<char>) {
    out.clear();
    out.extend_from_slice(chars);
    let russian =
        chars.iter().filter(|c| ('\u{400}'..'\u{460}').contains(*c)).count() * 2 > chars.iter().filter(|c| c.is_alphabetic()).count();
    let guillemets = chars.contains(&'\u{ab}');
    let mut open = false;
    let mut n = 0;
    while n < chars.len() {
        let c = chars[n];
        let before = n.checked_sub(1).map(|i| chars[i]);
        let after = chars.get(n + 1).copied();
        let starts = before.is_none_or(|b| {
            b.is_whitespace()
                || matches!(b, '(' | '[' | '\u{ab}' | '\u{201e}' | '\u{2014}' | '\u{2013}' | '-' | '"' | '\'' | '\u{2018}' | '\u{201c}')
        });
        out[n] = match c {
            '\u{ad}' | '\u{feff}' | '\u{2060}' => NOTHING,
            '\t' | '\n' | '\r' | '\u{a0}' | '\u{202f}' => ' ',
            // Direct speech, and a dash between words, typed as a hyphen.
            '-' | '\u{2013}' if before.is_none() && after.is_some_and(|a| !a.is_ascii_digit()) => '\u{2014}',
            '-' | '\u{2013}' if before.is_some_and(char::is_whitespace) && after.is_some_and(char::is_whitespace) => '\u{2014}',
            '"' => {
                let opens = starts && after.is_some_and(|a| !a.is_whitespace()) && !open;
                open = opens;
                match (russian, guillemets, opens) {
                    (true, false, true) => '\u{ab}',
                    (true, false, false) => '\u{bb}',
                    (true, true, true) => '\u{201e}',
                    (false, _, true) | (true, true, false) => '\u{201c}',
                    (false, _, false) => '\u{201d}',
                }
            }
            '\'' if starts && after.is_some_and(char::is_alphanumeric) => '\u{2018}',
            '\'' => '\u{2019}',
            '.' if after == Some('.') && chars.get(n + 2) == Some(&'.') && !matches!(before, Some('.' | '?' | '!')) => {
                out[n] = '\u{2026}';
                out[n + 1] = NOTHING;
                out[n + 2] = NOTHING;
                n += 3;
                continue;
            }
            c => c,
        };
        n += 1;
    }
}

/// A title or a few words in one line, dressed.
pub fn dressed(text: &str) -> String {
    let chars: Vec<char> = text.split_whitespace().collect::<Vec<_>>().join(" ").chars().collect();
    let mut out = Vec::new();
    dress(&chars, &mut out);
    out.into_iter().filter(|c| *c != NOTHING).collect()
}

/// Letters that a bookmark shows of its text.
const BEGINNING: usize = 160;

/// The words a marked place begins with, cut at a word. The title of the chapter, when the text repeats it at its top, says
/// nothing about the place and is passed over.
pub fn beginning(text: &str, title: &str, offset: usize) -> String {
    let title = title.trim();
    let heading = if !title.is_empty() && text.starts_with(title) { title.chars().count() } else { 0 };
    let from = if offset < heading { heading } else { offset };
    let rest = text.char_indices().nth(from).map_or("", |(byte, _)| &text[byte..]);
    let mut words = String::new();
    let mut length = 0;
    for word in rest.split_whitespace().filter(|word| !word.chars().all(|c| c == PICTURE)) {
        let more = word.chars().count() + 1;
        if length > 0 && length + more > BEGINNING {
            words.push('\u{2026}');
            break;
        }
        if length > 0 {
            words.push(' ');
        }
        words.push_str(word);
        length += more;
    }
    dressed(&words)
}

/// Whether one line may end and the next begin between these two. Japanese and Chinese write without spaces, but no line begins with a full
/// stop or a closing bracket there, and none ends with an opening one.
pub fn may_part(before: char, after: char) -> bool {
    let closes = matches!(
        after,
        '\u{3001}' | '\u{3002}' | '\u{3005}' | '\u{3009}' | '\u{300b}' | '\u{300d}' | '\u{300f}' | '\u{3011}' | '\u{30fb}' | '\u{30fc}'
    ) || matches!(after, '\u{ff01}' | '\u{ff09}' | '\u{ff0c}' | '\u{ff0e}' | '\u{ff1a}' | '\u{ff1b}' | '\u{ff1f}');
    let opens = matches!(before, '\u{3008}' | '\u{300a}' | '\u{300c}' | '\u{300e}' | '\u{3010}' | '\u{ff08}');
    // An accent stays on its letter.
    !closes && !opens && !matches!(after, '\u{300}'..='\u{36f}')
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::samples::rows;

    #[test]
    fn letters_are_compared_as_people_type_them() {
        assert_eq!(fold("\u{401}\u{416}\u{a0}A"), "\u{435}\u{436} a");
        assert_eq!(fold("\u{ab}a\u{ad}b\u{bb} \u{2014} c\u{301}"), "\"ab\" - c");
    }

    #[test]
    fn signs_are_dressed_one_for_one() {
        for (typed, set) in rows::<(String, String)>("letters.dress") {
            let chars: Vec<char> = typed.chars().collect();
            let mut out = vec![];
            dress(&chars, &mut out);
            assert_eq!(out.len(), chars.len());
            assert_eq!(out.into_iter().filter(|c| *c != NOTHING).collect::<String>(), set, "{typed}");
        }
    }

    #[test]
    fn a_mark_is_known_by_its_first_words() {
        let long = format!("One two \u{fffc} three {}", "four five ".repeat(40));
        assert!(beginning(&long, "", 0).starts_with("One two three four") && beginning(&long, "", 0).ends_with("\u{2026}"));
        assert!(beginning(&long, "", 0).chars().count() <= BEGINNING + 1);
        assert_eq!(beginning("One two", "", 4), "two");
        assert_eq!(beginning("One", "", 99), "");
        // A mark at the top of a chapter: its title stands beside the mark anyway.
        let text = "The stairs\n\nHe went down.\n\n- It was late.";
        assert_eq!(beginning(text, "The stairs", 0), "He went down. \u{2014} It was late.");
        assert_eq!(beginning(text, "The stairs", 5), "He went down. \u{2014} It was late.");
        assert_eq!(beginning(text, "The stairs", 27), "\u{2014} It was late.");
        assert_eq!(beginning(text, "", 0), "The stairs He went down. \u{2014} It was late.");
    }
}
