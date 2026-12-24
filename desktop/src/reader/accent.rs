//! What stands out in a paragraph: words in italics or bold, figures above and below the line, signs of footnotes, words struck out. The core
//! says it of the characters of a chapter; here it becomes what the setter has to know about one paragraph.
use super::{lines::drawn, text::Source, words};
use crate::book::letters::NOTHING;
use orbit_core::books::{Run, Style};
use std::ops::Range;

/// The cut of some letters, beside the one that the page is set in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Accent {
    pub italic: bool,
    pub bold: bool,
}

/// Characters of a text and their cut. They follow each other; what stands between them is plain.
pub type Cuts = Vec<(Range<usize>, Accent)>;

/// Letters that are smaller than the others.
#[derive(Clone, Debug, PartialEq)]
pub struct Lift {
    /// Characters of the paragraph.
    pub chars: Range<usize>,
    /// How large they are and how far above the line, in parts of the size around them.
    pub scale: f32,
    pub up: f32,
    /// The sign of a footnote is paler than the text.
    pub quiet: bool,
}

/// Raised figures and lowered ones: the lines need not go apart for them. An asterisk is small and high already.
const RAISED: (f32, f32) = (0.66, 0.34);
const ASTERISK: (f32, f32) = (0.95, 0.);
const LOWERED: (f32, f32) = (0.66, -0.13);
/// Capitals between the height of small letters and that of their own.
const CAPITALS: (f32, f32) = (0.8, 0.);
/// More characters than this are no figure: somebody has raised a whole sentence.
const LONGEST: usize = 14;

/// Everything of that in one paragraph.
#[derive(Clone, Debug, Default)]
pub struct Accents {
    pub cuts: Cuts,
    pub lifts: Vec<Lift>,
    /// Signs of footnotes. Whether there is a note, somebody has to look for.
    pub signs: Vec<Range<usize>>,
    pub struck: Vec<Range<usize>>,
}

/// The runs that have a part in some characters of the chapter, counted from the first of them.
fn within(runs: &[Run], chars: Range<usize>) -> impl Iterator<Item = (Range<usize>, Style)> {
    let first = runs.partition_point(|run| run.to <= chars.start);
    let here = runs[first..].iter().take_while(move |run| run.from < chars.end);
    here.map(move |run| (run.from.max(chars.start) - chars.start..run.to.min(chars.end) - chars.start, run.style))
}

/// Changes the letters of a paragraph that are set as others: small letters that stand for capitals, signs that nobody shall see. `from` is
/// its first character in the chapter.
pub fn change(source: &Source, from: usize, set: &mut [char]) {
    for (range, style) in within(&source.runs, from..from + set.len()) {
        if style.hidden {
            set[range].fill(NOTHING);
        } else if style.capitals {
            for c in &mut set[range] {
                let mut large = c.to_uppercase();
                if let (Some(one), None) = (large.next(), large.next()) {
                    *c = one;
                }
            }
        }
    }
}

impl Accents {
    /// Those of a paragraph that begins at the character `from` of its chapter, `text`: `set` are its letters as `change` has left them.
    pub fn of(source: &Source, text: &[char], from: usize, set: &[char]) -> Self {
        let mut out = Self::default();
        let chars = from..from + set.len();
        for (range, style) in within(&source.runs, chars.clone()) {
            let accent = Accent { italic: style.italic, bold: style.bold };
            if accent != Accent::default() {
                out.cuts.push((range.clone(), accent));
            }
            if style.struck {
                out.struck.push(range.clone());
            }
            let lift = |(scale, up): (f32, f32), chars: Range<usize>| Lift { chars, scale, up, quiet: false };
            if (style.raised || style.lowered) && range.len() <= LONGEST {
                out.lifts.push(lift(if style.raised { RAISED } else { LOWERED }, range));
            } else if style.capitals {
                // Those that were small before.
                let small = |n: usize| text[from + n] != set[n];
                let mut n = range.start;
                while n < range.end {
                    let end = (n..range.end).find(|&k| !small(k)).unwrap_or(range.end);
                    if end > n {
                        out.lifts.push(lift(CAPITALS, n..end));
                    }
                    n = end.max(n + 1);
                }
            }
        }
        out.find_signs(source, chars, set);
        out
    }

    fn find_signs(&mut self, source: &Source, chars: Range<usize>, set: &[char]) {
        let first = set.iter().position(|c| drawn(*c)).unwrap_or(set.len());
        // What begins a paragraph is the number of a note, not its sign. A sign stands close to its word, not in a bracket.
        let opens = |c: char| matches!(c, '(' | '[' | '{' | '\u{ab}' | '\u{201e}' | '\u{2014}' | '\u{2013}' | '-' | '/');
        let behind = |range: &Range<usize>| range.start > first && drawn(set[range.start - 1]) && !opens(set[range.start - 1]);
        let links = source.links.partition_point(|link| link.to <= chars.start);
        for link in source.links[links..].iter().take_while(|link| link.from < chars.end) {
            let range = link.from.max(chars.start) - chars.start..link.to.min(chars.end) - chars.start;
            let raised = self.lifts.iter().any(|lift| lift.up > 0. && lift.chars.start < range.end && lift.chars.end > range.start);
            if range.start <= first || !is_mark(&set[range.clone()], true) || !(raised || behind(&range)) {
                continue;
            }
            if !raised {
                self.lifts.push(Lift { chars: range.clone(), scale: RAISED.0, up: RAISED.1, quiet: true });
            }
            self.signs.push(range);
        }
        let free =
            |signs: &[Range<usize>], range: &Range<usize>| signs.iter().all(|sign| sign.end <= range.start || sign.start >= range.end);
        // Figures above the line that lead nowhere: a sign, unless they are a power.
        for lift in self.lifts.iter().filter(|lift| lift.up > 0.) {
            let range = &lift.chars;
            if range.start > first && is_mark(&set[range.clone()], false) && free(&self.signs, range) && !is_power(&set[..range.start]) {
                self.signs.push(range.clone());
            }
        }
        for sign in bracketed(set).into_iter().chain(small_figures(set)) {
            if free(&self.signs, &sign) {
                let small = matches!(set[sign.start], '[' | '{');
                if small && self.lifts.iter().all(|lift| lift.chars.end <= sign.start || lift.chars.start >= sign.end) {
                    self.lifts.push(Lift { chars: sign.clone(), scale: RAISED.0, up: RAISED.1, quiet: true });
                }
                self.signs.push(sign);
            }
        }
        for lift in self.lifts.iter_mut().filter(|lift| lift.up > 0. && set[lift.chars.clone()].iter().all(|c| *c == '*')) {
            (lift.scale, lift.up) = ASTERISK;
        }
        self.signs.sort_by_key(|sign| sign.start);
        self.lifts.sort_by_key(|lift| lift.chars.start);
        // Two that overlap would take the room of a letter twice.
        let mut end = 0;
        self.lifts.retain(|lift| {
            let good = lift.chars.start >= end;
            end = end.max(lift.chars.end);
            good
        });
        for lift in &mut self.lifts {
            lift.quiet = self.signs.iter().any(|sign| sign.start < lift.chars.end && sign.end > lift.chars.start);
        }
    }

    /// The cut of the letter at a character.
    pub fn at(&self, n: usize) -> Accent {
        cut_at(&self.cuts, n)
    }

    /// The letters as those see them who look for the end of a line: a sign behind a word closes it, as a bracket does. It is neither a part of
    /// an address ("sea.12") nor of the word.
    pub fn masked<'a>(&self, set: &'a [char]) -> std::borrow::Cow<'a, [char]> {
        let mut out = std::borrow::Cow::Borrowed(set);
        for sign in &self.signs {
            out.to_mut()[sign.clone()].fill(')');
        }
        out
    }
}

/// The cut of a letter.
pub fn cut_at(cuts: &[(Range<usize>, Accent)], n: usize) -> Accent {
    let next = cuts.partition_point(|(range, _)| range.end <= n);
    cuts.get(next).filter(|(range, _)| range.contains(&n)).map(|(_, accent)| *accent).unwrap_or_default()
}

/// Whether some letters can be the sign of a footnote: "12", "*", "[3]". What leads to another place may also be a letter or two.
fn is_mark(set: &[char], leads: bool) -> bool {
    let bare: Vec<char> = set.iter().copied().filter(|c| drawn(*c) && !matches!(c, '[' | ']' | '{' | '}' | '(' | ')')).collect();
    let all = |test: fn(&char) -> bool| bare.iter().all(test);
    let letters = leads && bare.len() <= 3 && all(|c| c.is_alphabetic());
    (1..=4).contains(&bare.len())
        && (all(char::is_ascii_digit) || all(|c| matches!(c, '*' | '\u{2020}' | '\u{2021}' | '\u{a7}')) || letters)
}

/// Whether figures above the line behind this text say how often something is taken: "10", "m", "km".
fn is_power(before: &[char]) -> bool {
    let word = before.iter().rev().take_while(|c| c.is_alphanumeric()).count();
    let word = &before[before.len() - word..];
    word.last().is_some_and(char::is_ascii_digit) || word.len() == 1 || words::lists().units.has(word)
}

/// Signs of footnotes after a word that are typed in brackets: "[12]", "{3}".
fn bracketed(set: &[char]) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    let mut n = 1;
    while n + 2 < set.len() + 1 && n < set.len() {
        let close = match set[n] {
            '[' => ']',
            '{' => '}',
            _ => {
                n += 1;
                continue;
            }
        };
        let end = set[n + 1..].iter().take(5).position(|c| *c == close).map(|i| n + 1 + i);
        let before = set[n - 1];
        match end {
            Some(end)
                if end > n + 1
                    && set[n + 1..end].iter().all(|c| c.is_ascii_digit() || *c == '*')
                    && !before.is_whitespace()
                    && before != NOTHING =>
            {
                out.push(n..end + 1);
                n = end + 1;
            }
            _ => n += 1,
        }
    }
    out
}

/// A figure that is small and high already, as a number.
pub fn figure(c: char) -> Option<char> {
    let value = match c {
        '\u{b9}' => 1,
        '\u{b2}' => 2,
        '\u{b3}' => 3,
        '\u{2070}' => 0,
        '\u{2074}'..='\u{2079}' => c as u32 - 0x2070,
        _ => return None,
    };
    char::from_digit(value, 10)
}

/// Signs typed with such figures.
fn small_figures(set: &[char]) -> Vec<Range<usize>> {
    let mut out: Vec<Range<usize>> = Vec::new();
    for n in (1..set.len()).filter(|&n| figure(set[n]).is_some()) {
        match out.last_mut() {
            Some(last) if last.end == n => last.end += 1,
            _ => out.push(n..n + 1),
        }
    }
    out.retain(|sign| drawn(set[sign.start - 1]) && !is_power(&set[..sign.start]));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::samples::rows;
    use orbit_core::books::Link;

    /// A paragraph written with marks around what stands out: _italic_, #raised#, ~lowered~, <a link>.
    fn marked(text: &str) -> (Source, Vec<char>) {
        let (mut source, mut open) = (Source::default(), std::collections::HashMap::new());
        let mut at = 0;
        for c in text.chars() {
            let style = |c: char| Style { italic: c == '_', raised: c == '#', lowered: c == '~', ..Style::default() };
            match c {
                '_' | '#' | '~' => match open.remove(&c) {
                    Some(from) => source.runs.push(Run { from, to: at, style: style(c) }),
                    None => drop(open.insert(c, at)),
                },
                '<' => drop(open.insert(c, at)),
                '>' => source.links.push(Link { from: open.remove(&'<').unwrap(), to: at, chapter: 1, offset: 0 }),
                c => {
                    source.text.push(c);
                    at += 1;
                }
            }
        }
        source.runs.sort_by_key(|run| run.from);
        let chars = source.text.chars().collect();
        (source, chars)
    }

    #[test]
    fn signs_of_footnotes_are_told_from_powers_and_numbers() {
        for (text, signs, lifted) in rows::<(String, Vec<String>, usize)>("reader.signs") {
            let (source, set) = marked(&text);
            let found = Accents::of(&source, &set, 0, &set);
            let words: Vec<String> = found.signs.iter().map(|sign| set[sign.clone()].iter().collect()).collect();
            assert_eq!((words, found.lifts.len()), (signs, lifted), "{text}: {found:?}");
        }
    }

    #[test]
    fn a_paragraph_knows_only_its_own_words() {
        let (source, set) = marked("One _two three_ four_ five_");
        let of = |from: usize, to: usize| {
            let cuts = Accents::of(&source, &set, from, &set[from..to]).cuts.into_iter();
            cuts.map(|(range, _)| (range.start, range.end)).collect::<Vec<_>>()
        };
        assert_eq!((of(0, 3), of(0, 6), of(6, 14), of(13, 23)), (vec![], vec![(4, 6)], vec![(0, 7)], vec![(5, 10)]));
        let found = Accents::of(&source, &set, 0, &set);
        assert_eq!((found.at(3).italic, found.at(4).italic, found.at(12).italic, found.at(13).italic), (false, true, true, false));
    }

    #[test]
    fn letters_change_one_for_one() {
        let run = |from, to, style| Run { from, to, style };
        let source = Source {
            text: "# Stra\u{df}e IV".into(),
            runs: vec![run(0, 2, Style { hidden: true, ..Style::default() }), run(2, 11, Style { capitals: true, ..Style::default() })],
            ..Source::default()
        };
        let text: Vec<char> = source.text.chars().collect();
        let mut set = text.clone();
        change(&source, 0, &mut set);
        assert_eq!(set.iter().collect::<String>(), "\u{200b}\u{200b}STRA\u{df}E IV");
        let lifts: Vec<_> = Accents::of(&source, &text, 0, &set).lifts.into_iter().map(|lift| lift.chars).collect();
        assert_eq!(lifts, [3..6, 7..8]);
    }
}
