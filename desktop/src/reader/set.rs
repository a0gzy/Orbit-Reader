//! A chapter set for one style: lines on pages, every letter in its place. Made off the main thread, painted from there.
use super::{
    accent::{self, Accent, Accents},
    bidi::Levels,
    lines::{self, After, Cut, Measure, Paragraph, Piece, Setting},
    pages::{self, Choice, Grid, Item},
    shape::{Face, Glyph, Metrics, Shaped, Shaper},
    text::{self, Block, Kind, Source},
};
use crate::book::letters::dress;
use gpui::{FontId, SharedString};
use std::{ops::Range, rc::Rc, sync::Arc};

mod forms;
mod turned;

/// Over and under a picture between lines of text, in lines, both together.
const AIR: f32 = 0.9;

/// What decides where the lines end. Everything in design units, so a window that only grows keeps its pages.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layout {
    pub family: SharedString,
    pub weight: f32,
    /// Of words that stand out.
    pub bold: f32,
    pub size: f32,
    /// Height of a row; all lines stand on rows, unless paragraphs stand apart by a part of one.
    pub line: f32,
    /// Of the first line of a paragraph, 0 for none.
    pub indent: f32,
    /// Between paragraphs, in rows.
    pub space: f32,
    /// Lines end at the same place on the right.
    pub justify: bool,
    /// Words may be cut at the end of a line.
    pub hyphens: bool,
    pub width: f32,
    pub height: f32,
    pub columns: usize,
    pub drop_cap: Option<DropCap>,
}

/// A large first letter beside the first lines of a chapter.
#[derive(Clone, Debug, PartialEq)]
pub struct DropCap {
    pub family: SharedString,
    pub weight: f32,
    /// Lines beside it, 2 or more.
    pub lines: usize,
    /// Room between the letter and the text.
    pub gap: f32,
}

impl Layout {
    pub fn rows(&self) -> usize {
        ((self.height + 0.5) / self.line).floor().max(3.) as usize
    }

    fn face(&self) -> Face {
        Face { family: self.family.clone(), weight: self.weight, bold: self.bold, lining: false }
    }

    /// One slider tick is a twentieth of a row. Keep the usual zero-gap grid simple.
    fn apart(&self) -> (u16, u16) {
        let ticks = (self.space.clamp(0., 3.) * 20.).round() as u16;
        if ticks == 0 { (0, 1) } else { (ticks, 20) }
    }

    /// A line of a verse stands further to the right than a paragraph, also where paragraphs have no indent.
    fn verse(&self) -> f32 {
        if self.indent > 0. { self.indent * 2. } else { self.size * 1.5 }
    }
}

/// How dark a letter is, of the ink that the screen gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Text,
    /// Signs between scenes, marks of footnotes.
    Quiet,
    DropCap,
}

/// Letters of one font and size.
#[derive(Clone, Debug)]
pub struct Run {
    pub font: FontId,
    pub size: f32,
    /// Baseline from the top of its row.
    pub base: f32,
    pub tone: Tone,
    pub emoji: bool,
    pub glyphs: Range<u32>,
}

/// A glyph in its place: `x` from the left edge of the column.
#[derive(Clone, Copy, Debug)]
pub struct Ink {
    pub id: u32,
    pub x: f32,
    /// Character of the chapter; `HYPHEN` is added to one that is not in the text.
    pub at: u32,
}

/// Marks a letter that is not in the text: the hyphen at the end of a line, a title. It belongs to the character after it.
pub const HYPHEN: u32 = 1 << 31;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    Text,
    Heading,
    Break,
    /// A thin line between scenes, typed as a row of dashes.
    Rule,
    /// Index into the pictures of the chapter.
    Picture(u16),
}

/// A line of text or a picture. The rows of a chapter hold all its characters: a row begins where the one before ends.
#[derive(Clone, Debug)]
pub struct Row {
    pub chars: Range<u32>,
    pub look: Look,
    /// Edges of what is drawn.
    pub left: f32,
    pub right: f32,
    /// Its place on the page in rows, and how many it takes.
    pub at: f32,
    pub tall: u16,
    pub runs: Range<u32>,
    /// Words of the chapter that begin before it.
    pub words: u32,
    /// How far its spaces are stretched, above 0, or squeezed; the last line of a paragraph has 0.
    pub ratio: f32,
}

/// A line through some words of a row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stroke {
    pub row: u32,
    pub left: f32,
    pub right: f32,
    /// From the top of the row.
    pub y: f32,
    pub thick: f32,
    /// It stands between two cells of a table and is no part of the words.
    pub between: bool,
}

#[derive(Clone, Debug)]
pub struct Sheet {
    pub rows: Range<u32>,
    pub chars: Range<u32>,
}

/// A picture on its page.
#[derive(Clone, Debug, PartialEq)]
pub struct Plate {
    pub file: String,
    pub offset: usize,
    pub width: f32,
    pub height: f32,
    /// The words that stand there when it cannot be shown.
    pub alt: String,
}

#[derive(Debug, Default)]
pub struct Set {
    pub chapter: usize,
    pub chars: Arc<[char]>,
    pub rows: Vec<Row>,
    pub runs: Vec<Run>,
    pub inks: Vec<Ink>,
    pub sheets: Vec<Sheet>,
    pub plates: Vec<Plate>,
    /// Words that are struck out, in the order of the rows.
    pub strokes: Vec<Stroke>,
    /// Signs of footnotes: characters of the chapter. And those that are not shown.
    pub signs: Vec<Range<u32>>,
    pub hidden: Vec<Range<u32>>,
    /// Ends of lines inside of paragraphs: they are set as spaces.
    pub joined: Vec<u32>,
    /// Cells of tables and lines of programs begin at these characters. The text does not divide them; whoever copies them gets this sign
    /// between them.
    pub divided: Vec<(u32, char)>,
    pub words: u32,
    /// Width and height of a page.
    pub size: (f32, f32),
    /// Height of a row in design units.
    pub line: f32,
    /// From the top of a row to the top and to the bottom of its letters: the band of a mark.
    pub band: (f32, f32),
    /// Room left free above the text of the first page.
    pub opening: f32,
    /// First run of the row that is being made: letters of different rows never share a run.
    fresh: usize,
}

impl Set {
    /// One empty page that holds all characters of a chapter.
    pub fn blank(chapter: usize, source: &Source, layout: &Layout) -> Self {
        let chars: Arc<[char]> = source.text.chars().collect();
        let sheet = Sheet { rows: 0..0, chars: 0..chars.len() as u32 };
        Self {
            chapter,
            words: text::words_before(&chars).last().copied().unwrap_or(0),
            chars,
            size: (layout.width, layout.height),
            line: layout.line,
            sheets: vec![sheet],
            ..Default::default()
        }
    }
}

/// Asked for between paragraphs: false stops the work, nobody waits for it any more.
pub type GoOn<'a> = &'a dyn Fn() -> bool;

/// A paragraph on its way to the page.
struct Draft {
    kind: Kind,
    /// Characters of the chapter, without those of a drop cap.
    from: usize,
    set: Vec<char>,
    /// How far its lines stand in, and the sign before the first of them: of an item of a list.
    left: f32,
    sign: Option<usize>,
    /// A row of a table whose cells need a line between them.
    parted: bool,
    /// Which of its letters go to the left. `None` for nearly every paragraph.
    levels: Option<Levels>,
    /// Its letters, in a line that it shares with other paragraphs; it begins there at the character `base`.
    shaped: Rc<Shaped>,
    base: usize,
    pieces: Vec<Piece>,
    settings: Vec<Setting>,
    measure: Measure,
    /// What stands out, by the characters of the paragraph.
    accents: Accents,
    size: f32,
    /// Centred lines.
    centred: bool,
    /// A title that the text itself does not have, as in FB2: its letters stand for no character.
    bare: bool,
    plate: usize,
}

impl Draft {
    /// Edges of its characters and of its end.
    fn edges(&self) -> &[f32] {
        &self.shaped.edges[self.base..=self.base + self.set.len()]
    }
}

/// Letters shaped at a time. DirectWrite takes as long to begin a line as it takes for a hundred letters, and most paragraphs
/// of a story are shorter than that: they are shaped together.
const AT_ONCE: usize = 3000;

struct Setter<'a> {
    source: &'a Source,
    chars: &'a [char],
    layout: &'a Layout,
    shaper: &'a dyn Shaper,
    face: Face,
    metrics: Metrics,
    space: f32,
    hyphen: Shaped,
    hyphen_width: f32,
    /// Width of a letter in a program.
    letter: std::cell::OnceCell<f32>,
}

/// Sets a chapter. `None` when `go_on` said so.
pub fn set(source: &Source, chapter: usize, layout: &Layout, opening: f32, shaper: &dyn Shaper, go_on: GoOn) -> Option<Set> {
    let chars: Arc<[char]> = source.text.chars().collect();
    let setter = Setter::new(source, &chars, layout, shaper);
    let plan = setter.plan(opening, go_on)?;
    Some(Set { chars: chars.clone(), ..setter.finish(plan, chapter) })
}

/// Only counts the pages of a chapter, in two thirds of the time.
pub fn count(source: &Source, layout: &Layout, opening: f32, shaper: &dyn Shaper, go_on: GoOn) -> Option<usize> {
    let chars: Vec<char> = source.text.chars().collect();
    Setter::new(source, &chars, layout, shaper).plan(opening, go_on).map(|plan| plan.pages.len())
}

/// A chapter whose lines and pages are decided.
struct Plan {
    drafts: Vec<Draft>,
    pages: Vec<pages::PageParts>,
    grid: Grid,
    plates: Vec<Plate>,
    cap: Option<Cap>,
    /// Rows of the first page that stay free, and whether a title goes there.
    opened: usize,
    titled: bool,
}

/// A paragraph whose letters are known.
struct Ready {
    set: Vec<char>,
    accents: Accents,
    shaped: Rc<Shaped>,
    base: usize,
}

/// One that waits for its letters: the number of its block, and what `Ready` holds.
type Waiting = (usize, Vec<char>, Accents, usize);

/// A first letter large enough to stand beside several lines.
struct Cap {
    /// Characters of the chapter that it takes: a letter.
    at: usize,
    shaped: Shaped,
    size: f32,
    /// Room it takes from the lines beside it.
    room: f32,
    left: f32,
    base: f32,
    lines: usize,
}

impl<'a> Setter<'a> {
    fn new(source: &'a Source, chars: &'a [char], layout: &'a Layout, shaper: &'a dyn Shaper) -> Self {
        let face = layout.face();
        let probe = shaper.shape(&[' ', '-'], &face, layout.size, &[]);
        Self {
            source,
            chars,
            layout,
            shaper,
            metrics: shaper.metrics(&face),
            space: probe.edges[1],
            hyphen_width: probe.edges[2] - probe.edges[1],
            hyphen: shaper.shape(&['-'], &face, layout.size, &[]),
            letter: Default::default(),
            face,
        }
    }

    fn plan(&self, opening: f32, go_on: GoOn) -> Option<Plan> {
        let rows = self.layout.rows();
        let (space, steps) = self.layout.apart();
        let mut blocks = text::blocks(self.source, self.chars);
        // A cover or another picture alone in its chapter has the page for itself.
        let picture = blocks.iter().any(|b| matches!(b.kind, Kind::Picture(_)))
            && blocks.iter().all(|b| matches!(b.kind, Kind::Picture(_) | Kind::Blank));
        let opening = if picture { 0. } else { opening };
        // The opening takes whole rows, so that the pages beside each other stay in line.
        let mut opened = ((opening / self.layout.line - 0.02).ceil().max(0.) as usize).min(rows - 2);
        let story = blocks.iter().any(|b| !matches!(b.kind, Kind::Title | Kind::Blank));
        if opening > 0. && story {
            // The look draws the title itself.
            blocks.retain(|b| b.kind != Kind::Title);
        }
        let cap = blocks.iter().find(|b| b.kind != Kind::Blank).filter(|_| opening > 0.).and_then(|b| self.drop_cap(b));
        let ready = self.shape_all(&blocks, cap.as_ref(), go_on)?;
        let tables = self.tables(&blocks, &ready);
        let mut drafts: Vec<Draft> = Vec::with_capacity(blocks.len());
        let mut items: Vec<Item> = Vec::with_capacity(blocks.len());
        let mut plates = Vec::new();
        let (mut gap, mut ended) = (0, 0);
        let title: Vec<char> = self.source.title.trim().chars().collect();
        if opening <= 0. && story && !picture && !title.is_empty() && !self.source.goes_on && blocks.iter().all(|b| b.kind != Kind::Title) {
            let (draft, item) = self.heading(Draft { bare: true, ..self.empty(Kind::Title, 0) }, &title, rows);
            drafts.push(draft);
            items.push(item);
            gap = 1;
        }
        for ((block, ready), table) in blocks.iter().zip(ready).zip(tables.iter()) {
            if !go_on() {
                return None;
            }
            if block.kind == Kind::Blank {
                gap = 1;
                continue;
            }
            let cap = cap.as_ref().filter(|_| drafts.is_empty());
            let (draft, mut item) = match block.kind {
                Kind::Item { depth, sign } => self.item(block, depth, sign, ready, &tables),
                Kind::Table => self.row(block, ready, table.as_ref()),
                Kind::Code(form) => self.program(block, form),
                _ => self.draft(block, cap, ready, rows, &mut plates),
            };
            let own = item.above;
            item.above = (own.max(gap) * steps).max(space);
            gap = matches!(block.kind, Kind::Break | Kind::Title) as u16;
            // A title in two lines is one title.
            if block.kind == Kind::Under || block.kind == Kind::Title && drafts.last().is_some_and(|last| last.kind == Kind::Title) {
                item.above = 0;
            }
            // What belongs together stays close: the rows of a table, the items of a list, the lines of a program.
            item.above = match forms::apart(drafts.last().map(|last| last.kind), block.kind) {
                Some(true) => item.above.max(steps),
                Some(false) => own * steps,
                None => item.above,
            };
            // The lines of one verse stay close, the verse itself stands apart, and so does the next one.
            let verses = drafts.last().map_or((false, false), |last| (last.kind == Kind::Verse, block.kind == Kind::Verse));
            let between = &self.chars[ended.min(block.chars.start)..block.chars.start];
            if verses == (true, true) && between.iter().filter(|c| **c == '\n').count() < 2 {
                item.above = 0;
            } else if verses.0 || verses.1 && !drafts.is_empty() {
                item.above = item.above.max(steps);
            }
            ended = block.chars.end;
            drafts.push(draft);
            items.push(item);
        }
        // The first and the last line of a verse do not stand alone on a page.
        let verse = |n: usize| drafts.get(n).is_some_and(|d| d.kind == Kind::Verse);
        for n in (1..drafts.len()).filter(|&n| verse(n) && verse(n - 1)) {
            if n < 2 || !verse(n - 2) || !verse(n + 1) {
                items[n].clings = 120.;
            }
        }
        let grid = Grid { rows, first: rows - opened, columns: self.layout.columns, parts: steps };
        let pages = pages::pages(&items, grid);
        if picture && pages.len() == 1 {
            // In the middle of the page.
            opened = (rows - pages::filled(&pages[0], steps).end.div_ceil(steps) as usize) / 2;
        }
        Some(Plan { drafts, pages, grid, plates, cap, opened, titled: opening > 0. })
    }

    fn finish(&self, mut plan: Plan, chapter: usize) -> Set {
        let words = text::words_before(self.chars);
        let mut out = Set {
            chapter,
            words: *words.last().unwrap_or(&0),
            size: (self.layout.width, self.layout.height),
            line: self.layout.line,
            band: self.band(),
            signs: self.signs(&plan.drafts),
            joined: self.joined(&plan.drafts),
            divided: self.divided(),
            hidden: self.source.runs.iter().filter(|run| run.style.hidden).map(|run| run.from as u32..run.to as u32).collect(),
            opening: if plan.titled { plan.opened as f32 * self.layout.line } else { 0. },
            plates: std::mem::take(&mut plan.plates),
            ..Default::default()
        };
        for (n, parts) in plan.pages.iter().enumerate() {
            let from = out.rows.len() as u32;
            let at = if n == 0 { plan.opened as f32 } else { 0. };
            for part in parts {
                let cap = plan.cap.as_ref().filter(|_| part.item == 0);
                self.place(&plan.drafts[part.item as usize], part, at + part.at as f32 / plan.grid.parts as f32, cap, &mut out);
            }
            out.sheets.push(Sheet { rows: from..out.rows.len() as u32, chars: 0..0 });
        }
        // Every character belongs to a row: white space to the one before it, a title that is not drawn to the first one.
        let count = self.chars.len() as u32;
        for n in 0..out.rows.len() {
            let from = if n == 0 { 0 } else { out.rows[n].chars.start };
            let to = out.rows.get(n + 1).map_or(count, |r| r.chars.start);
            out.rows[n].chars = from..to;
            out.rows[n].words = words[from as usize];
        }
        let mut end = count;
        for (n, sheet) in out.sheets.iter_mut().enumerate().rev() {
            let start = if n == 0 { 0 } else { out.rows.get(sheet.rows.start as usize).map_or(end, |r| r.chars.start) };
            sheet.chars = start..end;
            end = start;
        }
        out
    }

    /// Signs of footnotes, by the characters of the chapter.
    fn signs(&self, drafts: &[Draft]) -> Vec<Range<u32>> {
        let own = |draft: &Draft| {
            let from = draft.from;
            draft.accents.signs.iter().map(move |sign| (from + sign.start) as u32..(from + sign.end) as u32).collect::<Vec<_>>()
        };
        drafts.iter().flat_map(own).collect()
    }

    /// Ends of lines inside of paragraphs.
    fn joined(&self, drafts: &[Draft]) -> Vec<u32> {
        let texts = drafts.iter().filter(|draft| draft.kind == Kind::Text);
        let own = texts.flat_map(|draft| draft.from..(draft.from + draft.set.len()).min(self.chars.len()));
        own.filter(|&n| self.chars[n] == '\n').map(|n| n as u32).collect()
    }

    /// Baseline from the top of a row, with the letters in its middle as every browser puts them.
    fn base(&self, size: f32) -> f32 {
        let (up, down) = (self.metrics.ascent * size, self.metrics.descent * size);
        (self.layout.line - up - down) / 2. + up
    }

    fn band(&self) -> (f32, f32) {
        let size = self.layout.size;
        let base = self.base(size);
        (base - self.metrics.cap * size - size * 0.24, base + size * 0.36)
    }

    fn drop_cap(&self, block: &Block) -> Option<Cap> {
        let style = self.layout.drop_cap.as_ref()?;
        let lines = style.lines.clamp(2, 5);
        let letter = *self.chars.get(block.chars.start)?;
        // Not for speech that opens the chapter, and not for a line or two that would leave the letter alone.
        if block.kind != Kind::Text
            || !letter.is_uppercase()
            || (block.chars.len() as f32) < self.layout.width / self.layout.size * 2. * (lines as f32 - 0.5)
        {
            return None;
        }
        let face = Face { family: style.family.clone(), weight: style.weight, bold: style.weight, lining: false };
        let metrics = self.shaper.metrics(&face);
        // Its top at the height of the capitals of the first line, its foot on the last line beside it.
        let height = (lines - 1) as f32 * self.layout.line + self.metrics.cap * self.layout.size;
        let size = height / metrics.cap.max(0.3);
        let shaped = self.shaper.shape(&[letter], &face, size, &[]);
        let left = self.shaper.bearing(letter, &face) * size;
        let width = shaped.edges[1] - left;
        // A word of one letter is followed by a space, the rest of a word stands closer.
        let alone = self.chars.get(block.chars.start + 1).is_some_and(|c| c.is_whitespace());
        let room = width + style.gap + if alone { self.space * 0.6 } else { 0. };
        Some(Cap {
            at: block.chars.start,
            shaped,
            size,
            room,
            left,
            base: (lines - 1) as f32 * self.layout.line + self.base(self.layout.size),
            lines,
        })
    }

    /// The characters to set, with the signs a printer would use, and what stands out among them.
    fn dressed(&self, chars: Range<usize>) -> (Vec<char>, Accents) {
        let (from, mut set) = (chars.start, Vec::new());
        dress(&self.chars[chars], &mut set);
        accent::change(self.source, from, &mut set);
        let accents = Accents::of(self.source, self.chars, from, &set);
        (set, accents)
    }

    /// Shapes the paragraphs, many of them in one line. For each block its dressed characters, the line and its place there.
    fn shape_all(&self, blocks: &[Block], cap: Option<&Cap>, go_on: GoOn) -> Option<Vec<Option<Ready>>> {
        let mut out: Vec<Option<Ready>> = Vec::with_capacity(blocks.len());
        let mut line: Vec<char> = Vec::with_capacity(AT_ONCE + 500);
        let mut cuts = Vec::new();
        let mut waiting: Vec<Waiting> = Vec::new();
        let flush = |line: &mut Vec<char>, cuts: &mut accent::Cuts, waiting: &mut Vec<Waiting>, out: &mut Vec<Option<Ready>>| {
            if !line.is_empty() {
                let shaped = Rc::new(self.shaper.shape(line, &self.face, self.layout.size, cuts));
                for (n, set, accents, base) in waiting.drain(..) {
                    out[n] = Some(Ready { set, accents, shaped: shaped.clone(), base });
                }
                line.clear();
                cuts.clear();
            }
        };
        for (n, block) in blocks.iter().enumerate() {
            out.push(None);
            if !matches!(block.kind, Kind::Text | Kind::Verse | Kind::Item { .. } | Kind::Table) {
                continue;
            }
            let from = cap.filter(|c| c.at == block.chars.start).map_or(block.chars.start, |c| c.at + 1);
            let (set, accents) = self.dressed(from..block.chars.end);
            if line.len() + set.len() > AT_ONCE {
                if !go_on() {
                    return None;
                }
                flush(&mut line, &mut cuts, &mut waiting, &mut out);
            }
            // A paragraph that goes to the left as a whole: marks at both ends tell the signs there which way they look.
            let turned = Levels::of(&set).is_some_and(|levels| levels.is_turned());
            line.extend(turned.then_some(forms::TO_THE_LEFT));
            let base = line.len();
            line.extend_from_slice(&set);
            line.extend(turned.then_some(forms::TO_THE_LEFT));
            line.push(' ');
            cuts.extend(accents.cuts.iter().map(|(chars, accent)| (base + chars.start..base + chars.end, *accent)));
            waiting.push((n, set, accents, base));
        }
        flush(&mut line, &mut cuts, &mut waiting, &mut out);
        Some(out)
    }

    fn draft(&self, block: &Block, cap: Option<&Cap>, ready: Option<Ready>, rows: usize, plates: &mut Vec<Plate>) -> (Draft, Item) {
        let layout = self.layout;
        let from = cap.map_or(block.chars.start, |c| c.at + 1);
        let source = &self.chars[from..block.chars.end];
        let mut draft = self.empty(block.kind, from);
        let one = |rows: usize| vec![Choice { rows: rows as u16, ..Default::default() }];
        match block.kind {
            Kind::Picture(index) => {
                let (plate, options) = self.plate(index, block.chars.start, rows);
                draft.plate = plates.len();
                plates.push(plate);
                return (draft, Item { options, whole: true, ..Default::default() });
            }
            Kind::Break => {
                draft.centred = true;
                dress(source, &mut draft.set);
                return (draft, Item { above: 1, options: one(1), whole: true, inner: true, ..Default::default() });
            }
            Kind::Title | Kind::Heading | Kind::Under => return self.heading(draft, source, rows),
            // Those of the last line are drafted in `forms`.
            Kind::Text | Kind::Verse | Kind::Blank => {}
            Kind::Item { .. } | Kind::Table | Kind::Code(_) => {}
        }
        if let Some(ready) = ready {
            (draft.set, draft.accents, draft.shaped, draft.base) = (ready.set, ready.accents, ready.shaped, ready.base);
        }
        self.lift(&mut draft, &self.face);
        draft.levels = Levels::of(&draft.set);
        let mut together = 0;
        if let Some(cap) = cap {
            draft.measure.beside = (cap.lines, cap.room);
            together = cap.lines as u16;
        }
        if block.kind == Kind::Verse {
            // One that does not fit goes on further to the right.
            (draft.measure.indent, draft.measure.hang) = (layout.verse(), layout.verse() * 1.6);
        }
        let item = self.broken(&mut draft, source);
        (draft, Item { together, ..item })
    }

    /// Breaks a paragraph into lines, in as many ways as its pages may want.
    fn broken(&self, draft: &mut Draft, source: &[char]) -> Item {
        let layout = self.layout;
        let narrowest = draft.measure.width - draft.measure.beside.1.max(draft.measure.indent).max(draft.measure.hang);
        draft.pieces = lines::pieces(&draft.accents.masked(&draft.set), source, draft.edges(), narrowest, layout.hyphens);
        keep_signs(&mut draft.pieces, &draft.accents);
        let paragraph = Paragraph::new(&draft.set, draft.edges(), &draft.pieces, draft.measure);
        draft.settings = if draft.kind == Kind::Verse { vec![paragraph.plain()] } else { paragraph.settings() };
        let best = draft.settings.first().map_or(0., |s| s.cost);
        let lines = draft.settings.first().map_or(1, |s| s.lines.len());
        // Another number of lines is offered to a page that needs it, if hardly anybody would notice.
        let bearable = 8_000. + 1_600. * lines as f32;
        draft.settings.retain(|s| s.cost - best < bearable);
        let options: Vec<Choice> = draft
            .settings
            .iter()
            .map(|s| Choice {
                rows: s.lines.len() as u16,
                cost: if s.lines.len() == lines { 0. } else { 5. + 25. * (s.cost - best).max(0.) / bearable },
                hyphens: s.lines.iter().take(64).enumerate().filter(|(_, l)| l.hyphen).fold(0, |all, (n, _)| all | 1 << n),
            })
            .collect();
        Item { options, ..Default::default() }
    }

    fn empty(&self, kind: Kind, from: usize) -> Draft {
        let layout = self.layout;
        Draft {
            kind,
            from,
            set: Vec::new(),
            left: 0.,
            sign: None,
            parted: false,
            levels: None,
            shaped: Default::default(),
            base: 0,
            pieces: Vec::new(),
            settings: Vec::new(),
            measure: Measure {
                width: layout.width,
                size: layout.size,
                indent: layout.indent,
                hang: 0.,
                beside: (0, 0.),
                space: self.space,
                hyphen: self.hyphen_width,
                ragged: !layout.justify,
            },
            accents: Accents::default(),
            size: layout.size,
            centred: false,
            bare: false,
            plate: 0,
        }
    }

    /// Larger letters in the middle, in lines of about the same width, without hyphens.
    fn heading(&self, mut draft: Draft, source: &[char], rows: usize) -> (Draft, Item) {
        let layout = self.layout;
        draft.centred = true;
        draft.size = (layout.size * if draft.kind == Kind::Title { 1.42 } else { 1.16 }).min(layout.line * 0.86);
        if draft.bare {
            dress(source, &mut draft.set);
        } else {
            (draft.set, draft.accents) = self.dressed(draft.from..draft.from + source.len());
            // A heading is set in its own way, whatever the file thinks of it; only a word in it may stand out.
            let whole = draft.set.iter().filter(|c| c.is_alphabetic()).count();
            let slanted = |n: usize| draft.accents.at(n).italic && draft.set[n].is_alphabetic();
            let most = (0..draft.set.len()).filter(|&n| slanted(n)).count() * 2 > whole;
            draft.accents.cuts.iter_mut().for_each(|cut| cut.1 = Accent { italic: cut.1.italic && !most, bold: false });
        }
        let face = Face { lining: true, ..self.face.clone() };
        draft.shaped = Rc::new(self.shaper.shape(&draft.set, &face, draft.size, &draft.accents.cuts));
        self.lift(&mut draft, &face);
        draft.levels = Levels::of(&draft.set);
        draft.measure = Measure { size: draft.size, indent: 0., ..draft.measure };
        draft.pieces = whole_words(&lines::pieces(&draft.accents.masked(&draft.set), source, draft.edges(), layout.width, true));
        let widths: Vec<f32> = draft.pieces.iter().map(|p| p.right - p.left).collect();
        let lines = lines::balanced(&widths, self.space * draft.size / layout.size, layout.width * 0.94);
        let options = vec![Choice { rows: lines.len() as u16, ..Default::default() }];
        let whole = lines.len() * 2 < rows;
        draft.settings.push(Setting {
            cost: 0.,
            lines: lines.iter().map(|l| Cut { from: l.start as u32, to: l.end as u32 - 1, ratio: 0., hyphen: false }).collect(),
        });
        (draft, Item { above: 1, options, whole, keep: true, ..Default::default() })
    }

    /// Size of a picture on the page: never larger than its file, never wider than the column, in whole rows.
    fn plate(&self, index: usize, offset: usize, rows: usize) -> (Plate, Vec<Choice>) {
        let layout = self.layout;
        let picture = self.source.pictures.get(index);
        let (w, h) = picture.map_or((0., 0.), |p| (p.size.0 as f32, p.size.1 as f32));
        let (file, alt) = picture.map(|p| (p.file.clone(), p.alt.clone())).unwrap_or_default();
        if w < 1. || h < 1. {
            // It cannot be read: a quiet frame of two rows holds its place and the words for it.
            return (
                Plate { file, offset, width: layout.width * 0.64, height: layout.line * 1.6, alt },
                vec![Choice { rows: 2, ..Default::default() }],
            );
        }
        let air = layout.line * AIR;
        let most = rows as f32 * layout.line;
        // A picture for the whole page may fill it to the last row, others keep some air.
        let scale = (layout.width / w).min(most / h).min(1.);
        let (width, height) = (w * scale, h * scale);
        let full = height > most * 0.9;
        let whole = if full { rows } else { (((height + air) / layout.line).ceil() as usize).clamp(1, rows) };
        let least = ((whole as f32 * 0.5).ceil() as usize).max(1);
        // Letting it shrink, at most to the half, is better than an empty page before it. Who wants to see it large presses it.
        let options =
            (least..=whole).rev().map(|r| Choice { rows: r as u16, cost: (whole - r) as f32 / whole as f32 * 190., hyphens: 0 }).collect();
        (Plate { file, offset, width, height, alt }, options)
    }

    /// Makes figures above and below the line and small capitals as small as they shall be, before the lines are measured: what follows
    /// closes up.
    fn lift(&self, draft: &mut Draft, face: &Face) {
        if draft.accents.lifts.is_empty() {
            return;
        }
        // The other letters of the line stay where they are, so this paragraph gets one of its own.
        let own = draft.shaped.part(draft.base..draft.base + draft.set.len());
        let face = Face { lining: true, ..face.clone() };
        let mut out = Shaped { fonts: own.fonts.clone(), ..Default::default() };
        let keep = |out: &mut Shaped, chars: Range<usize>, gain: f32| {
            let here = own.glyphs.iter().filter(|glyph| chars.contains(&(glyph.at as usize)));
            out.glyphs.extend(here.map(|glyph| Glyph { x: glyph.x - gain, ..*glyph }));
            out.edges.extend(own.edges[chars.clone()].iter().map(|edge| edge - gain));
        };
        let (mut done, mut gain) = (0, 0.);
        for lift in &draft.accents.lifts {
            let chars = lift.chars.clone();
            keep(&mut out, done..chars.start, gain);
            let start = own.edges[chars.start] - gain;
            let cut = (0..chars.len(), draft.accents.at(chars.start));
            let small = self.shaper.shape(&draft.set[chars.clone()], &face, draft.size * lift.scale, &[cut]);
            for glyph in &small.glyphs {
                let id = small.fonts[glyph.font as usize];
                let font = out.fonts.iter().position(|font| *font == id).unwrap_or_else(|| {
                    out.fonts.push(id);
                    out.fonts.len() - 1
                }) as u16;
                out.glyphs.push(Glyph { x: start + glyph.x, at: glyph.at + chars.start as u32, font, ..*glyph });
            }
            out.edges.extend(small.edges[..chars.len()].iter().map(|edge| start + edge));
            gain = own.edges[chars.end] - start - small.width();
            done = chars.end;
        }
        keep(&mut out, done..draft.set.len(), gain);
        out.edges.push(own.width() - gain);
        (draft.shaped, draft.base) = (Rc::new(out), 0);
    }

    /// Puts the lines of a part of a paragraph on the page, the first one at this row.
    fn place(&self, draft: &Draft, part: &pages::Part, at: f32, cap: Option<&Cap>, out: &mut Set) {
        let layout = self.layout;
        let row = |chars: Range<u32>, look: Look, at: f32, tall: u16, runs: Range<u32>| Row {
            chars,
            look,
            left: 0.,
            right: 0.,
            at,
            tall,
            runs,
            words: 0,
            ratio: 0.,
        };
        let first = draft.from as u32;
        let runs = out.runs.len() as u32;
        out.fresh = out.runs.len();
        match draft.kind {
            Kind::Picture(_) => {
                let tall = part.to - part.from;
                let plate = &mut out.plates[draft.plate];
                // Shrunk to the rows it got.
                let most = tall as f32 * layout.line - if tall as usize >= layout.rows() { 0. } else { layout.line * AIR };
                let scale = (most / plate.height).min(1.);
                (plate.width, plate.height) = (plate.width * scale, plate.height * scale);
                let mut row = row(first..first + 1, Look::Picture(draft.plate as u16), at, tall, runs..runs);
                row.left = (layout.width - plate.width) / 2.;
                row.right = row.left + plate.width;
                out.rows.push(row);
            }
            Kind::Break => {
                let signs: Vec<usize> = (0..draft.set.len()).filter(|&n| lines::drawn(draft.set[n])).collect();
                let dashes = signs.iter().all(|&n| matches!(draft.set[n], '-' | '\u{2013}' | '\u{2014}' | '_' | '=' | '\u{2500}'));
                let end = first + draft.set.len() as u32;
                let look = if dashes { Look::Rule } else { Look::Break };
                let mut row = row(first..end, look, at, 1, runs..runs);
                if dashes {
                    let half = layout.width * 0.09;
                    (row.left, row.right) = (layout.width / 2. - half, layout.width / 2. + half);
                } else {
                    // Signs stand apart from each other, and not as high as stars stand in a text.
                    let step = layout.size * 1.15;
                    let mut x = (layout.width - step * (signs.len() as f32 - 1.)) / 2.;
                    row.left = x - layout.size * 0.3;
                    for n in signs {
                        let shaped = self.shaper.shape(&draft.set[n..n + 1], &self.face, layout.size, &[]);
                        let half = shaped.edges[1] / 2.;
                        let drop = if draft.set[n] == '*' { 0.2 * layout.size } else { 0. };
                        for glyph in &shaped.glyphs {
                            push(
                                out,
                                &shaped,
                                glyph,
                                x - half + glyph.x,
                                first + n as u32,
                                (layout.size, self.base(layout.size) + drop, Tone::Quiet),
                            );
                        }
                        x += step;
                    }
                    row.right = x - step + layout.size * 0.3;
                    row.runs = runs..out.runs.len() as u32;
                }
                out.rows.push(row);
            }
            _ => {
                let paragraph = Paragraph::new(&draft.set, draft.edges(), &draft.pieces, draft.measure);
                let setting = &draft.settings[part.option as usize];
                for n in part.from..part.to {
                    let line = &setting.lines[n as usize];
                    let mut row = row(
                        0..0,
                        if matches!(draft.kind, Kind::Title | Kind::Heading | Kind::Under) { Look::Heading } else { Look::Text },
                        at + (n - part.from) as f32,
                        1,
                        0..0,
                    );
                    let start = out.runs.len() as u32;
                    out.fresh = out.runs.len();
                    let sign = if n == 0 { self.sign(draft, out) } else { None };
                    if let Some(cap) = cap.filter(|_| n == 0) {
                        for glyph in &cap.shaped.glyphs {
                            push(out, &cap.shaped, glyph, glyph.x - cap.left, cap.at as u32, (cap.size, cap.base, Tone::DropCap));
                        }
                    }
                    match &draft.levels {
                        Some(levels) => self.place_turned(draft, levels, &paragraph, n as usize, line, &mut row, out),
                        None => self.place_line(draft, &paragraph, n as usize, line, &mut row, out),
                    }
                    if let Some((left, right)) = sign {
                        (row.left, row.right) = (row.left.min(left), row.right.max(right));
                    }
                    if let Some(cap) = cap.filter(|_| n == 0) {
                        row.chars.start = cap.at as u32;
                        row.left = 0.;
                    }
                    row.runs = start..out.runs.len() as u32;
                    out.rows.push(row);
                }
            }
        }
    }

    /// Baseline of the letters of a paragraph, from the top of their row.
    fn stands(&self, draft: &Draft) -> f32 {
        self.base(draft.size.min(self.layout.size * 1.2)) + (draft.size - self.layout.size).max(0.) * 0.08
    }

    /// How a letter is drawn: its size, its height, its darkness.
    fn how(draft: &Draft, own: usize, size: f32, base: f32) -> (f32, f32, Tone) {
        let lift = draft.accents.lifts.iter().find(|lift| lift.chars.contains(&own));
        lift.map_or((size, base, Tone::Text), |lift| {
            (size * lift.scale, base - lift.up * draft.size, if lift.quiet { Tone::Quiet } else { Tone::Text })
        })
    }

    fn place_line(&self, draft: &Draft, paragraph: &Paragraph, n: usize, line: &Cut, row: &mut Row, out: &mut Set) {
        let first = draft.from as u32;
        let fit = paragraph.fit(line, n);
        // Only the places of the letters give way: two hundredths more size are one more row of pixels at some sizes, and the line looks larger.
        let size = draft.size;
        let ideal = if draft.centred { self.space * draft.size / self.layout.size } else { paragraph.ideal_space() };
        let base = self.stands(draft);
        let pieces = &draft.pieces[line.from as usize..=line.to as usize];
        let mut x = if draft.centred {
            let width: f32 = pieces.iter().map(|p| p.right - p.left).sum::<f32>() + ideal * (pieces.len() - 1) as f32;
            (self.layout.width - width) / 2.
        } else {
            draft.left + paragraph.starts_at(n, line.from as usize)
        };
        row.chars = if draft.bare { 0..0 } else { first + pieces[0].from..first + pieces[pieces.len() - 1].to };
        row.left = x;
        row.ratio = line.ratio;
        let glyphs = &draft.shaped.glyphs;
        for (k, piece) in pieces.iter().enumerate() {
            let base_at = draft.base as u32;
            let start = glyphs.partition_point(|g| g.at < base_at + piece.from);
            for glyph in glyphs[start..].iter().take_while(|g| g.at < base_at + piece.to) {
                let own = glyph.at - base_at;
                if !lines::drawn(draft.set[own as usize]) {
                    continue;
                }
                let at = x + (glyph.x - piece.left) * fit.scale + fit.letter * (own - piece.from) as f32;
                let how = Self::how(draft, own as usize, size, base);
                push(out, &draft.shaped, glyph, at, if draft.bare { HYPHEN } else { first + own }, how);
            }
            if !draft.accents.struck.is_empty() {
                let edges = &draft.edges()[piece.from as usize..=piece.to as usize];
                let place = |n: usize| x + (edges[n] - piece.left) * fit.scale + fit.letter * n as f32;
                self.strike(draft, piece, place, base, out);
            }
            x += (piece.right - piece.left) * fit.scale + fit.letter * (piece.to - piece.from) as f32;
            if k + 1 < pieces.len() {
                match piece.after {
                    After::Space { stretch, .. } => x += ideal + fit.space * stretch,
                    After::Cell { gap } => {
                        self.between(draft, x + gap / 2., out);
                        x += gap;
                    }
                    _ => {}
                }
            }
        }
        if line.hyphen {
            let last = pieces[pieces.len() - 1].to;
            let accent = draft.accents.at(last as usize - 1);
            let other = (accent != Accent::default()).then(|| self.shaper.shape(&['-'], &self.face, self.layout.size, &[(0..1, accent)]));
            let hyphen = other.as_ref().unwrap_or(&self.hyphen);
            for glyph in &hyphen.glyphs {
                push(out, hyphen, glyph, x + glyph.x, (first + last) | HYPHEN, (size, base, Tone::Text));
            }
            x += self.hyphen_width * fit.scale;
        }
        row.right = x;
    }

    /// Draws a line through the letters of a piece that are struck out, joined with that of the piece before.
    fn strike(&self, draft: &Draft, piece: &Piece, place: impl Fn(usize) -> f32, base: f32, out: &mut Set) {
        let (from, to) = (piece.from as usize, piece.to as usize);
        for struck in draft.accents.struck.iter().filter(|struck| struck.start < to && struck.end > from) {
            let (left, right) = (place(struck.start.max(from) - from), place(struck.end.min(to) - from));
            let row = out.rows.len() as u32;
            match out.strokes.last_mut() {
                Some(last) if last.row == row && struck.start < from && !last.between => last.right = right,
                _ => {
                    let y = base - self.metrics.x * draft.size * 0.52;
                    out.strokes.push(Stroke { row, left, right, y, thick: draft.size * 0.05, between: false });
                }
            }
        }
    }
}

/// No line begins with the sign of a footnote, also where a space stands before it.
fn keep_signs(pieces: &mut [Piece], accents: &Accents) {
    for sign in &accents.signs {
        let own = pieces.partition_point(|piece| piece.from < sign.start as u32);
        if own > 0 && pieces.get(own).is_some_and(|piece| piece.from == sign.start as u32) {
            match &mut pieces[own - 1].after {
                After::Space { cost, .. } => *cost = None,
                After::Open { cost } => *cost = 500.,
                _ => {}
            }
        }
    }
}

/// Adds a glyph, to the last run if it is of the same kind.
fn push(out: &mut Set, shaped: &Shaped, glyph: &Glyph, x: f32, at: u32, (size, base, tone): (f32, f32, Tone)) {
    let (font, base) = (shaped.fonts[glyph.font as usize], base + glyph.y);
    let index = out.inks.len() as u32;
    match out.runs[out.fresh..].last_mut() {
        Some(run)
            if run.font == font
                && run.size == size
                && run.base == base
                && run.tone == tone
                && run.emoji == glyph.emoji
                && run.glyphs.end == index =>
        {
            run.glyphs.end += 1
        }
        _ => out.runs.push(Run { font, size, base, tone, emoji: glyph.emoji, glyphs: index..index + 1 }),
    }
    out.inks.push(Ink { id: glyph.id, x, at });
}

/// Joins the pieces of each word again.
fn whole_words(pieces: &[Piece]) -> Vec<Piece> {
    let mut out: Vec<Piece> = Vec::with_capacity(pieces.len());
    let mut inside = false;
    for piece in pieces {
        match out.last_mut().filter(|_| inside) {
            Some(last) => (last.to, last.right, last.after) = (piece.to, piece.right, piece.after),
            None => out.push(*piece),
        }
        inside = matches!(piece.after, After::Hyphen { .. });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        book::letters::PICTURE,
        reader::{shape::tests::Blocks, text::Drawing},
        samples::{self, rows},
    };

    pub fn layout(width: f32, height: f32, columns: usize) -> Layout {
        Layout {
            family: "".into(),
            weight: 400.,
            bold: 600.,
            size: 20.,
            line: 32.,
            indent: 28.,
            space: 0.,
            justify: true,
            hyphens: true,
            width,
            height,
            columns,
            drop_cap: None,
        }
    }

    fn drawing(offset: usize, size: (u32, u32)) -> Drawing {
        Drawing { offset, file: "a".into(), size, alt: String::new() }
    }

    fn cap() -> Option<DropCap> {
        Some(DropCap { family: "".into(), weight: 400., lines: 2, gap: 6. })
    }

    /// Every character that is seen is drawn exactly once, on the row and on the page that hold it, from left to right. Where letters of
    /// a script stand that is read from the right, they may stand in any order, but still each once.
    pub fn check(source: &Source, set: &Set, layout: &Layout) {
        let chars: Vec<char> = source.text.chars().collect();
        assert_eq!(set.chars.as_ref(), chars);
        let turned = Levels::of(&chars).is_some();
        let mut at = 0;
        let mut row = 0;
        for sheet in &set.sheets {
            assert_eq!(sheet.chars.start, at);
            assert!(sheet.chars.end >= at);
            at = sheet.chars.end;
            assert_eq!(sheet.rows.start, row);
            row = sheet.rows.end;
            let mut grid = 0.;
            let mut from = sheet.chars.start;
            for r in &set.rows[sheet.rows.start as usize..sheet.rows.end as usize] {
                assert!(r.at >= grid - 0.001, "rows overlap");
                grid = r.at + r.tall as f32;
                assert!(grid <= layout.rows() as f32 + 0.001, "a row below the page");
                assert_eq!(r.chars.start, from);
                from = r.chars.end;
                let mut x = f32::NEG_INFINITY;
                for run in &set.runs[r.runs.start as usize..r.runs.end as usize] {
                    for ink in &set.inks[run.glyphs.start as usize..run.glyphs.end as usize] {
                        assert!(turned || ink.x > x - 0.01 || run.tone == Tone::DropCap);
                        x = ink.x;
                        assert!(ink.x > -layout.size && ink.x < layout.width + layout.size * 0.5, "a letter at {}", ink.x);
                        assert!(r.chars.contains(&(ink.at & !HYPHEN)) || ink.at & HYPHEN != 0 && ink.at & !HYPHEN == r.chars.end);
                    }
                }
            }
            if !sheet.rows.is_empty() {
                assert_eq!(from, sheet.chars.end);
            }
        }
        assert_eq!(at as usize, chars.len());
        assert_eq!(row as usize, set.rows.len());
        let mut drawn: Vec<u32> = set.inks.iter().map(|i| i.at).filter(|at| at & HYPHEN == 0).collect();
        if turned {
            drawn.sort_unstable();
        }
        assert!(drawn.windows(2).all(|w| w[0] < w[1]), "letters out of order");
        let mut dressed = Vec::new();
        // A title that the screen draws, and all the rest.
        let mut hidden = 0;
        let mut expected = 0;
        for block in text::blocks(source, &chars) {
            if matches!(block.kind, Kind::Code(_)) {
                // A program stays as it was typed.
                dressed = chars[block.chars.clone()].to_vec();
            } else {
                dress(&chars[block.chars.clone()], &mut dressed);
                accent::change(source, block.chars.start, &mut dressed);
            }
            let dashes = block.kind == Kind::Break && dressed.iter().all(|c| matches!(c, '\u{2014}' | '-' | '_' | ' '));
            let count = if dashes { 0 } else { dressed.iter().filter(|c| lines::drawn(**c)).count() };
            expected += count;
            hidden += if block.kind == Kind::Title && set.opening > 0. { count } else { 0 };
        }
        let hidden = if drawn.len() == expected { 0 } else { hidden };
        assert_eq!(drawn.len() + hidden, expected);
    }

    pub fn story(paragraphs: usize) -> Source {
        let lines = samples::prose();
        let mut text = samples::text("reader.title_lines") + "\n\n";
        for n in 0..paragraphs {
            text += lines[(n * 7 + n / lines.len()) % lines.len()];
            text += "\n\n";
            if n % 23 == 22 {
                text += "***\n\n";
            }
        }
        Source { title: samples::text("reader.title"), text: text.trim_end().into(), ..Default::default() }
    }

    fn all(source: &Source, layout: &Layout, opening: f32) -> Set {
        let set = set(source, 0, layout, opening, &Blocks, &|| true).unwrap();
        check(source, &set, layout);
        set
    }

    #[test]
    fn line_and_paragraph_advances_are_constant_across_pages() {
        let paragraph = "A quiet morning by the river. ".repeat(12);
        let source = Source { text: vec![paragraph; 34].join("\n\n"), ..Default::default() };
        for gap in [0., 0.05, 0.1, 0.35, 0.6, 1.15, 2.5] {
            for line in [28., 28.2, 32.4] {
                let layout = Layout { line, space: gap, ..layout(440., 680., 2) };
                let set = all(&source, &layout, 0.);
                let mut gaps = 0;
                for sheet in &set.sheets {
                    let rows = &set.rows[sheet.rows.start as usize..sheet.rows.end as usize];
                    assert_eq!(rows[0].at, 0.);
                    for pair in rows.windows(2) {
                        let start = pair[1].chars.start as usize;
                        let between = set.chars[start - 1] == '\n';
                        gaps += between as usize;
                        let expected = 1. + if between { gap } else { 0. };
                        assert!((pair[1].at - pair[0].at - expected).abs() < 0.0001);
                    }
                }
                assert!(gaps > 0);
            }
        }
    }

    #[test]
    fn every_character_is_on_one_page_in_order() {
        let source = story(120);
        for (width, height) in [(500., 594.), (447., 588.), (260., 300.), (900., 700.), (120., 200.)] {
            for columns in [1, 2] {
                for (opening, drop_cap) in [(0., None), (165., cap()), (165., None)] {
                    let layout = Layout { drop_cap, ..layout(width, height, columns) };
                    all(&source, &layout, opening);
                }
            }
        }
    }

    /// The settings of the page, one after the other and all at once.
    #[test]
    fn every_choice_keeps_every_character() {
        let source = story(90);
        let plain = layout(447., 594., 2);
        let choices = [
            Layout { indent: 0., space: 0.5, ..plain.clone() },
            Layout { space: 0.25, ..plain.clone() },
            Layout { space: 1., ..plain.clone() },
            Layout { justify: false, ..plain.clone() },
            Layout { hyphens: false, ..plain.clone() },
            Layout { indent: 0., space: 0.75, justify: false, hyphens: false, drop_cap: cap(), ..plain.clone() },
        ];
        for layout in choices {
            for opening in [0., 165.] {
                let set = all(&source, &layout, opening);
                let cut = |row: &Row| set.inks[set.runs[row.runs.end as usize - 1].glyphs.end as usize - 1].at & HYPHEN != 0;
                let text: Vec<&Row> = set.rows.iter().filter(|row| row.look == Look::Text && !row.runs.is_empty()).collect();
                assert_eq!(text.iter().any(|row| cut(row)), layout.hyphens, "{layout:?}");
                // A full line ends at the edge or, on a page without one, somewhere before it.
                let ends: Vec<f32> = text.iter().filter(|row| row.ratio != 0.).map(|row| row.right).collect();
                assert!(if layout.justify { ends.len() > 100 } else { ends.is_empty() });
                assert!(text.iter().all(|row| row.right < layout.width + 15.), "{layout:?}");
            }
        }
    }

    #[test]
    fn paragraphs_keep_their_spacing_and_leave_the_remainder_at_the_foot() {
        let layout = Layout { indent: 0., space: 0.5, ..layout(500., 594., 2) };
        let set = all(&story(120), &layout, 0.);
        let ends: Vec<f32> = set.sheets[..set.sheets.len() - 1]
            .iter()
            .map(|sheet| {
                let last = &set.rows[sheet.rows.end as usize - 1];
                last.at + last.tall as f32
            })
            .collect();
        assert!(ends.iter().all(|end| (end * 2.).fract() == 0.), "{ends:?}");
        let free: f32 = ends.iter().map(|end| layout.rows() as f32 - end).sum();
        assert!(free <= ends.len() as f32, "{free} rows free on {} pages: {ends:?}", ends.len());
    }

    #[test]
    fn odd_chapters_have_a_page_too() {
        let title = samples::text("reader.odd_title");
        let plain = |text: &str| Source { text: text.into(), title: title.clone(), ..Default::default() };
        for text in rows::<String>("reader.odd") {
            for opening in [0., 165.] {
                let set = all(&plain(&text), &layout(500., 594., 2), opening);
                assert!(!set.sheets.is_empty(), "{text:?}");
            }
        }
        // Three lines of text: one page, and the room for the title above them.
        let set = all(&plain(&samples::text("reader.short")), &layout(500., 594., 2), 165.);
        assert_eq!((set.sheets.len(), set.rows.len(), set.rows[0].at), (1, 1, 6.));
        assert_eq!(set.rows[0].chars, 0..15);
    }

    #[test]
    fn pictures_take_their_place() {
        let sentences = rows::<String>("reader.sentences");
        for size in [(1200, 1700), (1700, 900), (300, 80), (20, 20), (0, 0), (100, 9000)] {
            let text = format!("{}\n\n{PICTURE}\n\n{}", sentences[0].repeat(60), sentences[1].repeat(60));
            let offset = text.chars().position(|c| c == PICTURE).unwrap();
            let source = Source { text, pictures: vec![drawing(offset, size)], ..Default::default() };
            let layout = layout(500., 594., 2);
            let set = all(&source, &layout, 0.);
            let row = set.rows.iter().find(|r| matches!(r.look, Look::Picture(_))).unwrap();
            let plate = &set.plates[0];
            assert!(plate.width <= 500.1 && plate.height <= row.tall as f32 * 32. + 0.1, "{size:?}: {plate:?} in {row:?}");
            if size.0 > 0 {
                let (shape, own) = (plate.width / plate.height, size.0 as f32 / size.1 as f32);
                assert!((shape / own - 1.).abs() < 0.01);
            }
        }
    }

    /// A chapter that begins with a few lines and a picture as high as the page: it gets smaller, or half of that page would stay empty.
    #[test]
    fn a_tall_picture_stands_under_a_few_lines() {
        let sentences = rows::<String>("reader.sentences");
        let text = format!("{}\n\n{PICTURE}\n\n{}", sentences[0], sentences[1].repeat(60));
        let offset = text.chars().position(|c| c == PICTURE).unwrap();
        let source = Source { text, pictures: vec![drawing(offset, (900, 1200))], ..Default::default() };
        let layout = layout(500., 594., 2);
        let set = all(&source, &layout, 165.);
        assert!(set.sheets[0].chars.end as usize > offset, "{:?}", set.sheets[0].chars);
        let row = set.rows.iter().find(|r| matches!(r.look, Look::Picture(_))).unwrap();
        // With some air over and under it.
        let air = row.tall as f32 * layout.line - set.plates[0].height;
        assert!((AIR - 0.01..1.9).contains(&(air / layout.line)), "{air} beside {row:?}");
        // On a page of its own it fills that.
        let alone = Source { text: PICTURE.to_string(), pictures: vec![drawing(0, (900, 1200))], ..Default::default() };
        let set = all(&alone, &layout, 0.);
        assert!(set.plates[0].height > (layout.rows() as f32 - 0.1) * layout.line, "{:?}", set.plates[0]);
    }

    #[test]
    fn a_title_that_the_text_does_not_have_is_shown_too() {
        let [title, text] = &rows::<String>("reader.untold")[..] else { panic!("a title and a text") };
        let source = Source { title: title.clone(), text: text.clone(), ..Default::default() };
        let set = all(&source, &layout(500., 594., 2), 0.);
        let looks: Vec<Look> = set.rows.iter().map(|r| r.look).collect();
        assert_eq!(looks, [Look::Heading, Look::Text, Look::Text]);
        assert_eq!((set.rows[0].chars.clone(), set.rows[1].chars.start, set.rows[1].at), (0..0, 0, 2.));
        // The look draws it itself.
        assert_eq!(all(&source, &layout(500., 594., 2), 165.).rows.len(), 2);
    }

    #[test]
    fn a_verse_does_not_leave_a_line_alone() {
        let [yes, verse, no] = &rows::<String>("reader.verse")[..] else { panic!("three texts") };
        for lead in 1..40 {
            let text = format!("{}\n\n{verse}\n\n{}", vec![yes.as_str(); lead].join("\n\n"), vec![no.as_str(); 30].join("\n\n"));
            let set = all(&Source { text, ..Default::default() }, &layout(500., 594., 2), 0.);
            let page = |n: usize| set.sheets.iter().position(|s| s.rows.contains(&(n as u32))).unwrap();
            assert_eq!((page(lead), page(lead + 2)), (page(lead + 1), page(lead + 3)), "{lead} lines before");
        }
    }

    #[test]
    fn a_verse_that_goes_on_stays_in_its_column() {
        let source = Source { text: vec![samples::text("reader.long_verse"); 6].join("\n"), ..Default::default() };
        for width in (220..=600).step_by(20) {
            let layout = layout(width as f32, 594., 1);
            let set = all(&source, &layout, 0.);
            let begins = |row: &Row| row.chars.start == 0 || set.chars[row.chars.start as usize - 1] == '\n';
            let first = set.rows[0].left;
            for row in &set.rows {
                // A comma may hang out a little, as everywhere.
                assert!(row.right < layout.width + layout.size * 0.5, "{width} wide, and a row ends at {}", row.right);
                assert!(if begins(row) { row.left == first } else { row.left > first });
            }
        }
    }

    #[test]
    fn a_cover_has_the_page_for_itself() {
        for (size, at, tall) in [((1000, 1500), 0., 18), ((400, 300), 3., 11)] {
            let source = Source {
                title: samples::text("reader.cover"),
                text: PICTURE.into(),
                pictures: vec![drawing(0, size)],
                ..Default::default()
            };
            let set = all(&source, &layout(500., 594., 2), 165.);
            assert_eq!((set.sheets.len(), set.opening, set.rows[0].at, set.rows[0].tall), (1, 0., at, tall));
        }
    }

    /// Real books, only on the machine that has them: ORBIT_BOOKS names a file with their paths, one on a line. Nothing of
    /// their text is printed.
    #[test]
    #[ignore]
    fn real_books_keep_every_character() {
        let Ok(list) = std::env::var("ORBIT_BOOKS") else { return };
        for (n, path) in std::fs::read_to_string(list).unwrap().lines().enumerate() {
            let book = orbit_core::books::import(path.trim().as_ref()).unwrap();
            let usual = [(500., 594., 2, 165.), (447., 588., 2, 0.), (300., 400., 1, 0.)];
            // The same with every setting of the page turned round.
            for (choice, (width, height, columns, opening)) in (0..2).flat_map(|choice| usual.map(|size| (choice, size))) {
                let layout = Layout { drop_cap: if opening > 0. { cap() } else { None }, ..layout(width, height, columns) };
                let other = Layout { indent: 0., space: 0.5, justify: false, hyphens: false, ..layout.clone() };
                let layout = if choice == 0 { layout } else { other };
                for (k, c) in book.chapters.iter().enumerate() {
                    let pictures = c.images.iter().map(|i| drawing(i.offset, (1200, 800))).collect();
                    let headings = book.toc.iter().filter(|t| t.chapter == k).map(|t| (t.offset, t.title.clone())).collect();
                    let (runs, links, forms) = (c.runs.clone(), c.links.clone(), c.forms.clone());
                    let source = Source {
                        title: c.title.clone(),
                        text: c.text.clone(),
                        runs,
                        links,
                        typed: c.typed,
                        forms,
                        pictures,
                        headings,
                        goes_on: false,
                    };
                    let set = set(&source, k, &layout, opening, &Blocks, &|| true).unwrap();
                    let good = std::panic::catch_unwind(|| check(&source, &set, &layout)).is_ok();
                    assert!(good, "book {n}, chapter {k}, page of {width} x {height}");
                    assert_eq!(count(&source, &layout, opening, &Blocks, &|| true), Some(set.sheets.len()));
                }
            }
        }
    }

    #[test]
    fn marks_of_footnotes_are_small_and_stay_with_their_word() {
        let text = samples::text("reader.footnote").repeat(12);
        let source = Source { text: text.trim_end().into(), ..Default::default() };
        let set = all(&source, &layout(333., 594., 1), 0.);
        let small: usize = set.runs.iter().filter(|r| r.tone == Tone::Quiet).map(|r| r.glyphs.len()).sum();
        assert_eq!(small, 12 * 4);
        for row in &set.rows {
            assert_ne!(set.chars[row.chars.start as usize], '[');
        }
    }

    #[test]
    fn stopping_stops() {
        assert!(super::set(&story(20), 0, &layout(500., 594., 2), 0., &Blocks, &|| false).is_none());
    }
}
