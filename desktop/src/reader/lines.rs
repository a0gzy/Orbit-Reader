//! A paragraph into lines. All of them are chosen together, after Knuth and Plass ("Breaking Paragraphs into Lines",
//! 1981): the spaces of a whole paragraph become as even as they can be, instead of the first line taking what it likes
//! and the next one paying for it. On top of that come the habits of a Russian compositor: no word of one letter at the end of a
//! line, a dash never at the start of one, no hyphen under a hyphen, gaps that do not run through the lines like a river.
use super::words;
use crate::book::letters::{NOTHING, PICTURE, may_part};
use hypher::Lang;

/// Everything in design units.
#[derive(Clone, Copy, Debug)]
pub struct Measure {
    pub width: f32,
    /// Size of the letters.
    pub size: f32,
    /// First line of a paragraph.
    pub indent: f32,
    /// The lines after it, for a row of a table or a line of a program that goes on.
    pub hang: f32,
    /// Lines beside a drop cap and the room it takes from them.
    pub beside: (usize, f32),
    /// Space of the face, as wide as its designer made it.
    pub space: f32,
    pub hyphen: f32,
    /// Lines end where their words end, not all at the same place.
    pub ragged: bool,
}

impl Measure {
    /// Where a line begins.
    pub fn start(&self, line: usize) -> f32 {
        if line < self.beside.0 {
            self.beside.1
        } else if line == 0 && self.beside.0 == 0 {
            self.indent
        } else {
            self.hang
        }
    }

    /// The space between two words in a line that is not stretched.
    pub fn ideal(&self) -> f32 {
        self.spaces().0
    }

    /// The space of justified text: ideal, and what it may give up and take at a ratio of one.
    fn spaces(&self) -> (f32, f32, f32) {
        let ideal = self.space.clamp(0.225 * self.size, 0.262 * self.size);
        (ideal, ideal - PRICES.least_space * self.size, PRICES.stretch * self.size)
    }
}

/// What a line is worth. Prices are compared with a line whose spaces are stretched by `r`: that costs (4 + 100 r³)², so
/// 55 squared is as bad as r = 0.8, 100 squared as r = 1.
#[derive(Clone, Copy, Debug)]
pub struct Prices {
    /// A hyphen; more for two letters before it, for a name, for a short word.
    pub hyphen: f32,
    pub after_two: f32,
    pub name: f32,
    /// A word of one, two, three letters that leans on the next one and ends a line.
    pub one_letter: f32,
    pub two_letters: f32,
    /// Hyphens in the second and in the third line one after the other, not squared.
    pub ladder: f32,
    pub tall_ladder: f32,
    /// Lines of different colour one under the other.
    pub change: f32,
    pub river: f32,
    /// Added after every letter at r = 1 and above, taken away at r = -1, in parts of the size.
    pub letter: f32,
    pub letter_less: f32,
    /// Letters wider at r = 1 and above, narrower at r = -1: two hundredths are not seen, but they are half a letter in a
    /// line, and the spaces of the page become much more even.
    pub wider: f32,
    pub narrower: f32,
    /// Two letters after a hyphen.
    pub two_after: f32,
    /// Space between words at r = 1 more than the ideal one.
    pub stretch: f32,
    pub least_space: f32,
    /// The loosest line of the first attempt.
    pub loosest: f32,
    /// So much room, in parts of the size, may stay free behind a line of ragged text at a ratio of one.
    pub rag: f32,
}

const PRICES: Prices = Prices {
    hyphen: 75.,
    after_two: 50.,
    name: 40.,
    one_letter: 230.,
    two_letters: 65.,
    ladder: 14_000.,
    tall_ladder: 90_000.,
    change: 1_800.,
    river: 260.,
    letter: 0.008,
    letter_less: 0.004,
    wider: 0.02,
    narrower: 0.02,
    two_after: 60.,
    stretch: 0.14,
    least_space: 0.19,
    loosest: 3.2,
    rag: 3.2,
};

/// What stands after a piece of text that is never cut.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum After {
    /// A space between words; `cost` of ending the line there, `None` where a line must not end.
    Space {
        stretch: f32,
        cost: Option<f32>,
    },
    /// Inside a word: a hyphen appears if the line ends there.
    Hyphen {
        cost: f32,
    },
    /// Inside a word after a hyphen, a dash or a slash of its own.
    Open {
        cost: f32,
    },
    /// Between two cells of a table: so far to the next one.
    Cell {
        gap: f32,
    },
    End,
}

#[derive(Clone, Copy, Debug)]
pub struct Piece {
    /// Characters of the paragraph.
    pub from: u32,
    pub to: u32,
    /// Edges in the paragraph shaped as one line.
    pub left: f32,
    pub right: f32,
    pub after: After,
}

/// One line of the result: pieces from `from` to `to`, and how far their spaces are stretched (above 0) or squeezed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cut {
    pub from: u32,
    pub to: u32,
    pub ratio: f32,
    pub hyphen: bool,
}

/// How a line fills its width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fit {
    /// Size of the letters against the usual one, in steps, so that there are not too many different letters.
    pub scale: f32,
    /// Added after every letter.
    pub letter: f32,
    /// Added to a space between words.
    pub space: f32,
}

/// Lines looser than this are not stretched any more: better an uneven edge than holes.
const RAGGED: f32 = 4.;

/// A paragraph set in one of several numbers of lines.
#[derive(Clone, Debug)]
pub struct Setting {
    pub lines: Vec<Cut>,
    pub cost: f32,
}

// ---- Where a line may end -------------------------------------------------------------------------------------------

/// Small words that belong to the next one: a line should not end with them.
fn leans_right(word: &[char], starts_sentence: bool) -> f32 {
    let letters = word.iter().filter(|c| c.is_alphabetic()).count();
    if letters != word.iter().filter(|c| !matches!(c, '\u{ab}' | '(' | '\u{201e}' | '\u{201c}' | '\u{2018}')).count() || letters == 0 {
        return 0.;
    }
    let cost = match letters {
        1 => PRICES.one_letter,
        2 => PRICES.two_letters,
        3 => {
            let word: Vec<char> = word.iter().filter(|c| c.is_alphabetic()).flat_map(|c| c.to_lowercase()).collect();
            if words::lists().lean.has(&word) { 18. } else { 0. }
        }
        _ => 0.,
    };
    if starts_sentence && cost > 0. { cost + 40. } else { cost }
}

/// The cost of ending a line between two words, `None` where it must not end.
fn between(before: &[char], after: &[char], starts_sentence: bool) -> Option<f32> {
    let digits = |w: &[char]| {
        w.iter().any(|c| c.is_ascii_digit())
            && w.iter().all(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '-' | '\u{2013}' | '(' | '\u{ab}'))
    };
    if after.first() == Some(&'\u{2014}') && after.len() < 3 || matches!(before, ['\u{2116}' | '\u{a7}' | '$']) {
        return None;
    }
    let words = words::lists();
    // Initials before a name, and both halves of "i. e.".
    let short = before.last() == Some(&'.') && before.len() == 2 && before[0].is_alphabetic();
    let name = after.first().is_some_and(|c| c.is_uppercase()) && !words.end_a_sentence.has(before);
    if short && (before[0].is_uppercase() || words.second_abbreviations.has(after) || name) {
        return Some(400.);
    }
    if words.abbreviations.has(before) {
        return Some(200.);
    }
    let mut cost = leans_right(before, starts_sentence);
    if digits(before) && after.first().is_some_and(|c| c.is_alphabetic()) {
        cost = 110.;
    }
    // A particle, also with a comma behind it.
    if words.follow.has(after) || after.len() == 3 && !after[2].is_alphabetic() && words.follow.has(&after[..2]) {
        cost += 45.;
    }
    Some(cost)
}

/// Places inside a word where a line may end, as characters of the word, with what stands there.
fn inside(word: &[char], source: &[char], hyphens: bool, text: &mut String, out: &mut Vec<(usize, After)>) {
    out.clear();
    // Addresses are not hyphenated, only cut at their own signs.
    let address = word.iter().any(|c| matches!(c, '@' | '/' | '\\' | '_'))
        || word.windows(3).any(|w| w[1] == '.' && w[0].is_alphanumeric() && w[2].is_alphanumeric());
    let own_hyphen = word.iter().skip(1).any(|c| matches!(c, '-' | '\u{2010}'));
    let mut n = 0;
    while n < word.len() {
        let c = word[n];
        let (left, right) = (n + 1, word.len() - n - 1);
        if c.is_alphabetic() && !address {
            let end =
                word[n..].iter().position(|c| !c.is_alphabetic() && !matches!(c, '\u{301}' | '\u{300}')).map_or(word.len(), |i| n + i);
            if hyphens {
                hyphenate(word, n..end, own_hyphen, text, out);
            }
            n = end;
            continue;
        }
        match c {
            '-' | '\u{2010}' if left > 2 && right >= 2 && word[n + 1].is_alphanumeric() => {
                out.push((n + 1, After::Open { cost: if right < 4 { 130. } else { 40. } }))
            }
            '\u{2014}' | '\u{2013}' if left > 1 && right > 0 => out.push((n + 1, After::Open { cost: 15. })),
            '\u{2026}' if left > 1 && right > 1 && word[n + 1].is_alphabetic() => out.push((n + 1, After::Open { cost: 40. })),
            '/' | '\\' | '@' | '_' | '.' | '=' | '&' | '?' if address && left > 2 && right > 2 => {
                out.push((n + 1, After::Open { cost: 120. }))
            }
            NOTHING if left > 2 && right > 1 => match source[n] {
                '\u{ad}' if hyphens => out.push((n + 1, After::Hyphen { cost: 40. })),
                '\u{200b}' => out.push((n + 1, After::Open { cost: 0. })),
                _ => {}
            },
            _ => {}
        }
        n += 1;
    }
}

/// Syllables of a run of letters inside a word.
fn hyphenate(word: &[char], run: std::ops::Range<usize>, own_hyphen: bool, text: &mut String, out: &mut Vec<(usize, After)>) {
    if run.len() < 5 {
        return;
    }
    let lang = match word[run.start] {
        '\u{400}'..='\u{4ff}' => Lang::Russian,
        'a'..='z' | 'A'..='Z' => Lang::English,
        _ => return,
    };
    text.clear();
    text.extend(&word[run.clone()]);
    let capitals = word[run.clone()].iter().filter(|c| c.is_uppercase()).count();
    let base = match capitals {
        0 => PRICES.hyphen,
        // A name is better left whole.
        1 => PRICES.hyphen + PRICES.name,
        _ => PRICES.hyphen + PRICES.name * 2.,
    } + if own_hyphen { 60. } else { 0. };
    let (mut at, count) = (0, run.len());
    for syllable in hypher::hyphenate_bounded(text, lang, 2, if lang == Lang::Russian { 2 } else { 3 }) {
        at += syllable.chars().count();
        if at >= count {
            break;
        }
        // Two letters alone are a poor beginning, and a short word gains little.
        let cost = base
            + if at == 2 { PRICES.after_two } else { 0. }
            + match count - at {
                2 => PRICES.two_after,
                3 => 15.,
                _ => 0.,
            }
            + if count < 7 { 20. } else { 0. };
        out.push((run.start + at, After::Hyphen { cost }));
    }
}

/// Cuts a paragraph into pieces. `set` is the dressed text, `source` the characters of the book, `edges` their places in one
/// endless line. A piece wider than `narrowest` is cut wherever it takes. Without `hyphens` words stay whole.
pub fn pieces(set: &[char], source: &[char], edges: &[f32], narrowest: f32, hyphens: bool) -> Vec<Piece> {
    let mut out: Vec<Piece> = Vec::with_capacity(set.len() / 3 + 2);
    let (mut text, mut cuts) = (String::new(), Vec::new());
    let mut from = set.iter().position(|c| *c != ' ').unwrap_or(set.len());
    let mut starts_sentence = true;
    while from < set.len() {
        let to = set[from..].iter().position(|c| c.is_whitespace()).map_or(set.len(), |i| from + i);
        let next = set[to..].iter().position(|c| !c.is_whitespace()).map_or(set.len(), |i| to + i);
        let word = &set[from..to];
        let mut push = |from: usize, to: usize, after: After| {
            let (mut from, mut left) = (from, edges[from]);
            // Longer than a line: it is cut anywhere, better that than letters outside of the page.
            while edges[to] - left > narrowest && to - from > 1 {
                let mut fits = (from + 1..to).rev().find(|&i| edges[i] - left <= narrowest).unwrap_or(from + 1);
                while fits > from + 1 && !may_part(set[fits - 1], set[fits]) {
                    fits -= 1;
                }
                out.push(Piece { from: from as u32, to: fits as u32, left, right: edges[fits], after: After::Open { cost: 500. } });
                (from, left) = (fits, edges[fits]);
            }
            out.push(Piece { from: from as u32, to: to as u32, left, right: edges[to], after });
        };
        inside(word, &source[from..to], hyphens, &mut text, &mut cuts);
        let mut at = from;
        for &(cut, after) in &cuts {
            push(at, from + cut, after);
            at = from + cut;
        }
        let after = if next == set.len() {
            After::End
        } else {
            let end = set[next..].iter().position(|c| c.is_whitespace()).map_or(set.len(), |i| next + i);
            if from == 0 && word == ['\u{2014}'] {
                // The dash of direct speech keeps its distance in every line.
                After::Space { stretch: 0., cost: None }
            } else {
                let dash = word == ['\u{2014}'] || set[next..end] == ['\u{2014}'];
                After::Space { stretch: if dash { 0.75 } else { 1. }, cost: between(word, &set[next..end], starts_sentence) }
            }
        };
        push(at, to, after);
        starts_sentence = word
            .iter()
            .rev()
            .find(|c| !matches!(c, '\u{bb}' | ')' | '\u{201d}' | '\u{201c}' | '\u{2019}'))
            .is_some_and(|c| matches!(c, '.' | '!' | '?' | '\u{2026}'));
        from = next;
    }
    if let Some(last) = out.last_mut() {
        last.after = After::End;
    }
    out
}

// ---- Edges that look straight ---------------------------------------------------------------------------------------

/// Small signs step out of the column a little: the eye sees a straight edge where a ruler does not.
fn hangs_left(c: char) -> f32 {
    match c {
        '\u{ab}' | '\u{2018}' | '\u{201c}' => 0.35,
        '\u{201e}' => 0.3,
        '(' | '[' => 0.12,
        '\u{422}' | '\u{423}' | '\u{427}' | 'T' | 'V' | 'W' | 'Y' => 0.05,
        _ => 0.,
    }
}

fn hangs_right(c: char) -> f32 {
    match c {
        '-' | '\u{2010}' => 0.55,
        '.' | ',' => 0.6,
        ':' | ';' => 0.4,
        '\u{2019}' | '\u{201d}' | '\u{201c}' => 0.4,
        '\u{bb}' => 0.28,
        '\u{2014}' => 0.18,
        '\u{2026}' => 0.18,
        '!' | '?' | ')' => 0.12,
        '\u{433}' | '\u{442}' | '\u{443}' | 'r' | 'y' => 0.05,
        _ => 0.,
    }
}

/// Paragraph with its running sums, ready to be cut.
pub struct Paragraph<'a> {
    pub set: &'a [char],
    pub edges: &'a [f32],
    pub pieces: &'a [Piece],
    pub measure: Measure,
    /// Before each piece: width of the pieces, ideal spaces, what they can take and give, letters.
    sums: Vec<[f32; 5]>,
}

/// A line before it is stretched.
struct Line {
    width: f32,
    /// Without the spaces.
    ink: f32,
    stretch: f32,
    shrink: f32,
    letters: f32,
}

#[derive(Clone, Copy)]
struct Node {
    /// First piece of the line that follows.
    piece: u32,
    line: u32,
    before: u32,
    cost: f32,
    ratio: f32,
    hyphens: u8,
    /// Gaps of the line that ends here, in `Search::gaps`.
    gaps: (u32, u32),
}

/// A gap between words: its edges, and through how many lines a gap already runs down to here.
#[derive(Clone, Copy)]
struct Gap(f32, f32, f32);

impl<'a> Paragraph<'a> {
    pub fn new(set: &'a [char], edges: &'a [f32], pieces: &'a [Piece], measure: Measure) -> Self {
        let (ideal, shrink, stretch) = measure.spaces();
        let mut sums = Vec::with_capacity(pieces.len() + 1);
        let mut sum = [0.; 5];
        for piece in pieces {
            sums.push(sum);
            let letters = (piece.to - piece.from) as f32;
            sum[0] += piece.right - piece.left;
            sum[4] += letters;
            match piece.after {
                After::Space { stretch: takes, .. } => {
                    sum[1] += ideal;
                    sum[2] += stretch * takes;
                    sum[3] += shrink * takes;
                }
                After::Cell { gap } => sum[1] += gap,
                _ => {}
            }
        }
        sums.push(sum);
        Self { set, edges, pieces, measure, sums }
    }

    fn width_of(&self, at: usize) -> f32 {
        self.edges[at + 1] - self.edges[at]
    }

    /// A line of the pieces `from..=to` with ideal spaces.
    fn line(&self, from: usize, to: usize) -> Line {
        let (a, b) = (&self.sums[from], &self.sums[to]);
        let (first, last) = (&self.pieces[from], &self.pieces[to]);
        let letters = b[4] - a[4] + (last.to - last.from) as f32;
        let ink = b[0] - a[0] + last.right - last.left;
        let mut width = ink + b[1] - a[1];
        width -= hangs_left(self.set[first.from as usize]) * self.width_of(first.from as usize) * if from == 0 { 0. } else { 1. };
        if matches!(last.after, After::Hyphen { .. }) {
            width += self.measure.hyphen * (1. - hangs_right('-'));
        } else {
            let end = last.to as usize - 1;
            width -= hangs_right(self.set[end]) * self.width_of(end);
        }
        Line { width, ink, stretch: b[2] - a[2], shrink: b[3] - a[3], letters }
    }

    /// How far spaces and letters must stretch for the line to fill its width. The letters stop at a ratio of one. In ragged text nothing
    /// stretches: the ratio is only a price then.
    fn ratio(&self, slack: f32, line: &Line) -> f32 {
        if self.measure.ragged {
            return if slack < 0. { f32::NEG_INFINITY } else { slack / (PRICES.rag * self.measure.size) };
        }
        let letters = line.letters * self.measure.size;
        if slack < 0. {
            return slack / (line.shrink + letters * PRICES.letter_less + line.ink * PRICES.narrower).max(1e-3);
        }
        let most = letters * PRICES.letter + line.ink * PRICES.wider;
        let ratio = slack / (line.stretch + most).max(1e-3);
        if ratio <= 1. { ratio } else { 1. + (slack - most - line.stretch) / line.stretch.max(1e-3) }
    }

    /// What a ratio means for the letters and the spaces.
    fn at(&self, ratio: f32) -> Fit {
        let (_, shrink, stretch) = self.measure.spaces();
        let size = self.measure.size;
        let own = ratio.clamp(-1., 1.);
        if ratio < 0. {
            Fit { scale: 1. + own * PRICES.narrower, letter: own * PRICES.letter_less * size, space: ratio * shrink }
        } else {
            Fit { scale: 1. + own * PRICES.wider, letter: own * PRICES.letter * size, space: ratio * stretch }
        }
    }

    /// Fills the width with a line exactly: letters in one of a few sizes, the spaces take what is left.
    pub fn fit(&self, cut: &Cut, number: usize) -> Fit {
        const NATURAL: Fit = Fit { scale: 1., letter: 0., space: 0. };
        if cut.ratio == 0. {
            return NATURAL;
        }
        let line = self.line(cut.from as usize, cut.to as usize);
        let (_, _, stretch) = self.measure.spaces();
        let weight = line.stretch / stretch;
        if weight < 0.5 || cut.ratio > RAGGED {
            return Fit { space: 0.4 * stretch, ..NATURAL };
        }
        let fit = self.at(cut.ratio);
        // Rounded so that a narrow line gets narrower letters rather than narrower spaces.
        let scale = if cut.ratio < 0. { (fit.scale * 100. + 0.2).floor() } else { (fit.scale * 100.).round() } / 100.;
        let slack = self.measure.width - self.measure.start(number) - line.width;
        let space = (slack - line.ink * (scale - 1.) - line.letters * fit.letter) / weight;
        Fit { scale, letter: fit.letter, space }
    }

    pub fn ideal_space(&self) -> f32 {
        self.measure.spaces().0
    }

    /// Where the first letter of a line stands: a little outside when it is a quotation mark.
    pub fn starts_at(&self, line: usize, from: usize) -> f32 {
        let first = self.pieces[from].from as usize;
        self.measure.start(line) - if from == 0 { 0. } else { hangs_left(self.set[first]) * self.width_of(first) }
    }

    /// The best settings in several numbers of lines: the best of all first, then those with one line less or more.
    pub fn settings(&self) -> Vec<Setting> {
        if self.pieces.is_empty() {
            return Vec::new();
        }
        let mut search = Search { paragraph: self, nodes: Vec::with_capacity(self.pieces.len()), gaps: Vec::new() };
        let mut ends = search.run(PRICES.loosest);
        if ends.is_empty() {
            // Nothing fits well: a narrow column or a very long word. Then any line is good enough.
            ends = search.run(f32::INFINITY);
        }
        let Some(best) = ends.iter().copied().min_by(|a, b| search.nodes[*a].cost.total_cmp(&search.nodes[*b].cost)) else {
            return vec![self.plain()];
        };
        let lines = search.nodes[best].line;
        let mut out = vec![search.setting(best)];
        out.extend(ends.into_iter().filter(|&n| n != best && search.nodes[n].line.abs_diff(lines) == 1).map(|n| search.setting(n)));
        out
    }

    /// Lines filled one after the other: for verses, and if all else fails. Never fails itself.
    pub fn plain(&self) -> Setting {
        let mut lines = Vec::new();
        let mut from = 0;
        while from < self.pieces.len() {
            let room = self.measure.width - self.measure.start(lines.len());
            let mut to = from;
            let mut last = from;
            loop {
                let width = self.line(from, last).width;
                if width > room && last > from {
                    break;
                }
                let may_end = match self.pieces[last].after {
                    After::Space { cost, .. } => cost.is_some(),
                    After::Hyphen { .. } => false,
                    _ => true,
                };
                if may_end || to == from {
                    to = last;
                }
                if last + 1 == self.pieces.len() {
                    break;
                }
                last += 1;
            }
            lines.push(Cut { from: from as u32, to: to as u32, ratio: 0., hyphen: false });
            from = to + 1;
        }
        Setting { lines, cost: 0. }
    }
}

struct Search<'a, 'b> {
    paragraph: &'a Paragraph<'b>,
    nodes: Vec<Node>,
    gaps: Vec<Gap>,
}

impl Search<'_, '_> {
    /// Finds the best way to every place where a line may end. Returns the ends of the paragraph, one for each number of lines.
    fn run(&mut self, loosest: f32) -> Vec<usize> {
        let p = self.paragraph;
        let measure = p.measure;
        self.nodes.clear();
        self.gaps.clear();
        self.nodes.push(Node { piece: 0, line: 0, before: u32::MAX, cost: 0., ratio: 0., hyphens: 0, gaps: (0, 0) });
        // Nodes whose line is still open, in the order of the text.
        let mut open: Vec<u32> = vec![0];
        let mut ends = Vec::new();
        let mut found: Vec<(Node, Option<(f32, f32)>)> = Vec::new();
        for to in 0..p.pieces.len() {
            let (cost, hyphen) = match p.pieces[to].after {
                After::Space { cost: None, .. } => continue,
                After::Space { cost: Some(cost), .. } => (cost, false),
                After::Hyphen { cost } => (cost, true),
                After::Open { cost } => (cost, false),
                After::End | After::Cell { .. } => (0., false),
            };
            let last = p.pieces[to].after == After::End;
            found.clear();
            let mut keep = 0;
            for n in 0..open.len() {
                let index = open[n];
                let node = self.nodes[index as usize];
                let room = measure.width - measure.start(node.line as usize);
                let line = p.line(node.piece as usize, to);
                let slack = room - line.width;
                let mut ratio = p.ratio(slack, &line);
                // Too full: also for everything that follows, unless only the hyphen is too much.
                if ratio < -1. {
                    let bare = if hyphen { measure.hyphen } else { 0. };
                    if p.ratio(slack + bare, &line) >= -1. {
                        open[keep] = index;
                        keep += 1;
                    }
                    continue;
                }
                open[keep] = index;
                keep += 1;
                if last {
                    ratio = ratio.min(0.);
                } else if ratio > loosest {
                    // The lines that begin later are looser still.
                    if loosest.is_finite() {
                        for m in n + 1..open.len() {
                            open[keep] = open[m];
                            keep += 1;
                        }
                        break;
                    }
                    ratio = ratio.min(40.);
                }
                let badness = if ratio < 0. { 120. } else { 100. } * ratio.abs().powi(3).min(200.);
                let mut total = (4. + badness).powi(2) + cost * cost;
                let hyphens = if hyphen { node.hyphens + 1 } else { 0 };
                total += match hyphens {
                    0 | 1 => 0.,
                    2 => PRICES.ladder,
                    _ => PRICES.tall_ladder,
                };
                // Neighbours of very different colour.
                if node.line > 0 && !last {
                    total += (ratio - node.ratio).powi(2).min(9.) * PRICES.change;
                }
                if last {
                    total += self.end_of_paragraph(node, line.width, room, to);
                }
                let number = node.line + 1;
                let x = p.starts_at(node.line as usize, node.piece as usize);
                if node.line > 0 && !last && !measure.ragged {
                    total += self.rivers(node, to, ratio, x);
                }
                let new = Node { piece: to as u32 + 1, line: number, before: index, cost: node.cost + total, ratio, hyphens, gaps: (0, 0) };
                match found.iter_mut().find(|f| f.0.line == number) {
                    Some(old) if old.0.cost <= new.cost => {}
                    Some(old) => *old = (new, Some((ratio, x))),
                    None => found.push((new, Some((ratio, x)))),
                }
            }
            open.truncate(keep);
            // A way that is far worse than another one to the same place never wins, whatever comes; and of a very long
            // paragraph not every number of lines is of interest.
            let (least, number) = found.iter().map(|f| (f.0.cost, f.0.line)).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap_or_default();
            for (mut node, drawn) in found.drain(..) {
                if node.line.abs_diff(number) > 1 || node.cost > least + 400_000. && loosest.is_finite() {
                    continue;
                }
                if let Some((ratio, x)) = drawn.filter(|_| !last && !measure.ragged) {
                    node.gaps = self.draw_gaps(node.before as usize, to, ratio, x);
                }
                let index = self.nodes.len() as u32;
                self.nodes.push(node);
                if last {
                    ends.push(index as usize);
                } else {
                    open.push(index);
                }
            }
            if open.is_empty() && !last {
                return Vec::new();
            }
        }
        ends
    }

    /// The last line: not so short that the indent of the next paragraph is wider, not a piece of a word, and not almost full.
    fn end_of_paragraph(&self, node: Node, width: f32, room: f32, to: usize) -> f32 {
        let p = self.paragraph;
        if node.line == 0 {
            return 0.;
        }
        let mut cost = 0.;
        let least = (p.measure.indent * 1.6).max(p.measure.size * 2.2);
        if width < least {
            cost += 14_000. + (least - width) / least * 20_000.;
        } else if width < least * 1.5 {
            cost += 2_500.;
        }
        if node.hyphens > 0 {
            cost += 6_000. + if node.piece as usize == to { 12_000. } else { 0. };
        }
        let free = room - width;
        if free > 0. && free < p.measure.size {
            cost += 900.;
        }
        cost
    }

    /// Calls `each` with the edges of every gap of a line.
    fn each_gap(&self, from: usize, to: usize, ratio: f32, x: f32, mut each: impl FnMut(f32, f32)) {
        let p = self.paragraph;
        let fit = p.at(ratio);
        let ideal = p.ideal_space();
        let mut x = x;
        for piece in &p.pieces[from..to] {
            x += (piece.right - piece.left) * fit.scale + fit.letter * (piece.to - piece.from) as f32;
            if let After::Space { stretch, .. } = piece.after {
                let gap = ideal + fit.space * stretch;
                each(x, x + gap);
                x += gap;
            }
        }
    }

    fn draw_gaps(&mut self, before: usize, to: usize, ratio: f32, x: f32) -> (u32, u32) {
        let node = self.nodes[before];
        let mut gaps = std::mem::take(&mut self.gaps);
        let start = gaps.len();
        self.each_gap(node.piece as usize, to, ratio, x, |left, right| gaps.push(Gap(left, right, 0.)));
        let (above, own) = gaps.split_at_mut(start);
        let above = &above[node.gaps.0 as usize..node.gaps.1 as usize];
        for gap in own {
            gap.2 = above.iter().filter(|a| meets(a, gap.0, gap.1)).map(|a| a.2 + 1.).fold(0., f32::max);
        }
        let end = gaps.len();
        self.gaps = gaps;
        (start as u32, end as u32)
    }

    /// Gaps that stand under gaps of the line above, the more the longer the row already is.
    fn rivers(&self, node: Node, to: usize, ratio: f32, x: f32) -> f32 {
        let above = &self.gaps[node.gaps.0 as usize..node.gaps.1 as usize];
        let ideal = self.paragraph.ideal_space();
        let price = PRICES.river;
        let mut cost = 0.;
        let mut n = 0;
        self.each_gap(node.piece as usize, to, ratio, x, |left, right| {
            while n < above.len() && above[n].1 < left - ideal {
                n += 1;
            }
            for a in above[n..].iter().take(2).filter(|a| meets(a, left, right)) {
                let wide = ((right - left) + (a.1 - a.0)) / (2. * ideal);
                cost += price * wide * wide * (1. + 2.5 * a.2 * a.2);
            }
        });
        cost
    }

    fn setting(&self, end: usize) -> Setting {
        let mut lines = Vec::new();
        let mut node = self.nodes[end];
        let cost = node.cost;
        while node.before != u32::MAX {
            let before = self.nodes[node.before as usize];
            let to = node.piece - 1;
            let hyphen = matches!(self.paragraph.pieces[to as usize].after, After::Hyphen { .. });
            let ratio = if self.paragraph.measure.ragged { 0. } else { node.ratio };
            lines.push(Cut { from: before.piece, to, ratio, hyphen });
            node = before;
        }
        lines.reverse();
        Setting { lines, cost }
    }
}

fn meets(above: &Gap, left: f32, right: f32) -> bool {
    let shared = above.1.min(right) - above.0.max(left);
    shared > 0.35 * (right - left).min(above.1 - above.0)
}

/// Lines of about the same width, for a heading in the middle of the column.
pub fn balanced(widths: &[f32], space: f32, room: f32) -> Vec<std::ops::Range<usize>> {
    let fill = |room: f32| {
        let mut lines: Vec<std::ops::Range<usize>> = Vec::new();
        let mut used = 0.;
        for (n, width) in widths.iter().enumerate() {
            match lines.last_mut() {
                Some(line) if used + space + width <= room => {
                    line.end = n + 1;
                    used += space + width;
                }
                _ => {
                    lines.push(n..n + 1);
                    used = *width;
                }
            }
        }
        lines
    };
    let count = fill(room).len();
    let (mut low, mut high) = (0., room);
    for _ in 0..12 {
        let middle = (low + high) / 2.;
        if fill(middle).len() <= count && widths.iter().all(|w| *w <= middle) { high = middle } else { low = middle }
    }
    fill(high)
}

/// Is this a character that is drawn at all?
pub fn drawn(c: char) -> bool {
    !(c.is_whitespace() || c == NOTHING || c == PICTURE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        book::letters::dress,
        reader::shape::{Face, Shaper, tests::Blocks},
        samples::{rows, text},
    };

    fn measure(width: f32) -> Measure {
        Measure { width, size: 20., indent: 28., hang: 0., beside: (0, 0.), space: 5., hyphen: 6.8, ragged: false }
    }

    fn with<T>(text: &str, width: f32, check: impl Fn(&Paragraph) -> T) -> T {
        with_words(text, measure(width), true, check)
    }

    fn with_words<T>(text: &str, measure: Measure, hyphens: bool, check: impl Fn(&Paragraph) -> T) -> T {
        let source: Vec<char> = text.chars().collect();
        let mut set = vec![];
        dress(&source, &mut set);
        let shaped = Blocks.shape(&set, &Face { family: "".into(), weight: 400., bold: 600., lining: false }, 20., &[]);
        let pieces = pieces(&set, &source, &shaped.edges, measure.width - 28., hyphens);
        check(&Paragraph::new(&set, &shaped.edges, &pieces, measure))
    }

    fn lines_of(p: &Paragraph, setting: &Setting) -> Vec<String> {
        setting
            .lines
            .iter()
            .map(|l| {
                let (a, b) = (p.pieces[l.from as usize].from as usize, p.pieces[l.to as usize].to as usize);
                p.set[a..b].iter().collect::<String>() + if l.hyphen { "-" } else { "" }
            })
            .collect()
    }

    #[test]
    fn lines_fill_the_column_and_hold_every_piece_once() {
        for width in [120., 200., 333., 447., 500., 900.] {
            with(&text("reader.paragraph"), width, |p| {
                let settings = p.settings();
                for setting in &settings {
                    let mut next = 0;
                    for (n, line) in setting.lines.iter().enumerate() {
                        assert_eq!(line.from, next);
                        assert!(line.to >= line.from);
                        next = line.to + 1;
                        let own = p.line(line.from as usize, line.to as usize);
                        let room = width - p.measure.start(n);
                        let fit = p.fit(line, n);
                        assert!((0.98..=1.02).contains(&fit.scale) && p.ideal_space() + fit.space > 2., "{width}: {fit:?}");
                        let set = own.width
                            + own.ink * (fit.scale - 1.)
                            + fit.space * own.stretch / p.measure.spaces().2
                            + fit.letter * own.letters;
                        if n + 1 < setting.lines.len() {
                            assert!(
                                (set - room).abs() < 0.1 || line.ratio >= RAGGED || own.stretch == 0.,
                                "{width}: line {n} is {set} of {room}"
                            );
                        } else {
                            assert!(set < room + 0.6);
                        }
                    }
                    assert_eq!(next as usize, p.pieces.len());
                }
            });
        }
    }

    #[test]
    fn the_whole_paragraph_is_better_than_line_after_line() {
        with(&text("reader.paragraph"), 500., |p| {
            let best = &p.settings()[0];
            let worst = best.lines[..best.lines.len() - 1].iter().map(|l| l.ratio.abs()).fold(0., f32::max);
            assert!(worst < 1.6, "a line is stretched by {worst}: {:#?}", lines_of(p, best));
            let doubled = best.lines.windows(2).filter(|w| w[0].hyphen && w[1].hyphen).count();
            assert_eq!(doubled, 0, "{:#?}", lines_of(p, best));
        });
    }

    #[test]
    fn a_ragged_edge_is_even_enough_and_keeps_its_spaces() {
        for (width, hyphens) in [(333., true), (447., true), (447., false), (500., true), (640., false)] {
            with_words(&text("reader.paragraph"), Measure { ragged: true, ..measure(width) }, hyphens, |p| {
                let best = &p.settings()[0];
                let free = |(n, line): (usize, &Cut)| width - p.measure.start(n) - p.line(line.from as usize, line.to as usize).width;
                let rest: Vec<f32> = best.lines[..best.lines.len() - 1].iter().enumerate().map(free).collect();
                assert!(rest.iter().all(|free| (0. ..110.).contains(free)), "{width}: {rest:?} {:#?}", lines_of(p, best));
                assert!(best.lines.iter().all(|line| line.ratio == 0. && (hyphens || !line.hyphen)));
                let cut = best.lines.iter().filter(|line| line.hyphen).count();
                assert!(cut * 4 <= best.lines.len(), "{width}: {:#?}", lines_of(p, best));
            });
        }
    }

    #[test]
    fn small_words_and_dashes_stay_where_they_belong() {
        let (speech, ends) = (text("reader.speech"), rows::<String>("reader.torn"));
        for width in (260..620).step_by(20) {
            with(&speech, width as f32, |p| {
                let lines = lines_of(p, &p.settings()[0]);
                for (n, line) in lines.iter().enumerate() {
                    assert!(n == 0 || !line.starts_with('\u{2014}'), "{width}: {lines:#?}");
                    let torn = ends.iter().any(|end| line.ends_with(end));
                    assert!(width < 420 || !torn, "{width}: {lines:#?}");
                }
            });
        }
    }

    #[test]
    fn a_very_long_word_never_leaves_the_page() {
        let words = rows::<String>("reader.long").into_iter().map(|part| part.repeat(300 / part.len()));
        for word in words.chain([format!("www.example.org/{}", "abc/".repeat(60))]) {
            with(&text("reader.around_long").replace("{}", &word), 300., |p| {
                for setting in p.settings() {
                    for (n, line) in setting.lines.iter().enumerate() {
                        let natural = p.line(line.from as usize, line.to as usize).width;
                        assert!(natural <= 300. - p.measure.start(n) + 40. * line.ratio.min(0.).abs() + 1.);
                    }
                }
            });
        }
    }

    #[test]
    fn japanese_needs_no_spaces_and_no_line_begins_with_a_full_stop() {
        // Sentences of three to nine letters, their stops at every place of a line, a word in brackets now and then.
        let sentence = |n: usize| {
            "\u{5317}".repeat(3 + n % 7) + if n.is_multiple_of(5) { "\u{300c}\u{706f}\u{53f0}\u{300d}" } else { "" } + "\u{3002}"
        };
        let text: String = (0..80).map(sentence).collect();
        with(&text, 500., |p| {
            let lines = lines_of(p, &p.settings()[0]);
            assert!(lines.len() > 5 && lines.concat() == text, "{lines:?}");
            for line in &lines {
                assert!(!line.starts_with(['\u{3002}', '\u{300d}']) && !line.ends_with('\u{300c}'), "{line}");
            }
        });
    }

    #[test]
    fn a_name_in_the_middle_is_balanced() {
        let lines = balanced(&[50., 60., 40., 30.], 5., 170.);
        assert_eq!(lines, [0..2, 2..4]);
        let one = |widths: &[f32]| balanced(widths, 5., 170.).into_iter().map(|line| (line.start, line.end)).collect::<Vec<_>>();
        assert_eq!((one(&[50., 60.]), one(&[250.])), (vec![(0, 2)], vec![(0, 1)]));
        assert!(balanced(&[], 5., 170.).is_empty());
    }
}
