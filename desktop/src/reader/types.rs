//! What the reader gives to the screen, and what it wants from it and from the library.
use super::{
    count::Read,
    paint::Page,
    set::{DropCap, Layout},
    source::Store,
};
use crate::{
    book::{Chapter, Heading, Mark, Place},
    ui::{curve, fonts::bold_of},
};
use gpui::{App, Hsla, SharedString, transparent_black};
use orbit_core::books::TocEntry;
use std::{ops::Range, rc::Rc, sync::Arc};

/// How the screen wants the pages. Lengths are design units, as everywhere.
#[derive(Clone)]
pub struct PageStyle {
    pub family: SharedString,
    pub weight: f32,
    /// Of words that stand out: a heavier cut that the family has.
    pub bold: f32,
    pub size: f32,
    /// From line to line.
    pub line: f32,
    /// Of the first line of a paragraph, 0 for none; and the room between paragraphs, in lines.
    pub indent: f32,
    pub space: f32,
    /// One straight edge on the right too; words may be cut at the end of a line.
    pub justify: bool,
    pub hyphens: bool,
    pub width: f32,
    pub height: f32,
    /// 1, or 2 pages side by side.
    pub columns: usize,
    /// Room kept free above the text on the first page of a chapter, for the title that the screen draws: then the title is
    /// left out of the text. With 0 the text shows its own title. A chapter that is only a picture gets no such room.
    pub opening: Rc<dyn Fn(usize) -> f32>,
    pub drop_cap: Option<DropCap>,
    pub ink: Hsla,
    /// Marks of footnotes, signs between scenes.
    pub quiet: Hsla,
    pub drop_ink: Hsla,
    /// Laid over the pictures of the book, so that a white one does not strike the eye at night. Clear for none.
    pub veil: Hsla,
    /// Seconds that a page takes to turn, 0 for no movement.
    pub turn: f32,
}

impl PageStyle {
    /// A page of this many letters and lines; everything else as in an ordinary book.
    pub fn new(family: impl Into<SharedString>, size: f32, line: f32, width: f32, height: f32, ink: Hsla) -> Self {
        let family = family.into();
        Self {
            bold: bold_of(&family),
            family,
            weight: 400.,
            size,
            line,
            indent: size * 1.45,
            space: 0.,
            justify: true,
            hyphens: true,
            width,
            height,
            columns: 2,
            opening: Rc::new(|_| 0.),
            drop_cap: None,
            ink,
            quiet: ink.opacity(0.62),
            drop_ink: ink,
            veil: transparent_black(),
            turn: 0.36,
        }
    }

    pub(super) fn layout(&self) -> Layout {
        Layout {
            family: self.family.clone(),
            weight: self.weight,
            bold: self.bold,
            size: self.size,
            line: self.line.max(self.size),
            indent: self.indent,
            space: self.space,
            justify: self.justify,
            hyphens: self.hyphens,
            width: self.width,
            height: self.height,
            columns: self.columns.clamp(1, 2),
            drop_cap: self.drop_cap.clone(),
        }
    }
}

/// What the library gives for a book that is opened.
pub struct Opened {
    /// Tells books apart between starts of the program.
    pub id: String,
    pub chapters: Rc<[Chapter]>,
    pub toc: Arc<[TocEntry]>,
    pub place: Place,
    pub store: Arc<dyn Store>,
}

/// What the reader asks the library and tells it. Called while the reader is being updated: an answer must not touch it. The
/// program has it in `link.rs`, the tests their own.
pub trait Link: 'static {
    /// `None` for a book that has no text here.
    fn open(&self, book: usize, cx: &App) -> Option<Opened>;
    fn marks(&self, book: usize, cx: &App) -> Rc<[Mark]>;
    /// Words a minute, as measured for this reader and book.
    fn speed(&self, book: usize, cx: &App) -> u32;
    /// The reader is somewhere else in the book; behind the last character when it was read to its end.
    fn moved(&self, book: usize, place: Place, cx: &mut App);
    /// Somebody has said that the page he sees is where he is, and not the one that another device knows of.
    fn meant(&self, _book: usize, _cx: &mut App) {}
    /// Somebody has gone away from this page, to look something up: the library keeps it, for the time when this reader has another book and
    /// for the next start. None: he is back, or he reads on where he is.
    fn left(&self, _book: usize, _from: Option<Place>, _cx: &mut App) {}
    /// A bookmark is set, with the first words of the text there, or taken away.
    fn mark(&self, book: usize, place: Place, on: bool, words: SharedString, cx: &mut App);
    /// Seconds in front of the pages, told every quarter of a minute and with every page; words when the reader goes on.
    fn count(&self, book: usize, read: Read, cx: &mut App);
    /// Another speed was chosen for the automatic reading: `Reader::new` wants it back at the next start.
    fn chose(&self, _speed: u32, _cx: &mut App) {}
}

/// The size of the pages, in design units, and how many stand beside each other.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageSize {
    pub width: f32,
    pub height: f32,
    pub columns: usize,
}

/// Pages that are seen together.
#[derive(Clone)]
pub struct Spread {
    pub chapter: usize,
    /// Its title: "Chapter 12" and the name.
    pub heading: Heading,
    /// The line of the contents that is read on the last of the pages: another one where a file holds several chapters.
    pub head: Heading,
    /// One or two; the right one is missing where a chapter ends on the left.
    pub pages: Vec<Rc<Page>>,
    /// Their numbers in the book, from 1.
    pub numbers: Vec<usize>,
}

impl Spread {
    /// Characters of the chapter.
    pub fn chars(&self) -> Range<usize> {
        self.pages.first().map_or(0, |p| p.chars().start)..self.pages.last().map_or(0, |p| p.chars().end)
    }

    /// Room for the title above the first page, 0 anywhere else: draw the title when this is not 0.
    pub fn opening(&self) -> f32 {
        self.pages.first().map_or(0., |p| p.opening())
    }
}

/// A page that is being turned. The screen draws the movement; when it is over, `turning` is `None`.
#[derive(Clone)]
pub struct Turning {
    pub from: Spread,
    pub to: Spread,
    pub forward: bool,
    /// How much of the time is over, 0 to 1, or how far the page was pulled.
    pub share: f32,
    /// By the hand, or on its way from there: the share is a place then, not a time, and needs no easing.
    pub pulled: bool,
}

impl Turning {
    /// How far the page is on its way, 0 to 1: it leaves softly and arrives softly, unless the hand has it.
    pub fn way(&self) -> f32 {
        if self.pulled { self.share } else { curve::both(self.share) }
    }
}

/// Where the reader is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Left {
    pub place: Place,
    /// Read part of the book and of the chapter, 0 to 1.
    pub share: f32,
    pub chapter_share: f32,
    /// First page that is seen, from 1, and all pages of the book.
    pub page: usize,
    pub pages: usize,
    /// False for the first second after another size of the text: the numbers are guessed until the book was set once.
    pub exact: bool,
    pub chapter_minutes: u32,
    pub book_minutes: u32,
    /// Which of the `sections` is read.
    pub section: usize,
}

/// Page numbers local to the current table-of-contents entry. Shares refer to the whole book.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Footer {
    pub first: usize,
    pub last: usize,
    pub total: usize,
    pub from: f32,
    pub to: f32,
    pub share: f32,
    pub chapter_minutes: u32,
    pub book_minutes: u32,
}

#[derive(Clone, Debug)]
pub struct Illustration {
    pub file: SharedString,
    pub place: Place,
}

/// A place in the book, for a finger that goes along it, a bookmark, a found word.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Peek {
    pub place: Place,
    /// Title of the chapter.
    pub heading: Heading,
    pub page: usize,
    pub share: f32,
}

/// A line in the contents: a chapter, the name of a part over some of them, a chapter inside of a file that holds many.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    /// Where it begins.
    pub place: Place,
    pub heading: Heading,
    pub words: usize,
    pub minutes: u32,
    /// Number of its first page.
    pub page: usize,
    /// Part of the book before it, 0 to 1.
    pub share: f32,
    /// Read part of it, 0 to 1.
    pub read: f32,
    pub marks: usize,
    /// How deep it lies, whether it only stands over the lines behind it, and how many large parts have begun up to here.
    pub level: u8,
    pub over: bool,
    pub part: usize,
}

/// The book was read to its end, or somebody wants to turn on there once more.
pub struct Finished;

/// The light of the automatic reading waits, because no hand has touched anything for a long time.
pub struct Rests;
