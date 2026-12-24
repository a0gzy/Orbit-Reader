//! The plain text of a chapter, seen as a compositor sees it: paragraphs, headings, breaks between scenes, pictures.
//!
//! Places in a book are characters of exactly the text that the core gives, the same on every device. So nothing here
//! adds or takes away a character: a block is a range of them, and what is set instead of a character (a dash for a
//! hyphen, a real quotation mark for a straight one) takes its place one for one.
use super::words;
use crate::book::{
    letters::{NOTHING, PICTURE, fold_char},
    titles::{chapter_words, is_number},
};
use orbit_core::books::{Form, Link, Run};
use std::ops::Range;

/// A chapter as the library gives it.
#[derive(Clone, Debug, Default)]
pub struct Source {
    pub title: String,
    pub text: String,
    /// Words that are set in another way than the rest, and words that lead somewhere in the book, in the order of the text.
    pub runs: Vec<Run>,
    pub links: Vec<Link>,
    /// A plain file, as somebody typed it for his screen.
    pub typed: bool,
    /// What some lines are: cells of tables, items of lists, lines of programs, headings.
    pub forms: Vec<Form>,
    pub pictures: Vec<Drawing>,
    /// Entries of the table of contents inside this chapter: where they begin and what they are called.
    pub headings: Vec<(usize, String)>,
    /// It has no beginning of its own: its title is written nowhere in the book.
    pub goes_on: bool,
}

/// A picture of a chapter: its place in the text and the size of its file in pixels.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drawing {
    pub offset: usize,
    pub file: String,
    pub size: (u32, u32),
    /// The words that the book has for it.
    pub alt: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The name of the chapter where the text repeats it.
    Title,
    Heading,
    /// The second line of a heading: the name of a chapter under its number.
    Under,
    Text,
    /// A line of a verse, of an address, of a list: it ends where the author ended it.
    Verse,
    /// Three stars, a row of dashes: the scene changes.
    Break,
    /// An empty line that the author wanted.
    Blank,
    /// Index into `Source::pictures`.
    Picture(usize),
    /// A paragraph of a list: how deep it lies, and the form in `Source::forms` whose sign stands before it.
    Item {
        depth: u16,
        sign: Option<usize>,
    },
    /// A row of a table that has several cells.
    Table,
    /// A line of a program, by its form.
    Code(usize),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    pub kind: Kind,
    /// What is set, without the white space around it.
    pub chars: Range<usize>,
    /// Where the next block begins: the space between belongs to this one.
    pub until: usize,
}

/// Letters and figures only, small: titles are compared by these.
fn core_of(chars: &[char]) -> String {
    chars.iter().filter(|c| c.is_alphanumeric()).filter_map(|c| fold_char(*c)).collect()
}

/// White space, and what is as invisible as white space.
pub fn blank(c: char) -> bool {
    c.is_whitespace() || matches!(c, NOTHING | '\u{feff}' | '\u{2060}')
}

fn trimmed(chars: &[char], range: Range<usize>) -> Range<usize> {
    let from = range.clone().find(|&i| !blank(chars[i])).unwrap_or(range.end);
    let to = range.rev().find(|&i| !blank(chars[i])).map_or(from, |i| i + 1);
    from..to.max(from)
}

fn is_break(chars: &[char]) -> bool {
    let signs = chars.iter().filter(|c| !blank(**c)).count();
    let plain = |c: &char| {
        blank(*c)
            || matches!(
                c,
                '*' | '-'
                    | '\u{2013}'
                    | '\u{2014}'
                    | '_'
                    | '='
                    | '~'
                    | '#'
                    | '\u{2022}'
                    | '\u{b7}'
                    | '\u{2042}'
                    | '\u{25c7}'
                    | '\u{25c6}'
                    | '\u{25a0}'
                    | '\u{25cf}'
                    | '\u{25cb}'
                    | '\u{2605}'
                    | '\u{2606}'
                    | '\u{2500}'
                    | '+'
            )
    };
    signs > 0 && signs <= 60 && chars.iter().all(plain)
}

/// "Chapter 5", "Part One", "Epilogue", "12", "IV": a short line that names what follows, without a full stop.
fn names_a_part(chars: &[char]) -> bool {
    if chars.len() > 70 {
        return false;
    }
    let line: String = chars.iter().collect();
    let line = line.trim_end_matches('.');
    if line.ends_with(['!', '?', ',', ';', ':', '\u{2026}', '\u{bb}', '"', '\'']) || line.contains(['.', '\u{ab}']) && line.len() > 40 {
        return false;
    }
    let number = |word: &str| {
        !word.is_empty()
            && word.chars().count() <= 8
            && (word.chars().all(|c| c.is_ascii_digit()) || word.chars().all(|c| "IVXLC".contains(c)))
    };
    let mut parts = line.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty());
    let (first, second) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    let words = words::lists();
    let small = first.to_lowercase();
    // "Part two" is a name, "Part of them went home" is a sentence.
    let numbered = words.numbered.has_text(&small) && (is_number(second) || words.last.has_text(&second.to_lowercase()));
    let short = line.split_whitespace().count() <= 9;
    short && (numbered || words.alone.has_text(&small)) || number(line)
}

/// Lines of a text that somebody typed for a screen of eighty letters: each ends where there was no more room, and only an indent, an empty line
/// or a short line before it begins a paragraph.
struct Wrapped {
    /// Length of a full line.
    width: usize,
    /// White space before the lines that go on.
    indent: usize,
}

impl Wrapped {
    /// Looks at the lines of a whole chapter. `None` where every line is a paragraph, or a line of a poem.
    fn of(chars: &[char]) -> Option<Self> {
        let mut lines: Vec<(usize, usize, bool)> = Vec::new();
        let (mut on, mut goes_on) = (0, false);
        for line in chars.split(|c| *c == '\n') {
            let own = trimmed(line, 0..line.len());
            if own.is_empty() {
                goes_on = false;
                continue;
            }
            if goes_on {
                lines.push((own.len(), own.start, line[own.start].is_uppercase()));
                on += 1;
            }
            goes_on = true;
        }
        if on < 12 {
            return None;
        }
        let mut long: Vec<usize> = lines.iter().map(|line| line.0).collect();
        long.sort_unstable();
        let width = long[(long.len() * 19 / 20).min(long.len() - 1)];
        // The indent that most lines have: that of a paragraph is another one.
        let mut indents: Vec<usize> = lines.iter().map(|line| line.1).collect();
        indents.sort_unstable();
        let indent = indents.chunk_by(|a, b| a == b).max_by_key(|same| same.len())?[0];
        let going: Vec<_> = lines.iter().filter(|line| line.1 <= indent).collect();
        let full = going.iter().filter(|line| line.0 * 4 >= width * 3).count();
        // Every line of a poem begins with a capital, in prose only one of ten.
        let capitals = going.iter().filter(|line| line.2).count();
        let good = (50..=100).contains(&width)
            && long[long.len() - 1] <= width + 20
            && full * 20 >= going.len() * 9
            && capitals * 100 <= going.len() * 45;
        good.then_some(Self { width, indent })
    }

    /// Whether the line that ends here goes on in the next one. `from` is where its own words begin.
    fn goes_on(&self, chars: &[char], from: usize, end: usize) -> bool {
        let next = end + 1;
        let stop = chars[next.min(chars.len())..].iter().position(|c| *c == '\n').map_or(chars.len(), |n| next + n);
        let (own, other) = (trimmed(chars, from..end), trimmed(chars, next.min(stop)..stop));
        // The line of the paragraph that ends here, not the whole of it.
        let begun = chars[own.start..own.end].iter().rposition(|c| *c == '\n').map_or(own.start, |n| own.start + n + 1);
        let long = trimmed(chars, begun..own.end).len();
        // Somebody else speaks in the next line, or it is an item of a list.
        let sign = chars.get(other.start).filter(|_| chars.get(other.start + 1) == Some(&' '));
        let closed = chars[..own.end].last().is_some_and(|c| matches!(c, '.' | '!' | '?' | '\u{2026}' | ':'));
        let begins = matches!(sign, Some('*' | '+' | '\u{2022}')) || closed && matches!(sign, Some('-' | '\u{2013}' | '\u{2014}'));
        !own.is_empty() && !other.is_empty() && long * 5 >= self.width * 3 && other.start - next <= self.indent && !begins
    }
}

/// Cuts the text into blocks. Together their ranges `chars.start..until` cover it from the first character to the last.
pub fn blocks(source: &Source, chars: &[char]) -> Vec<Block> {
    let wrapped = if source.typed { Wrapped::of(chars) } else { None };
    let mut out: Vec<Block> = Vec::with_capacity(chars.len() / 90 + 4);
    let mut at = 0;
    while at < chars.len() {
        // A block ends at an empty line; what stands between two such places may have several lines.
        let mut end = at;
        while end < chars.len() && !(chars[end] == '\n' && next_line_is_empty(chars, end + 1)) {
            end += 1;
        }
        let mut until = end;
        while until < chars.len() && matches!(chars[until], '\n' | '\r' | ' ' | '\t') {
            until += 1;
        }
        lines(source, chars, at..end, until, wrapped.as_ref(), &mut out);
        at = until.max(at + 1);
    }
    if out.is_empty() && !chars.is_empty() {
        out.push(Block { kind: Kind::Blank, chars: 0..0, until: chars.len() });
    }
    mark_title(source, chars, &mut out);
    mark_headings(source, chars, &mut out);
    if source.forms.is_empty() { cut_long(chars, out) } else { cut_long(chars, mark_forms(source, chars, out)) }
}

/// Paragraphs longer than this are set in pieces of about so many characters. The time for the lines of a paragraph grows faster than its
/// length, and there are files without any line break: nobody waits for one paragraph of a thousand pages.
const LONGEST: usize = 50_000;
const PIECE: usize = 20_000;

/// Cuts endless paragraphs behind a sentence, or behind a word.
fn cut_long(chars: &[char], blocks: Vec<Block>) -> Vec<Block> {
    if blocks.iter().all(|block| block.chars.len() <= LONGEST) {
        return blocks;
    }
    let mut out = Vec::with_capacity(blocks.len() + chars.len() / PIECE);
    for block in blocks {
        let mut from = block.chars.start;
        let long = matches!(block.kind, Kind::Text | Kind::Item { .. } | Kind::Verse) && block.chars.len() > LONGEST;
        while long && block.chars.end - from > PIECE * 3 / 2 {
            let near = |good: &dyn Fn(usize) -> bool| (from + PIECE..from + PIECE + PIECE / 4).find(|&n| good(n));
            let space = |n: usize| chars[n].is_whitespace() && !chars[n + 1].is_whitespace();
            let sentence = |n: usize| space(n) && matches!(chars[n - 1], '.' | '!' | '?' | '\u{2026}');
            let end = near(&sentence).or_else(|| near(&space)).map_or(from + PIECE, |n| n + 1);
            let last = (from..end).rev().find(|&n| !blank(chars[n])).map_or(end, |n| n + 1);
            out.push(Block { kind: block.kind, chars: from..last, until: end });
            from = end;
        }
        // The sign of an item stands only before its first piece.
        let kind = match block.kind {
            Kind::Item { depth, .. } if from > block.chars.start => Kind::Item { depth, sign: None },
            kind => kind,
        };
        out.push(Block { kind, chars: from..block.chars.end, until: block.until });
    }
    out
}

/// Whether an item brings its sign along: many files write "3)" or a dash and are lists all the same.
fn has_sign(text: &[char]) -> bool {
    let figures = text.iter().take_while(|c| c.is_ascii_digit()).count();
    match text.first() {
        Some('\u{2022}' | '\u{b7}' | '\u{25aa}' | '\u{25e6}' | '\u{2013}' | '\u{2014}' | '-' | '*') => true,
        _ => {
            (1..=3).contains(&figures)
                && matches!(text.get(figures), Some('.' | ')'))
                && text.get(figures + 1).is_none_or(|c| c.is_whitespace())
        }
    }
}

/// Tells the blocks what the file says of their lines: rows of tables, items of lists, lines of programs, headings.
fn mark_forms(source: &Source, chars: &[char], blocks: Vec<Block>) -> Vec<Block> {
    let forms = &source.forms;
    let mut out: Vec<Block> = Vec::with_capacity(blocks.len());
    // Forms that may still hold a block: items lie in each other. The next one that nobody has asked about.
    let (mut open, mut next): (Vec<usize>, usize) = (Vec::new(), 0);
    let count = blocks.len();
    for (n, block) in blocks.into_iter().enumerate() {
        let (from, to) = (block.chars.start, block.chars.end);
        open.retain(|&form| forms[form].to > from);
        while forms.get(next).is_some_and(|form| form.from < to.max(from + 1)) {
            open.extend(Some(next).filter(|&form| forms[form].to > from));
            next += 1;
        }
        if !matches!(block.kind, Kind::Text | Kind::Verse) {
            out.push(block);
            continue;
        }
        let own = |test: &dyn Fn(&Form) -> bool| open.iter().copied().filter(|&form| test(&forms[form])).collect::<Vec<_>>();
        let lines = own(&|form| form.code && form.from >= from && form.to <= to);
        if !lines.is_empty() {
            // The text knows only spaces between the lines of a program. Words before, between or behind them are a paragraph.
            let mut at = from;
            for form in lines.into_iter().map(Some).chain([None]) {
                let (next, end) = form.map_or((to, to), |form| (forms[form].from, forms[form].to));
                let words = trimmed(chars, at..next.max(at));
                if !words.is_empty() {
                    out.push(Block { chars: words, until: next, ..block.clone() });
                }
                if let Some(form) = form {
                    out.push(Block { kind: Kind::Code(form), chars: next..end, until: end });
                }
                at = end;
            }
            if let Some(last) = out.last_mut() {
                last.until = block.until;
            }
            continue;
        }
        let cells = own(&|form| form.column > 0 && form.from >= from);
        let item = open.iter().rev().find(|&&form| forms[form].depth > 0 && forms[form].from <= from);
        let heading = open.iter().find(|&&form| (1..=6).contains(&forms[form].heading) && forms[form].from <= from && forms[form].to >= to);
        let kind = if cells.iter().any(|&cell| forms[cell].from > from) {
            Kind::Table
        } else if let Some(&form) = item {
            let sign = forms[form].from == from && !forms[form].sign.is_empty() && !has_sign(&chars[from..to]);
            Kind::Item { depth: forms[form].depth, sign: sign.then_some(form) }
        } else if heading.is_some_and(|_| to - from < 200 && n + 1 < count) {
            // The second line of one heading.
            let begun = heading.is_some_and(|&form| forms[form].from < from);
            if begun && out.last().is_some_and(|last| last.kind == Kind::Heading) { Kind::Under } else { Kind::Heading }
        } else {
            block.kind
        };
        out.push(Block { kind, ..block });
    }
    // A word and what it means, right under it: the word stands at the edge.
    for n in 1..out.len() {
        let near = chars[out[n - 1].chars.end..out[n].chars.start].iter().filter(|c| **c == '\n').count() == 1;
        if let (Kind::Text | Kind::Verse, Kind::Item { depth: depth @ 1.., sign: None }, true) = (out[n - 1].kind, out[n].kind, near) {
            out[n - 1].kind = Kind::Item { depth: depth - 1, sign: None };
        }
    }
    out
}

fn next_line_is_empty(chars: &[char], from: usize) -> bool {
    chars[from..].iter().take_while(|c| matches!(c, ' ' | '\t' | '\r' | '\n')).any(|c| *c == '\n')
}

/// The lines of one block, up to `until` with the space after them.
fn lines(source: &Source, chars: &[char], range: Range<usize>, until: usize, wrapped: Option<&Wrapped>, out: &mut Vec<Block>) {
    let mut pieces: Vec<(Kind, Range<usize>)> = Vec::new();
    let mut from = range.start;
    for i in range.clone().chain([range.end]) {
        let ends = i == range.end || chars[i] == '\n' && !wrapped.is_some_and(|wrapped| wrapped.goes_on(chars, from, i));
        let picture = !ends && chars[i] == PICTURE;
        if ends || picture {
            let line = trimmed(chars, from..i);
            if !line.is_empty() {
                pieces.push((Kind::Text, line));
            }
            if picture {
                let index = source.pictures.binary_search_by_key(&i, |p| p.offset).unwrap_or(usize::MAX);
                pieces.push((Kind::Picture(index), i..i + 1));
            }
            from = i + 1;
        }
    }
    if pieces.is_empty() {
        pieces.push((Kind::Blank, range.start..range.start));
    }
    // Several short lines one under the other were meant to stand so: a verse, an address, a list.
    let broken = chars[range.clone()].contains(&'\n');
    let texts = pieces.iter().filter(|p| p.0 == Kind::Text).count();
    let short = pieces.iter().filter(|p| p.0 == Kind::Text && p.1.len() <= 64).count();
    // Speech in short lines is a talk, no poem.
    let spoken = pieces
        .iter()
        .filter(|p| p.0 == Kind::Text && matches!(chars[p.1.start], '\u{2014}' | '\u{2013}' | '-' | '\u{ab}' | '"' | '\u{201c}'))
        .count();
    if broken && texts > 1 && short * 10 >= texts * 8 && spoken * 2 < texts {
        pieces.iter_mut().filter(|p| p.0 == Kind::Text).for_each(|p| p.0 = Kind::Verse);
    }
    let count = pieces.len();
    let starts: Vec<usize> = pieces.iter().map(|p| p.1.start).collect();
    for (n, (kind, line)) in pieces.into_iter().enumerate() {
        let kind = if matches!(kind, Kind::Text | Kind::Verse) && is_break(&chars[line.clone()]) { Kind::Break } else { kind };
        let start = if n == 0 { range.start } else { line.start };
        let until = if n + 1 < count { starts[n + 1] } else { until };
        // The space before the first letter belongs to the block too, but is not set.
        debug_assert!(start <= line.start && line.end <= until);
        if start < line.start {
            match out.last_mut() {
                Some(last) => last.until = line.start,
                None => out.push(Block { kind: Kind::Blank, chars: start..start, until: line.start }),
            }
        }
        out.push(Block { kind, chars: line, until });
    }
}

/// The first blocks of a chapter that only repeat its title, perhaps in two lines: "Chapter 12" and its name.
fn mark_title(source: &Source, chars: &[char], blocks: &mut [Block]) {
    let title = core_of(&source.title.chars().collect::<Vec<_>>());
    if title.is_empty() || source.goes_on {
        return;
    }
    // The author may stand above the title on a page of its own. In a story that line is its first sentence, and one that says the same as the
    // title a little later belongs to it too.
    let page = blocks.len() <= 12 && blocks.iter().all(|block| block.chars.len() < 200);
    let (mut rest, mut skipped) = (title.as_str(), false);
    for block in blocks.iter_mut().take(4) {
        if block.kind == Kind::Blank {
            continue;
        }
        if !matches!(block.kind, Kind::Text | Kind::Verse) || block.chars.len() > 200 {
            break;
        }
        let own = core_of(&chars[block.chars.clone()]);
        // Without the word "chapter", when the title is only its number. Abbreviations lost their point above.
        let words = chapter_words().filter(|word| !word.ends_with('.'));
        let bare = words.filter_map(|word| own.strip_prefix(word)).find(|own| !own.is_empty());
        let Some(at) = rest
            .find(&own)
            .filter(|_| !own.is_empty())
            .map(|at| at + own.len())
            .or_else(|| bare.and_then(|b| rest.starts_with(b).then_some(b.len())))
        else {
            // Then the whole title has to follow, as it is written.
            if page && rest.len() == title.len() && block.chars.len() < 100 {
                skipped = true;
                continue;
            }
            break;
        };
        let written = || chars[block.chars.clone()].iter().collect::<String>().trim().to_lowercase();
        if skipped && written() != source.title.trim().to_lowercase() {
            break;
        }
        block.kind = Kind::Title;
        rest = &rest[at..];
        if rest.is_empty() {
            break;
        }
    }
}

fn mark_headings(source: &Source, chars: &[char], blocks: &mut [Block]) {
    for n in 0..blocks.len() {
        // Two lines close to each other are taken for a verse, though they may be "Chapter 5" and its name.
        if !matches!(blocks[n].kind, Kind::Text | Kind::Verse) {
            continue;
        }
        let range = blocks[n].chars.clone();
        // A year in a table, a number in a list.
        let near = source.forms.partition_point(|form| form.from <= range.start);
        let inside = |form: &Form| (form.column > 0 || form.depth > 0 || form.code) && form.to >= range.end;
        if source.forms[near.saturating_sub(40)..near].iter().any(inside) {
            continue;
        }
        let own = || core_of(&chars[range.clone()]);
        let listed = source.headings.iter().filter(|(offset, _)| (range.start..=range.end).contains(offset) && range.len() < 200);
        let listed = listed.map(|(_, title)| core_of(&title.chars().collect::<Vec<_>>())).find(|title| {
            let own = own();
            !own.is_empty()
                && (own == *title
                    || title.contains(&own)
                    || own.contains(title.as_str()) && !title.is_empty() && own.len() < title.len() * 2)
        });
        // A heading stands above something.
        let above = blocks[n + 1..].iter().any(|b| b.kind == Kind::Text);
        if !above || listed.is_none() && (blocks[n].kind == Kind::Verse || !names_a_part(&chars[range.clone()])) {
            continue;
        }
        blocks[n].kind = Kind::Heading;
        // Its name in the line below, when the contents know them as one.
        let next = blocks[n + 1..].iter_mut().find(|block| block.kind != Kind::Blank);
        if let (Some(title), Some(next)) =
            (listed, next.filter(|next| matches!(next.kind, Kind::Text | Kind::Verse) && next.chars.len() < 100))
            && title.strip_prefix(&own()).is_some_and(|rest| !rest.is_empty() && rest == core_of(&chars[next.chars.clone()]))
        {
            next.kind = Kind::Under;
        }
    }
}

/// Words as the statistics count them: runs without white space, a picture alone is none. For every character, how many
/// words begin before it; one entry more than characters.
pub fn words_before(chars: &[char]) -> Vec<u32> {
    let mut out = Vec::with_capacity(chars.len() + 1);
    let mut words = 0;
    let mut n = 0;
    out.push(0);
    while n < chars.len() {
        if chars[n].is_whitespace() {
            out.push(words);
            n += 1;
            continue;
        }
        let end = chars[n..].iter().position(|c| c.is_whitespace()).map_or(chars.len(), |i| n + i);
        if chars[n..end].iter().any(|c| *c != PICTURE) {
            words += 1;
        }
        out.extend(std::iter::repeat_n(words, end - n));
        n = end;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::samples::{self, rows};

    fn cut(title: &str, text: &str) -> (Vec<char>, Vec<Block>) {
        cut_with(title, text, Vec::new())
    }

    fn cut_with(title: &str, text: &str, forms: Vec<Form>) -> (Vec<char>, Vec<Block>) {
        let chars: Vec<char> = text.chars().collect();
        let pictures =
            chars.iter().enumerate().filter(|(_, c)| **c == PICTURE).map(|(offset, _)| Drawing { offset, ..Default::default() }).collect();
        let source = Source { title: title.into(), text: text.into(), typed: true, pictures, forms, ..Default::default() };
        let blocks = blocks(&source, &chars);
        let mut at = 0;
        for block in &blocks {
            assert!(block.chars.start == at || chars[at..block.chars.start].iter().all(|c| blank(*c)), "{block:?} does not begin at {at}");
            assert!(block.chars.end <= block.until);
            at = block.until;
        }
        assert_eq!(at, chars.len());
        (chars, blocks)
    }

    fn kinds(title: &str, text: &str) -> Vec<Kind> {
        cut(title, text).1.iter().map(|b| b.kind).collect()
    }

    #[test]
    fn blocks_cover_the_text_and_know_what_they_are() {
        let (text, titles) = (samples::text("reader.blocks"), rows::<String>("reader.blocks_title"));
        let expected = [
            Kind::Title,
            Kind::Title,
            Kind::Text,
            Kind::Break,
            Kind::Blank,
            Kind::Text,
            Kind::Picture(0),
            Kind::Verse,
            Kind::Verse,
            Kind::Verse,
            Kind::Heading,
            Kind::Text,
        ];
        assert_eq!(kinds(&titles[0], &text), expected);
        assert_eq!(kinds(&titles[1], &text)[..3], expected[..3]);
        // A picture between words cuts the paragraph; its text goes on after it.
        assert_eq!(kinds("", &samples::text("reader.around_picture")), [Kind::Text, Kind::Picture(0), Kind::Text]);
        assert_eq!(kinds("", "  \n \n"), [Kind::Blank]);
        assert!(kinds("", "").is_empty());
    }

    #[test]
    fn an_endless_paragraph_is_set_in_pieces() {
        // Without a line break, and without a space.
        let sentence = "The boat came in the evening, nobody waited for it. ";
        for text in [sentence.repeat(3000), "x".repeat(130_000)] {
            let (chars, blocks) = cut("", &text);
            assert!(
                blocks.len() > 3 && blocks.iter().all(|block| block.kind == Kind::Text && block.chars.len() <= PIECE * 3 / 2),
                "{}",
                blocks.len()
            );
            assert_eq!(blocks.iter().map(|block| block.until - block.chars.start).sum::<usize>(), chars.len());
            for two in blocks.windows(2).filter(|_| text.contains(' ')) {
                assert_eq!((chars[two[0].chars.end - 1], chars[two[1].chars.start]), ('.', 'T'));
            }
        }
        // A long one, as there are many, stays whole.
        assert_eq!(cut("", &sentence.repeat(900)).1.len(), 1);
    }

    #[test]
    fn what_the_file_says_of_its_lines_makes_the_blocks() {
        let text = "Signals\n\nThree of them.\n\nWord\nMeaning.\n\nTownYear\nsea1900\n\nOil.\n\nGlass, inside.\n\n2) Siren.\n\nif a { go; } end\n\nSo it is.";
        let form = |words: &str, form: Form| {
            let from = text.find(words).unwrap();
            Form { from, to: from + words.len(), ..form }
        };
        let (cell, code) = (|column| Form { column, ..Form::default() }, |indent| Form { code: true, indent, ..Form::default() });
        let item = |depth, sign: &str| Form { depth, sign: sign.into(), ..Form::default() };
        let forms = vec![
            form("Signals", Form { heading: 2, ..Form::default() }),
            form("Meaning.", item(1, "")),
            form("Town", cell(1)),
            form("Year", cell(2)),
            form("sea", cell(1)),
            form("1900", cell(2)),
            form("Oil.\n\nGlass, inside.", item(1, "1.")),
            form("Glass, inside.", item(2, "\u{2022}")),
            form("2) Siren.", item(1, "2.")),
            form("if a {", code(0)),
            form("go; }", code(4)),
        ];
        let (chars, blocks) = cut_with("", text, forms);
        let words = |block: &Block| chars[block.chars.clone()].iter().collect::<String>();
        let told: Vec<_> = blocks.iter().map(|block| (words(block), block.kind)).collect();
        let wanted = [
            ("Signals", Kind::Heading),
            ("Three of them.", Kind::Text),
            ("Word", Kind::Item { depth: 0, sign: None }),
            ("Meaning.", Kind::Item { depth: 1, sign: None }),
            ("TownYear", Kind::Table),
            ("sea1900", Kind::Table),
            ("Oil.", Kind::Item { depth: 1, sign: Some(6) }),
            ("Glass, inside.", Kind::Item { depth: 2, sign: Some(7) }),
            // It brings its number along.
            ("2) Siren.", Kind::Item { depth: 1, sign: None }),
            ("if a {", Kind::Code(9)),
            ("go; }", Kind::Code(10)),
            // Nothing in the file says that this belongs to the program.
            ("end", Kind::Text),
            ("So it is.", Kind::Text),
        ];
        assert_eq!(told, wanted.map(|(words, kind)| (words.to_owned(), kind)));
    }

    #[test]
    fn a_heading_may_have_its_name_in_the_line_below() {
        let [text, listed, plain] = &rows::<String>("reader.two_lines")[..] else { panic!("a text and two titles") };
        let chars: Vec<char> = text.chars().collect();
        let kinds = |title: &str| {
            let at = text
                .char_indices()
                .position(|(byte, _)| text[byte..].starts_with(&title[..title.find('.').unwrap_or(title.len())]))
                .unwrap();
            let source = Source { text: text.clone(), headings: vec![(at, title.to_owned())], ..Default::default() };
            blocks(&source, &chars).iter().map(|block| block.kind).collect::<Vec<_>>()
        };
        assert_eq!(kinds(listed), [Kind::Text, Kind::Heading, Kind::Under, Kind::Text]);
        assert_eq!(kinds(plain), [Kind::Text, Kind::Heading, Kind::Verse, Kind::Text]);
    }

    /// Prose in lines of so many letters, as it was typed for a screen: `indent` spaces before a paragraph, `empty` lines after it.
    fn typed(width: usize, indent: usize, empty: usize) -> (String, usize) {
        let prose: Vec<String> = samples::prose().into_iter().filter(|line| line.chars().count() > 90).take(8).map(str::to_owned).collect();
        let mut text = String::new();
        for paragraph in &prose {
            let mut line = " ".repeat(indent);
            for word in paragraph.split(' ') {
                if line.chars().count() + word.chars().count() >= width {
                    text += line.trim_end();
                    text += "\r\n";
                    line.clear();
                }
                line += word;
                line.push(' ');
            }
            text += line.trim_end();
            text += &"\r\n".repeat(1 + empty);
        }
        (text, prose.len())
    }

    #[test]
    fn lines_that_were_only_full_make_one_paragraph() {
        for (width, indent, empty) in [(72, 4, 0), (72, 0, 1), (60, 3, 1), (78, 5, 0)] {
            let (text, count) = typed(width, indent, empty);
            let (chars, blocks) = cut("", &text);
            let texts: Vec<_> = blocks.iter().filter(|block| block.kind == Kind::Text).collect();
            assert_eq!(texts.len(), count, "{width} {indent} {empty}: {:?}", blocks.iter().map(|b| b.kind).collect::<Vec<_>>());
            assert!(texts.iter().all(|block| chars[block.chars.clone()].contains(&'\n')));
        }
        // A line for every paragraph, and a poem of long lines: nothing is joined.
        let prose: Vec<&str> = samples::prose().into_iter().take(30).collect();
        let (chars, blocks) = cut("", &prose.join("\n"));
        assert!(blocks.iter().all(|block| !chars[block.chars.clone()].contains(&'\n')));
        let poem = vec![samples::text("reader.long_verse"); 20].join("\n");
        assert_eq!(cut("", &poem).1.len(), 20);
    }

    #[test]
    fn a_title_is_not_taken_from_the_story() {
        for (title, text, wanted) in rows::<(String, String, Vec<String>)>("reader.titles") {
            assert_eq!(kinds(&title, &text).iter().map(|kind| format!("{kind:?}")).collect::<Vec<_>>(), wanted, "{text}");
        }
    }

    #[test]
    fn a_line_that_says_the_title_again_stays_in_the_story() {
        let story = "There was a knock.\n\n- Who is there?\n\nNobody answered.";
        assert!(kinds("Who is there?", story).iter().all(|kind| *kind != Kind::Title));
        let long = format!("There was a knock.\n\nWho is there?\n\n{}", vec!["Nobody answered."; 20].join("\n\n"));
        assert!(kinds("Who is there?", &long).iter().all(|kind| *kind != Kind::Title));
        // A page of its own, with the author above it.
        let page = kinds("The last ferry", "Nina Lake\n\nThe last ferry\n\nA novel");
        assert_eq!(page.iter().filter(|kind| **kind == Kind::Title).count(), 1);
    }

    #[test]
    fn words_are_counted_like_the_core_counts_them() {
        for text in rows::<String>("reader.counted") {
            let chars: Vec<char> = text.chars().collect();
            let before = words_before(&chars);
            assert_eq!(before.len(), chars.len() + 1);
            assert_eq!(*before.last().unwrap() as usize, orbit_core::statistics::words(&text), "{text}");
        }
    }
}
