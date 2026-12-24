//! The contents of a plain text. Such a file is one chapter, and stays one: its places are offsets into the whole of it. But most of them
//! have lines that name their parts, "Глава 5", "ЧАСТЬ ВТОРАЯ", "Пролог", "# Heading", and these make a list with places.
//! Only what is clearly a heading is taken: a line too few is no loss, a wrong one is a stumbling block.
use super::{beside::Style, Run, TocEntry};

/// What a book calls its parts, and the words that stand alone.
const PARTS: [&str; 11] = ["глава", "часть", "книга", "том", "раздел", "акт", "chapter", "part", "book", "volume", "act"];
const ALONE: [&str; 16] = [
    "пролог", "эпилог", "предисловие", "послесловие", "вступление", "введение", "заключение", "интерлюдия", "примечания",
    "prologue", "epilogue", "preface", "foreword", "afterword", "introduction", "interlude",
];
/// Numbers in words by how they begin, for the ends differ: "первая", "первый", "первое".
const NUMBERS: [&str; 32] = [
    "перв", "втор", "трет", "четверт", "четвёрт", "пят", "шест", "седьм", "восьм", "девят", "десят", "одиннадцат", "двенадцат", "тринадцат",
    "четырнадцат", "пятнадцат", "шестнадцат", "семнадцат", "восемнадцат", "девятнадцат", "двадцат", "тридцат", "сороков", "пятидесят",
    "шестидесят", "семидесят", "восьмидесят", "девяност", "сот", "последн", "пятьдесят", "шестьдесят",
];
/// And those that are always the same.
const WHOLE: [&str; 41] = [
    "один", "одна", "одно", "два", "две", "три", "четыре", "семь", "восемь", "сорок", "one", "two", "three", "four", "five", "six", "seven", "eight",
    "nine", "ten", "eleven", "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen", "twenty", "first", "second",
    "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth", "tenth", "last",
];
/// More characters than this are a sentence.
const LONGEST: usize = 90;

struct Line<'a> {
    /// Its first character in the text, without the space before it.
    at: usize,
    text: &'a str,
}

fn lines(text: &str) -> Vec<Line<'_>> {
    let mut at = 0;
    text.split('\n')
        .map(|line| {
            let space = |c: char| c.is_whitespace() || c == '\u{feff}';
            let inner = line.trim_start_matches(space);
            let from = at + line[..line.len() - inner.len()].chars().count();
            at += line.chars().count() + 1;
            Line { at: from, text: inner.trim_end_matches(space) }
        })
        .collect()
}

/// "5", "XII", "двадцать первая", "the third": how many of the words are a number.
fn number(words: &[&str]) -> usize {
    let sign = |c: char| matches!(c, '.' | ':' | ',' | '\u{2014}' | '\u{2013}' | '-');
    let one = |word: &str| {
        let word = word.trim_end_matches(sign);
        let small = word.to_lowercase();
        !word.is_empty()
            && (word.chars().all(|c| c.is_ascii_digit()) && word.len() <= 4
                // Many typed the Russian letter that looks like a Roman ten.
                || word.chars().all(|c| "IVXLC\u{425}".contains(c)) && word.chars().count() <= 8
                || WHOLE.contains(&small.as_str())
                || NUMBERS.iter().any(|begin| small.strip_prefix(begin).is_some_and(|end| end.chars().count() <= 3)))
    };
    let count = words.iter().take(3).take_while(|word| one(word)).count();
    // A sign ends the number: "Глава 5. Два капитана".
    words[..count].iter().position(|word| word.ends_with(sign)).map_or(count, |n| n + 1)
}

/// Whether a line names a part of the book, and only that.
fn names_a_part(line: &str) -> bool {
    if line.chars().count() > LONGEST || line.ends_with([',', ';', ':', '-', '\u{2014}']) {
        return false;
    }
    let words: Vec<&str> = line.split_whitespace().collect();
    let Some(first) = words.first().filter(|word| word.chars().next().is_some_and(char::is_uppercase)) else { return false };
    let bare = first.trim_end_matches(['.', ':']).to_lowercase();
    let rest = if PARTS.contains(&bare.as_str()) && *first == first.trim_end_matches(['.', ':']) {
        match number(&words[1..]) {
            0 => return false,
            count => &words[1 + count..],
        }
    } else if ALONE.contains(&bare.as_str()) {
        &words[1..]
    } else {
        return false;
    };
    // What follows is a name, not the rest of a sentence: "Глава 5 посвящена морю", "Часть первая была скучной."
    let before = words[words.len() - rest.len() - 1];
    let named = rest.first().is_none_or(|word| {
        let begins = word.trim_start_matches(['\u{ab}', '"', '(', '\u{201c}', '\u{2014}', '\u{2013}', '-']).chars().next();
        let dash = matches!(*word, "\u{2014}" | "\u{2013}" | "-");
        dash || begins.is_some_and(|c| c.is_uppercase() || c.is_ascii_digit() || before.ends_with(['.', ':']))
    });
    let numbered = PARTS.contains(&bare.as_str());
    named && (numbered || rest.is_empty() || before.ends_with(['.', ':'])) && (rest.len() < 12)
}

/// How large the part is that a line names, 0 for the largest. `None` for a prologue, which stands beside any of them.
fn rank(line: &str) -> Option<u8> {
    let first = line.split_whitespace().next().unwrap_or("").trim_end_matches(['.', ':']).to_lowercase();
    match first.as_str() {
        "книга" | "том" | "book" | "volume" => Some(0),
        "часть" | "раздел" | "акт" | "part" | "act" => Some(1),
        "глава" | "chapter" => Some(2),
        _ => None,
    }
}

/// Turns the ranks into levels without gaps: chapters lie in parts only where there are parts.
fn levels(ranks: &[Option<u8>]) -> Vec<u8> {
    let mut used: Vec<u8> = ranks.iter().flatten().copied().collect();
    used.sort_unstable();
    used.dedup();
    let deepest = used.len().saturating_sub(1) as u8;
    let mut within = false;
    let level = |rank: &Option<u8>| match rank {
        Some(rank) => {
            let level = used.binary_search(rank).unwrap_or(0) as u8;
            within |= level < deepest;
            level
        }
        // Before the first part it stands beside the parts, later beside their chapters.
        None => if within { deepest } else { 0 },
    };
    ranks.iter().map(level).collect()
}

/// The signs of a heading in Markdown: how many characters stand before its words, and the words.
fn marked(line: &str) -> Option<(usize, &str)> {
    let signs = line.len() - line.trim_start_matches('#').len();
    let rest = &line[signs..];
    let words = rest.trim_start_matches([' ', '\t']);
    let before = line.len() - words.len();
    // "## Heading ##" ends with some too.
    let own = words.trim_end_matches('#');
    let words = if own.ends_with([' ', '\t']) { own.trim_end() } else { words };
    ((1..=6).contains(&signs) && before > signs && !words.is_empty()).then_some((before, words))
}

/// The headings of a text with their places, and the signs before them that nobody needs to see.
pub(super) fn find(text: &str) -> (Vec<TocEntry>, Vec<Run>) {
    let lines = lines(text);
    let (mut found, mut hidden): (Vec<(usize, TocEntry)>, Vec<Run>) = Default::default();
    let mut ranks = Vec::new();
    let mut code = false;
    // In a text without empty lines a heading stands behind the end of a paragraph, or under another one.
    let empty = |n: Option<usize>| n.and_then(|n| lines.get(n)).is_none_or(|line| line.text.is_empty());
    let after = |line: &str| line.ends_with(['.', '!', '?', '\u{2026}', '"', '\u{bb}', '*']) || names_a_part(line);
    for (n, line) in lines.iter().enumerate() {
        if line.text.starts_with("```") || line.text.starts_with("~~~") {
            code = !code;
        }
        if code || line.text.is_empty() {
            continue;
        }
        let entry = |title: String, at: usize| (n, TocEntry { title, offset: at, ..TocEntry::default() });
        if let Some((signs, words)) = marked(line.text) {
            hidden.push(Run { from: line.at, to: line.at + signs, style: Style { hidden: true, ..Style::default() } });
            let end = line.text.chars().count();
            let last = signs + words.chars().count();
            if last < end {
                hidden.push(Run { from: line.at + last, to: line.at + end, style: Style { hidden: true, ..Style::default() } });
            }
            found.push(entry(words.to_owned(), line.at));
            // Behind those of words: somebody may use both.
            ranks.push(Some(10 + line.text.len() as u8 - line.text.trim_start_matches('#').len() as u8));
        } else if names_a_part(line.text) && (empty(n.checked_sub(1)) || empty(Some(n + 1)) || after(lines[n - 1].text)) {
            // Its name often stands in the line below.
            let name = lines[n + 1..].iter().take(2).position(|line| !line.text.is_empty()).map(|k| n + 1 + k);
            let name = name.filter(|&k| is_name(lines[k].text) && empty(Some(k + 1)) && words_only(line.text));
            let title = line.text.trim_end_matches('.');
            ranks.push(rank(line.text));
            found.push(entry(name.map_or_else(|| title.to_owned(), |k| format!("{title}. {}", lines[k].text)), line.at));
        }
    }
    // The contents that the text itself prints, three headings or more one under the other, are none. The last of them may be the
    // first real one: then the same words stood there before, and a story follows.
    let near = |a: usize, b: usize| lines[a + 1..b].iter().all(|line| line.text.is_empty());
    let next = |n: usize| found.get(n + 1).map_or(lines.len(), |next| next.0);
    let goes_on = |a: &str, b: &str| a.strip_prefix(b).is_some_and(|rest| !rest.starts_with(char::is_alphanumeric));
    let small: Vec<String> = found.iter().map(|(_, entry)| entry.title.to_lowercase()).collect();
    let same = |a: usize, b: usize| goes_on(&small[a], &small[b]) || goes_on(&small[b], &small[a]);
    let printed: Vec<bool> = (0..found.len())
        .map(|n| {
            let row = |from: usize| from + 2 < found.len() && near(found[from].0, found[from + 1].0) && near(found[from + 1].0, found[from + 2].0);
            // So many headings in one text: no book prints them all twice.
            let among = found.len() <= 20_000 && (row(n) || n > 0 && row(n - 1) || n > 1 && row(n - 2));
            let alike = |k: &usize| same(*k, n);
            among && ((0..n).any(|k| alike(&k)) && near(found[n].0, next(n)) || (n + 1..found.len()).any(|k| alike(&k)))
        })
        .collect();
    let (list, ranks): (Vec<TocEntry>, Vec<_>) =
        found.into_iter().zip(ranks).zip(printed).filter(|(_, printed)| !printed).map(|(((_, entry), rank), _)| (entry, rank)).unzip();
    let list = list.into_iter().zip(levels(&ranks)).map(|(entry, level)| TocEntry { level, ..entry }).collect();
    (list, hidden)
}

/// Only "Глава 5", without a name of its own.
fn words_only(line: &str) -> bool {
    line.split_whitespace().count() <= 4 && !line.trim_end_matches('.').contains(['.', ':', '\u{2014}'])
}

/// A short line without an end: the name of a chapter.
fn is_name(line: &str) -> bool {
    line.chars().count() <= 60
        && line.chars().next().is_some_and(|c| c.is_uppercase() || c == '\u{ab}')
        && !line.ends_with(['.', ',', ';', ':', '!', '?', '\u{2026}', '-', '\u{2014}'])
        && !names_a_part(line)
        && marked(line).is_none()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn titles(text: &str) -> Vec<String> {
        let chars: Vec<char> = text.chars().collect();
        find(text)
            .0
            .into_iter()
            .map(|entry| {
                let there: String = chars[entry.offset..].iter().take(3).collect();
                assert!(there.starts_with('#') || entry.title.starts_with(&there), "{} at {there:?}", entry.title);
                entry.title
            })
            .collect()
    }

    #[test]
    fn lines_that_name_a_part_are_headings() {
        for line in [
            "Глава 5", "Глава 12.", "ГЛАВА ПЯТАЯ", "Глава двадцать первая", "Часть вторая", "ЧАСТЬ III", "Книга первая. Море", "Глава 5. два капитана",
            "Глава 7 Возвращение домой", "Глава седьмая — Возвращение", "Том 2", "Пролог", "ЭПИЛОГ", "Эпилог. Через десять лет", "Chapter 4: The Sea",
            "Part Two", "PROLOGUE", "Глава последняя", "Глава сорок вторая «Маяк»", "Глава \u{425}\u{425}I", "Глава семь", "Часть четырнадцатая",
        ] {
            assert!(names_a_part(line), "{line}");
        }
        for line in [
            "Глава 5 посвящена морю, и в ней много ветра.", "Часть людей ушла", "Глава семьи молчал", "часть пятая", "Книга лежала на столе", "Пролог был коротким",
            "Том вышел на крыльцо", "Глава", "Глава 5,", "Книга семьи", "Часть третьего отряда ушла", "Содержание", "Введение в курс дела заняло час", "Partly cloudy", "Глава первая была о том, как они плыли, и вторая была о том же",
        ] {
            assert!(!names_a_part(line), "{line}");
        }
    }

    #[test]
    fn a_plain_text_gets_its_contents() {
        let text = "Морская повесть\n\nСодержание\n\nГлава 1\nГлава 2\nЭпилог\n\n\nГлава 1\n\nЛодка пришла к вечеру.\n\n   ГЛАВА 2\n\nБуря\n\nВетер был северный.\nГлава 3 ещё не написана.\n\n\
                    Эпилог\n\nВот и всё.\n";
        assert_eq!(titles(text), ["Глава 1", "ГЛАВА 2. Буря", "Эпилог"]);
        // The contents at the end, as in old books.
        assert_eq!(titles("Глава 1\n\nЛодка.\n\nГлава 2\n\nВетер.\n\nГлава 3\n\nМаяк.\n\nГлава 1\nГлава 2\nГлава 3\n"), ["Глава 1", "Глава 2", "Глава 3"]);
        // A part and its first chapter are two headings.
        assert_eq!(titles("Часть первая\n\nГлава 1\n\nЛодка.\n\nЧасть вторая\n\nГлава 1\n\nВетер."), ["Часть первая", "Глава 1", "Часть вторая", "Глава 1"]);
        // Without empty lines, with the line ends of Windows.
        assert_eq!(titles("Глава 1\r\nЛодка пришла.\r\nГлава 2\r\nВетер был северный, и об этом\r\nГлава 3 говорит.\r\n"), ["Глава 1", "Глава 2"]);
        assert!(titles("Лодка пришла к вечеру.\n\nВетер был северный.\n").is_empty() && titles("").is_empty());
        assert_eq!(titles("\u{feff}Пролог\n\nЛодка."), ["Пролог"]);
    }

    #[test]
    fn chapters_lie_in_their_parts() {
        let levels = |text: &str| find(text).0.into_iter().map(|entry| (entry.title, entry.level)).collect::<Vec<_>>();
        let told = |list: &[(&str, u8)]| list.iter().map(|(title, level)| ((*title).to_owned(), *level)).collect::<Vec<_>>();
        let parts = "Пролог\n\nЛодка.\n\nЧасть первая\n\nГлава 1\n\nЛодка.\n\nИнтерлюдия\n\nВетер.\n\nЧасть вторая\n\nГлава 2\n\nМаяк.\n\nЭпилог\n\nВсё.";
        let wanted = [("Пролог", 0), ("Часть первая", 0), ("Глава 1", 1), ("Интерлюдия", 1), ("Часть вторая", 0), ("Глава 2", 1), ("Эпилог", 1)];
        assert_eq!(levels(parts), told(&wanted));
        assert_eq!(levels("Пролог\n\nЛодка.\n\nГлава 1\n\nВетер.\n\nЭпилог\n\nВсё."), told(&[("Пролог", 0), ("Глава 1", 0), ("Эпилог", 0)]));
        assert_eq!(levels("## Море\n\nа\n\n### Лодка\n\nб\n\n## Ветер\n\nв"), told(&[("Море", 0), ("Лодка", 1), ("Ветер", 0)]));
    }

    #[test]
    fn the_signs_of_markdown_are_no_part_of_the_words() {
        let text = "# Маяк\n\nЛодка пришла.\n\n## Глава 1 ##\n\n```\n# no heading\n```\n\n#5 is none, nor #\n\n####### nor this\n\n  ### C#\n";
        let (list, hidden) = find(text);
        assert_eq!(list.iter().map(|entry| entry.title.as_str()).collect::<Vec<_>>(), ["Маяк", "Глава 1", "C#"]);
        let chars: Vec<char> = text.chars().collect();
        let gone: Vec<String> = hidden.iter().map(|run| chars[run.from..run.to].iter().collect()).collect();
        assert_eq!(gone, ["# ", "## ", " ##", "### "]);
    }
}
