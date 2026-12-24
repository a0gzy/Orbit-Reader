//! Paragraphs that no story has: items of lists with their signs, rows of tables, lines of programs. Their words are those of the chapter, each
//! at its place in the text; what stands between them is made here from what the file says about them (`Source::forms`).
use super::*;
use crate::book::letters::NOTHING;

/// Says that a text goes to the left, and takes no room.
pub const TO_THE_LEFT: char = '\u{200f}';

/// In parts of the size of the letters: between two cells, how far a row goes in that has to go on in another line, between the sign of an item
/// and its words, how far a list goes in when paragraphs do not.
const GAP: f32 = 1.4;
const GOES_ON: f32 = 1.2;
const SIGN: f32 = 0.5;
const STEP: f32 = 1.4;
/// The letters of programs are broad.
const PROGRAM: f32 = 0.84;
/// So much of the page may be lost at the left.
const MOST: f32 = 0.45;

/// How the cells of a table stand.
#[derive(Clone, Debug, PartialEq)]
pub enum Columns {
    /// Under each other, each column at its place. Only the words of the last one may need several lines.
    Straight(Rc<[f32]>),
    /// There is no room for that: one behind the other, a thin line between them.
    Flowing,
}

/// The tables and lists of a chapter.
pub struct Tables {
    /// For every block that is a row its table.
    columns: Vec<Option<Columns>>,
    /// Where the words of an item begin, by its depth.
    lists: Vec<f32>,
}

impl Tables {
    pub fn iter(&self) -> std::slice::Iter<'_, Option<Columns>> {
        self.columns.iter()
    }

    fn left(&self, depth: u16) -> f32 {
        self.lists.get(usize::from(depth)).or(self.lists.last()).copied().unwrap_or(0.)
    }
}

/// Whether two neighbours stand apart by an empty line, or close together. `None` leaves it as between paragraphs.
pub fn apart(before: Option<Kind>, now: Kind) -> Option<bool> {
    match (before?, now) {
        (Kind::Item { .. }, Kind::Item { .. }) | (Kind::Table, Kind::Table) | (Kind::Code(_), Kind::Code(_)) => Some(false),
        (Kind::Table | Kind::Code(_), _) | (_, Kind::Table | Kind::Code(_)) => Some(true),
        _ => None,
    }
}

/// Pieces of a line of a program: whole when it has room, otherwise it may end behind every word. Its spaces belong to the words.
fn program_pieces(set: &[char], edges: &[f32], room: f32) -> Vec<Piece> {
    let piece = |from: usize, to: usize, after| Piece { from: from as u32, to: to as u32, left: edges[from], right: edges[to], after };
    if set.is_empty() || edges[set.len()] - edges[0] <= room {
        return if set.is_empty() { Vec::new() } else { vec![piece(0, set.len(), After::End)] };
    }
    let mut out = Vec::new();
    let mut from = 0;
    for n in 1..=set.len() {
        let ends = n == set.len() || matches!(set[n - 1], ' ' | ',' | ';' | '(') && set[n] != ' ';
        // A name longer than a line is cut anywhere.
        if n > from + 1 && edges[n] - edges[from] > room {
            out.push(piece(from, n - 1, After::Open { cost: 0. }));
            from = n - 1;
        }
        if ends && n > from {
            out.push(piece(from, n, if n == set.len() { After::End } else { After::Open { cost: 0. } }));
            from = n;
        }
    }
    out
}

impl Setter<'_> {
    /// The cells of a row: their characters in the chapter, and their columns from 0. The first one holds whatever stands before it.
    fn cells(&self, block: &Block) -> Vec<(Range<usize>, usize)> {
        let forms = &self.source.forms;
        let first = forms.partition_point(|form| form.from < block.chars.start);
        let own = forms[first..].iter().take_while(|form| form.from < block.chars.end).filter(|form| form.column > 0);
        let mut found: Vec<(Range<usize>, usize)> = Vec::new();
        for form in own {
            match found.last_mut() {
                Some((last, _)) if form.from <= last.start => continue,
                Some((last, _)) => last.end = form.from,
                None => {}
            }
            let from = if found.is_empty() { block.chars.start } else { form.from };
            found.push((from..block.chars.end, usize::from(form.column) - 1));
        }
        found
    }

    pub(super) fn tables(&self, blocks: &[Block], ready: &[Option<Ready>]) -> Tables {
        let mut columns = vec![None; blocks.len()];
        if self.source.forms.is_empty() {
            return Tables { columns, lists: Vec::new() };
        }
        let mut n = 0;
        while n < blocks.len() {
            let end = (n..blocks.len()).find(|&k| blocks[k].kind != Kind::Table).unwrap_or(blocks.len());
            if end > n {
                columns[n..end].fill(Some(self.columns(&blocks[n..end], &ready[n..end])));
            }
            n = end + 1;
        }
        Tables { columns, lists: self.lists() }
    }

    fn columns(&self, rows: &[Block], ready: &[Option<Ready>]) -> Columns {
        let (size, room) = (self.layout.size, self.layout.width);
        let more = self.empty(Kind::Table, 0).measure.ideal() - self.space;
        let mut wide: Vec<f32> = Vec::new();
        for (block, ready) in rows.iter().zip(ready).filter_map(|(block, ready)| Some((block, ready.as_ref()?))) {
            let cells = self.cells(block);
            for (n, (chars, column)) in cells.iter().enumerate() {
                // One that reaches over several columns says nothing about its own.
                if cells.get(n + 1).is_some_and(|next| next.1 > column + 1) {
                    continue;
                }
                let own = chars.start - block.chars.start..chars.end - block.chars.start;
                let words = own.start + ready.set[own.clone()].iter().rposition(|c| *c != ' ').map_or(0, |n| n + 1);
                let spaces = ready.set[own.start..words].iter().filter(|c| **c == ' ').count() as f32;
                let width = ready.shaped.edges[ready.base + words] - ready.shaped.edges[ready.base + own.start] + spaces * more;
                if wide.len() <= *column {
                    wide.resize(column + 1, 0.);
                }
                wide[*column] = wide[*column].max(width);
            }
        }
        let starts: Vec<f32> = wide.iter().scan(0., |x, width| Some(std::mem::replace(x, *x + width + GAP * size))).collect();
        let (last, end) = (starts.last().copied().unwrap_or(0.), wide.last().copied().unwrap_or(0.));
        // A last column with room for some words in a line can go on under itself.
        if last + end <= room || last <= room * 0.5 { Columns::Straight(starts.into()) } else { Columns::Flowing }
    }

    /// Where the words of lists begin: as far in as a paragraph, and further when their numbers need more room.
    fn lists(&self) -> Vec<f32> {
        let (size, forms) = (self.layout.size, self.source.forms.iter().filter(|form| form.depth > 0));
        let mut signs: Vec<&str> = Vec::new();
        for form in forms {
            let depth = usize::from(form.depth);
            if signs.len() <= depth {
                signs.resize(depth + 1, "");
            }
            if form.sign.chars().count() > signs[depth].chars().count() {
                signs[depth] = &form.sign;
            }
        }
        let mut x = 0.;
        let step = |(depth, sign): (usize, &&str)| {
            if depth > 0 {
                let own = if depth == 1 && self.layout.indent > 0. { self.layout.indent } else { size * STEP };
                x += own.max(self.sign_width(sign) + size * (SIGN + 0.1));
            }
            f32::min(x, self.layout.width * MOST)
        };
        signs.iter().enumerate().map(step).collect()
    }

    pub(super) fn divided(&self) -> Vec<(u32, char)> {
        let own = self.source.forms.iter().filter(|form| form.column > 1 || form.code);
        own.map(|form| (form.from as u32, if form.code { '\n' } else { '\t' })).collect()
    }

    fn sign_face(&self) -> Face {
        Face { lining: true, ..self.face.clone() }
    }

    fn sign_width(&self, sign: &str) -> f32 {
        let sign: Vec<char> = sign.chars().collect();
        if sign.is_empty() { 0. } else { self.shaper.shape(&sign, &self.sign_face(), self.layout.size, &[]).width() }
    }

    fn take(&self, kind: Kind, block: &Block, ready: Option<Ready>) -> Draft {
        let mut draft = self.empty(kind, block.chars.start);
        if let Some(ready) = ready {
            (draft.set, draft.accents, draft.shaped, draft.base) = (ready.set, ready.accents, ready.shaped, ready.base);
        }
        self.lift(&mut draft, &self.face);
        draft.levels = Levels::of(&draft.set);
        draft
    }

    /// A paragraph of a list: all its lines stand under each other, and the sign before the first one.
    pub(super) fn item(&self, block: &Block, depth: u16, sign: Option<usize>, ready: Option<Ready>, tables: &Tables) -> (Draft, Item) {
        let mut draft = self.take(block.kind, block, ready);
        (draft.left, draft.sign) = (tables.left(depth), sign);
        (draft.measure.indent, draft.measure.width) = (0., self.layout.width - draft.left);
        let item = self.broken(&mut draft, &self.chars[block.chars.clone()]);
        (draft, item)
    }

    /// Puts the sign of an item before its first line. The answer is its left and its right edge.
    pub(super) fn sign(&self, draft: &Draft, out: &mut Set) -> Option<(f32, f32)> {
        let sign: Vec<char> = self.source.forms.get(draft.sign?)?.sign.chars().collect();
        let shaped = self.shaper.shape(&sign, &self.sign_face(), draft.size, &[]);
        let (width, gap) = (shaped.width(), SIGN * draft.size);
        let turned = draft.levels.as_ref().is_some_and(Levels::is_turned);
        let x = if turned { self.layout.width - draft.left + gap } else { draft.left - gap - width };
        for glyph in &shaped.glyphs {
            push(out, &shaped, glyph, x + glyph.x, draft.from as u32 | HYPHEN, (draft.size, self.stands(draft), Tone::Quiet));
        }
        Some((x, x + width))
    }

    /// A row of a table. Where a line has to end, it ends behind a word or a cell.
    pub(super) fn row(&self, block: &Block, ready: Option<Ready>, columns: Option<&Columns>) -> (Draft, Item) {
        let (size, room) = (self.layout.size, self.layout.width);
        let mut draft = self.take(block.kind, block, ready);
        let cells = self.cells(block);
        let straight = |column: usize| match columns {
            Some(Columns::Straight(starts)) => starts.get(column).copied(),
            _ => None,
        };
        draft.parted = straight(0).is_none();
        draft.measure = Measure { indent: cells.first().and_then(|cell| straight(cell.1)).unwrap_or(0.), ragged: true, ..draft.measure };
        // Only the last cell goes on there, unless it is a narrow one.
        let last = cells.last().and_then(|cell| straight(cell.1)).filter(|x| *x <= room * 0.5);
        draft.measure.hang = last.unwrap_or(GOES_ON * size);
        let (source, narrowest) = (&self.chars[block.chars.clone()], room - draft.measure.hang.max(draft.measure.indent));
        let (set, ideal) = (draft.accents.masked(&draft.set).into_owned(), draft.measure.ideal());
        let mut pieces: Vec<Piece> = Vec::new();
        for (n, (chars, column)) in cells.iter().enumerate() {
            let own = chars.start - block.chars.start..chars.end - block.chars.start;
            let from = own.start as u32;
            let mut words = lines::pieces(&set[own.clone()], &source[own.clone()], &draft.edges()[own.start..=own.end], narrowest, false);
            let spaces = words.iter().filter(|piece| matches!(piece.after, After::Space { .. })).count() as f32;
            let width = words.iter().map(|piece| piece.right - piece.left).sum::<f32>() + spaces * ideal;
            if let (Some(last), Some(next)) = (words.last_mut(), cells.get(n + 1)) {
                let gap = straight(*column).zip(straight(next.1)).map_or(GAP * size, |(own, next)| next - own - width);
                last.after = After::Cell { gap: gap.max(GAP * size * 0.4) };
            }
            pieces.extend(words.into_iter().map(|piece| Piece { from: piece.from + from, to: piece.to + from, ..piece }));
        }
        draft.pieces = pieces;
        let lines = self.fill(&mut draft);
        (draft, Item { options: vec![Choice { rows: lines, ..Default::default() }], whole: lines <= 4, ..Default::default() })
    }

    /// Fills the lines one after the other. The answer is how many there are.
    fn fill(&self, draft: &mut Draft) -> u16 {
        draft.settings = vec![Paragraph::new(&draft.set, draft.edges(), &draft.pieces, draft.measure).plain()];
        // Nothing to be seen takes a line all the same: every block has its place on a page.
        draft.settings[0].lines.len().max(1) as u16
    }

    /// A line of a program: letters of one width, as they were typed.
    pub(super) fn program(&self, block: &Block, form: usize) -> (Draft, Item) {
        let layout = self.layout;
        let (indent, above) = self.source.forms.get(form).map_or((0, 0), |form| (form.indent, form.above));
        let mut draft = self.empty(block.kind, block.chars.start);
        draft.size = layout.size * PROGRAM;
        let plain = |c: &char| match c {
            '\u{ad}' | '\u{feff}' | '\u{2060}' => NOTHING,
            c if c.is_whitespace() => ' ',
            c => *c,
        };
        draft.set = self.chars[block.chars.clone()].iter().map(plain).collect();
        draft.accents.cuts = Accents::of(self.source, self.chars, draft.from, &draft.set).cuts;
        let face = Face { family: "Consolas".into(), weight: 400., bold: 700., lining: true };
        draft.shaped = Rc::new(self.shaper.shape(&draft.set, &face, draft.size, &draft.accents.cuts));
        let letter = *self.letter.get_or_init(|| self.shaper.shape(&['0'], &face, draft.size, &[]).width());
        draft.left = (letter * f32::from(indent)).min(layout.width * MOST);
        let width = layout.width - draft.left;
        draft.measure = Measure { width, size: draft.size, indent: 0., hang: letter * 2., ragged: true, hyphen: 0., ..draft.measure };
        draft.pieces = program_pieces(&draft.set, draft.edges(), width - draft.measure.hang);
        let rows = self.fill(&mut draft);
        (draft, Item { above: above.min(1), options: vec![Choice { rows, ..Default::default() }], ..Default::default() })
    }

    /// The thin line between two cells that stand one behind the other.
    pub(super) fn between(&self, draft: &Draft, x: f32, out: &mut Set) {
        if draft.parted {
            let (base, size) = (self.stands(draft), draft.size);
            let (y, thick) = (base - (self.metrics.cap + 0.12) * size, (self.metrics.cap + 0.3) * size);
            out.strokes.push(Stroke { row: out.rows.len() as u32, left: x - 0.5, right: x + 0.5, y, thick, between: true });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reader::set::tests::{check, layout};
    use crate::reader::shape::tests::Blocks;
    use orbit_core::books::Form;

    /// A chapter of these lines, an empty one between two paragraphs, `forms` found in it by their words: what, words, form.
    fn chapter(text: &str, forms: &[(&str, Form)]) -> Source {
        let mut from = 0;
        let form = |(words, form): &(&str, Form)| {
            // Forms are in the order of the text; one that lies in the last one begins at the same place or behind it.
            let at = text[from..].find(words).unwrap_or_else(|| panic!("{words}")) + from;
            from = at;
            let chars = |byte: usize| text[..byte].chars().count();
            Form { from: chars(at), to: chars(at + words.len()), ..form.clone() }
        };
        Source { text: text.into(), forms: forms.iter().map(form).collect(), ..Default::default() }
    }

    fn set(source: &Source, width: f32) -> Set {
        let layout = layout(width, 594., 1);
        let set = super::super::set(source, 0, &layout, 0., &Blocks, &|| true).unwrap();
        check(source, &set, &layout);
        assert_eq!(count(source, &layout, 0., &Blocks, &|| true), Some(set.sheets.len()));
        set
    }

    fn column(column: u16) -> Form {
        Form { column, ..Form::default() }
    }

    fn item(depth: u16, sign: &str) -> Form {
        Form { depth, sign: sign.into(), ..Form::default() }
    }

    /// Where the first letter of some words stands: its row, and its left edge.
    fn at(set: &Set, source: &Source, words: &str) -> (usize, f32) {
        let char = source.text[..source.text.find(words).unwrap()].chars().count() as u32;
        let row = set.rows.iter().position(|row| row.chars.contains(&char)).unwrap();
        let ink = set.inks.iter().find(|ink| ink.at == char).unwrap();
        (row, (ink.x * 10.).round() / 10.)
    }

    /// Letters of a row that are in no text: the signs of items.
    fn signs(set: &Set, row: usize) -> String {
        let runs = &set.runs[set.rows[row].runs.start as usize..set.rows[row].runs.end as usize];
        let inks = runs.iter().flat_map(|run| &set.inks[run.glyphs.start as usize..run.glyphs.end as usize]);
        inks.filter(|ink| ink.at & HYPHEN != 0).filter_map(|ink| char::from_u32(ink.id)).collect()
    }

    #[test]
    fn cells_stand_under_each_other() {
        let text = "Before it.\n\nTownYearWhat\nsea1900a boat\nmountain1901kite\n\nAfter it.";
        let cells = ["Town", "Year", "What", "sea", "1900", "a boat", "mountain", "1901", "kite"];
        let forms: Vec<_> = cells.iter().enumerate().map(|(n, words)| (*words, column(n as u16 % 3 + 1))).collect();
        let source = chapter(text, &forms);
        let set = set(&source, 500.);
        let place = |words: &str| at(&set, &source, words);
        for (head, below) in [("Town", ["sea", "mountain"]), ("Year", ["1900", "1901"]), ("What", ["a boat", "kite"])] {
            assert!(below.iter().all(|words| (place(words).1 - place(head).1).abs() < 0.2), "{head}");
        }
        assert!(place("Year").1 > place("mountain").1 + 80. && set.strokes.is_empty());
        // Rows are close, the table stands apart from the text.
        assert_eq!(set.rows.iter().map(|row| row.at).collect::<Vec<_>>(), [0., 2., 3., 4., 6.]);
    }

    #[test]
    fn a_long_last_cell_goes_on_under_itself_and_a_broad_table_flows() {
        let long = "many words about the weather and the sea ".repeat(4);
        let text = format!("sea1900{long}\nhill1901short");
        let source = chapter(
            &text,
            &[("sea", column(1)), ("1900", column(2)), ("many", column(3)), ("hill", column(1)), ("1901", column(2)), ("short", column(3))],
        );
        let found = set(&source, 500.);
        let (first, next) = (at(&found, &source, "many").1, &found.rows[1]);
        assert!(found.rows.len() > 3 && (next.left - first).abs() < 0.2 && found.strokes.is_empty(), "{first} {}", next.left);
        // Three long cells have no room beside each other.
        let words = "words of a long cell that goes on ";
        let text = format!("{0}one{0}two{0}", words.repeat(3).trim_end());
        let begin = text.find("one").unwrap();
        let source = chapter(
            &text,
            &[
                (&text[..begin], column(1)),
                (&text[begin..text.find("two").unwrap()], column(2)),
                (&text[text.find("two").unwrap()..], column(3)),
            ],
        );
        let found = set(&source, 400.);
        // One line ends where a cell does: nothing has to divide them there.
        assert!((1..3).contains(&found.strokes.len()) && found.strokes.iter().all(|stroke| stroke.between), "{:?}", found.strokes);
        // A table of many numbers without a space between them is not cut inside of one.
        let numbers: Vec<String> = (0..40).map(|n| format!("{}", 1000 + n)).collect();
        let forms: Vec<_> = numbers.iter().enumerate().map(|(n, words)| (words.as_str(), column(n as u16 + 1))).collect();
        let found = set(&chapter(&numbers.concat(), &forms), 300.);
        assert!(found.rows.len() > 4 && found.rows.iter().all(|row| row.chars.start % 4 == 0));
    }

    #[test]
    fn items_have_their_signs_and_stand_in() {
        let long = "words of an item that needs more than a line of this page to be told".repeat(2);
        let text = format!("one {long}\n\ninner\ntwo\n\n1) own");
        let whole = &text[..text.find("two").unwrap() - 1];
        let source = chapter(
            &text,
            &[(whole, item(1, "9.")), ("inner", item(2, "\u{2022}")), ("two", item(1, "10.")), ("1) own", item(1, "\u{2022}"))],
        );
        let set = set(&source, 300.);
        let row = |words: &str| at(&set, &source, words).0;
        assert_eq!(
            [signs(&set, 0), signs(&set, 1), signs(&set, row("inner")), signs(&set, row("two")), signs(&set, row("1)"))],
            ["9.", "", "\u{2022}", "10.", ""]
        );
        // All lines of an item begin at the same place, one inside of it further to the right.
        let (first, inner) = (at(&set, &source, "one").1, at(&set, &source, "inner").1);
        let ends = |row: usize| (set.rows[row].left - first).abs() < 5.;
        assert!((1..row("inner")).all(ends) && inner > first + 20. && (at(&set, &source, "two").1 - first).abs() < 0.2);
        assert!(set.rows[0].left < first - 10. && set.rows.iter().all(|row| row.right < 316.));
        // Without space between them.
        assert!(set.rows.windows(2).all(|two| two[1].at == two[0].at + 1.));
    }

    #[test]
    fn a_program_keeps_its_lines() {
        let code = |indent, above| Form { code: true, indent, above, ..Form::default() };
        let long = "call(a, b, c) ".repeat(9);
        let text = format!("Before.\n\nif (a < 1) {{ print(\"x\"...); {long}}}\n\nAfter.");
        let source = chapter(
            &text,
            &[("if (a < 1) {", code(0, 0)), ("print(\"x\"...);", code(4, 0)), (long.trim_end(), code(4, 1)), ("}", code(0, 0))],
        );
        let set = set(&source, 400.);
        let place = |words: &str| at(&set, &source, words);
        assert_eq!((place("if (a").1, place("}").1, place("print").0 - place("if (a").0), (0., 0., 1));
        assert!(place("print").1 > 30. && (place("print").1 - place("call").1).abs() < 0.2);
        // An empty line in the program, and the text apart from it.
        assert_eq!((set.rows[place("call").0].at - set.rows[place("print").0].at, set.rows[place("if (a").0].at), (2., 2.));
        let next = &set.rows[place("call").0 + 1];
        assert!(next.left > place("call").1 + 10. && next.look == Look::Text);
        // Signs stay as they were typed.
        assert!(set.inks.iter().any(|ink| ink.id == '"' as u32) && !set.inks.iter().any(|ink| ink.id == '\u{2026}' as u32));
    }
}
