//! Typefaces by what they are for. A screen never names a font file: it says `Face::Narrow` and gives sizes and line
//! heights as they stand in the sketch. The files of `fonts/` are carried inside the program and used from memory;
//! where one is missing, a font of Windows stands in, scaled to the same height of capitals and moved to the same
//! baseline, so no number of a screen has to change when the real file comes.
use super::{
    px,
    text::{Language, carried_fonts, language},
};
use crate::book::letters::may_part;
use gpui::*;
use resvg::usvg::{self, fontdb};
use std::{
    borrow::Cow,
    cell::{Cell, RefCell},
    collections::{BTreeMap, HashMap},
    path::PathBuf,
    sync::{Arc, Mutex, OnceLock},
};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Face {
    /// A soft face without serifs for the page of a book: Ysabeau Office 400, 500, 600.
    Soft,
    /// Names of books and chapters, and the usual page of a book: Spectral 300, 400, 500, 400 italic.
    Serif,
    /// Small words of the interface: Sofia Sans 500, 600, 700, 800.
    Sans,
    /// Big figures and headings, spines: Sofia Sans Extra Condensed Black.
    Narrow,
    /// Spines: Unbounded Bold.
    Wide,
    /// Spines and drawn covers: Yeseva One.
    Contrast,
    /// Another page of a book: Literata 400, 600, 400 italic.
    Book,
}

struct Kind {
    /// The family as it is called inside its files.
    wanted: &'static str,
    /// Another name of the same length to give it in memory. DirectWrite takes words like "Condensed" out of the name
    /// of a family and calls them a width, and gpui only ever asks for the normal width: it would not be found.
    alias: Option<&'static str>,
    /// The only weight that there is, when there is only one.
    weight: Option<u16>,
    /// What is asked for words that stand out in a text. Of Spectral nothing heavier than 500 is carried: DirectWrite strengthens that,
    /// and it does the same with an italic that has no bold cut.
    bold: u16,
    /// Height of capitals, and how far the baseline lies under the middle of a line (half of ascent minus
    /// descent), both for a size of 1.
    cap: f32,
    middle: f32,
    /// The stand-in: family, its only weight, files in the font folder of Windows for the pictures drawn by resvg.
    instead: &'static str,
    instead_weight: Option<u16>,
    files: &'static [&'static str],
}

const ALL: [Face; 7] = [Face::Soft, Face::Serif, Face::Sans, Face::Narrow, Face::Wide, Face::Contrast, Face::Book];

const KINDS: [Kind; 7] = [
    Kind {
        wanted: "Ysabeau Office",
        alias: None,
        weight: None,
        bold: 600,
        cap: 0.658,
        middle: 0.3825,
        instead: "Candara",
        instead_weight: None,
        files: &["Candara.ttf", "Candarab.ttf"],
    },
    Kind {
        wanted: "Spectral",
        alias: None,
        weight: None,
        bold: 700,
        cap: 0.66,
        middle: 0.298,
        instead: "Sitka Subheading",
        instead_weight: None,
        files: &["SitkaVF.ttf"],
    },
    Kind {
        wanted: "Sofia Sans",
        alias: None,
        weight: None,
        bold: 700,
        cap: 0.655,
        middle: 0.3,
        instead: "Bahnschrift",
        instead_weight: None,
        files: &["bahnschrift.ttf"],
    },
    Kind {
        wanted: "Sofia Sans Extra Condensed",
        alias: Some("Sofia Sans Orbit Headlines"),
        weight: Some(900),
        bold: 900,
        cap: 0.655,
        middle: 0.3,
        instead: "Impact",
        instead_weight: Some(400),
        files: &["impact.ttf"],
    },
    // DirectWrite knows Arial Black only as Arial with the weight 900.
    Kind {
        wanted: "Unbounded",
        alias: None,
        weight: Some(700),
        bold: 700,
        cap: 0.75,
        middle: 0.375,
        instead: "Arial",
        instead_weight: Some(900),
        files: &["ariblk.ttf"],
    },
    Kind {
        wanted: "Yeseva One",
        alias: None,
        weight: Some(400),
        bold: 400,
        cap: 0.7,
        middle: 0.3375,
        instead: "Georgia",
        instead_weight: Some(700),
        files: &["georgiab.ttf"],
    },
    Kind {
        wanted: "Literata",
        alias: None,
        weight: None,
        bold: 600,
        cap: 0.7,
        middle: 0.4345,
        instead: "Sitka Text",
        instead_weight: None,
        files: &["SitkaVF.ttf"],
    },
];

/// What was found for a face.
#[derive(Clone)]
struct Own {
    family: SharedString,
    weight: Option<u16>,
    /// Size to ask of this font for a size of 1 in the sketch, and how much its letters have to go up then.
    scale: f32,
    raise: f32,
    real: bool,
}

struct Fonts {
    own: Vec<Own>,
    svg: Arc<usvg::Options<'static>>,
}

static FONTS: OnceLock<Fonts> = OnceLock::new();

thread_local! {
    static GREY: Cell<bool> = const { Cell::new(false) };
}

/// How letters are drawn that are not large: with the coloured edges of ClearType, or without them for a film, which is shown at other
/// sizes and on other screens.
pub fn usual_edges() -> TextRenderingMode {
    if GREY.get() { TextRenderingMode::Grayscale } else { TextRenderingMode::PlatformDefault }
}

pub fn set_grey(on: bool, cx: &mut App) {
    GREY.set(on);
    cx.set_text_rendering_mode(usual_edges());
}

/// Over this size letters are drawn without the coloured edges of ClearType: pale on dark they show. Chrome, with which
/// the sketches were made, has the same limit.
const CLEARTYPE_MAX: f32 = 48.;

/// Gives the carried fonts to the text system and chooses stand-ins; once, before the first window.
/// `plain`: as if no file were there.
pub fn load(plain: bool, cx: &App) {
    let carried: Vec<Cow<'static, [u8]>> =
        if plain { Vec::new() } else { carried_fonts().iter().map(|(_, bytes)| russian(named(bytes))).collect() };
    let system = cx.text_system();
    let mut options = usvg::Options::default();
    let database = options.fontdb_mut();
    carried.iter().for_each(|bytes| database.load_font_data(bytes.to_vec()));
    if let Err(error) = system.add_fonts(carried) {
        eprintln!("fonts: {error}");
    }
    let there = |database: &fontdb::Database, family: &str| database.faces().any(|face| face.families.iter().any(|f| f.0 == family));
    let windows = font_folder();
    let mut own = Vec::new();
    for kind in &KINDS {
        let name = kind.alias.unwrap_or(kind.wanted);
        let real = there(database, name);
        let (family, weight) = if real { (name, kind.weight) } else { (kind.instead, kind.instead_weight) };
        if !real {
            for file in kind.files {
                match std::fs::read(windows.join(file)) {
                    Ok(bytes) => database.load_font_data(bytes),
                    Err(error) => eprintln!("font {file}: {error}"),
                }
            }
        }
        let id = system.resolve_font(&Font { weight: FontWeight(weight.unwrap_or(400) as f32), ..font(family) });
        let at = |value: Pixels| f32::from(value) / 1000.;
        let size = gpui::px(1000.);
        let (cap, up, down) = (at(system.cap_height(id, size)), at(system.ascent(id, size)), at(system.descent(id, size)).abs());
        let scale = if real || cap <= 0. { 1. } else { kind.cap / cap };
        own.push(Own { family: family.into(), weight, scale, raise: (up - down) / 2. * scale - kind.middle, real });
    }
    let _ = FONTS.set(Fonts { own, svg: Arc::new(options) });
}

/// The bytes of a font file with the alias of its family, if it needs one.
fn named(bytes: &'static [u8]) -> Cow<'static, [u8]> {
    let wide = |name: &str| name.encode_utf16().flat_map(u16::to_be_bytes).collect::<Vec<u8>>();
    for (wanted, alias) in KINDS.iter().filter_map(|kind| Some((kind.wanted, kind.alias?))) {
        let (from, to) = (wide(wanted), wide(alias));
        let mut at = 0;
        let mut out = Cow::Borrowed(bytes);
        while let Some(i) = bytes[at..].windows(from.len()).position(|window| window == from) {
            out.to_mut()[at + i..at + i + from.len()].copy_from_slice(&to);
            at += i + from.len();
        }
        if matches!(out, Cow::Owned(_)) {
            return out;
        }
    }
    Cow::Borrowed(bytes)
}

/// Sofia Sans draws Cyrillic letters in their Bulgarian shapes, unless the text is said to be Russian. resvg cannot say it, and gpui
/// says the language of Windows. So the Russian shapes become the usual ones: in the table of substitutions (GSUB) the rules for
/// Russian take the place of those for a language that nobody named.
fn russian(mut bytes: Cow<'static, [u8]>) -> Cow<'static, [u8]> {
    if let Some((at, rules)) = russian_rules(&bytes) {
        bytes.to_mut()[at..at + 2].copy_from_slice(&rules);
    }
    bytes
}

/// Where the Cyrillic script says which rules are the usual ones, and what stands there for Russian.
fn russian_rules(font: &[u8]) -> Option<(usize, [u8; 2])> {
    let number = |at: usize| Some(usize::from(u16::from_be_bytes(font.get(at..at + 2)?.try_into().ok()?)));
    let find = |from: usize, count: usize, step: usize, tag: &[u8]| {
        (0..count).map(|i| from + i * step).find(|&at| font.get(at..at + 4) == Some(tag))
    };
    let table = find(12, number(4)?, 16, b"GSUB")?;
    let table = u32::from_be_bytes(font.get(table + 8..table + 12)?.try_into().ok()?) as usize;
    let scripts = table + number(table + 4)?;
    let script = scripts + number(find(scripts + 2, number(scripts)?, 6, b"cyrl")? + 4)?;
    let language = find(script + 4, number(script + 2)?, 6, b"RUS ")?;
    Some((script, font.get(language + 4..language + 6)?.try_into().ok()?))
}

/// Everything resvg needs to draw words of these faces into a picture (turned titles of spines). In the SVG a face is
/// `face.svg(weight)`, sizes are multiplied by `face.scale()`.
pub fn svg_options() -> Arc<usvg::Options<'static>> {
    FONTS.get().map(|fonts| fonts.svg.clone()).unwrap_or_default()
}

/// Fonts of Windows for letters that the carried faces do not have, and which letters these are. A file is read when the first title needs it.
const OTHERS: [(&str, &[(char, char)]); 7] = [
    // Armenian, Hebrew, Arabic.
    ("arialbd.ttf", &[('\u{530}', '\u{8ff}'), ('\u{fb13}', '\u{fdff}'), ('\u{fe70}', '\u{fefc}')]),
    ("Nirmala.ttc", &[('\u{900}', '\u{dff}')]),
    ("LeelaUIb.ttf", &[('\u{e00}', '\u{eff}'), ('\u{1780}', '\u{17ff}')]),
    ("malgunbd.ttf", &[('\u{1100}', '\u{11ff}'), ('\u{3130}', '\u{318f}'), ('\u{ac00}', '\u{d7af}')]),
    // Japanese: only a text with its own letters is one, the others are taken for Chinese.
    ("YuGothB.ttc", &[('\u{3040}', '\u{30ff}'), ('\u{31f0}', '\u{31ff}'), ('\u{ff66}', '\u{ff9f}')]),
    (
        "msyhbd.ttc",
        &[
            ('\u{2e80}', '\u{303f}'),
            ('\u{3400}', '\u{9fff}'),
            ('\u{f900}', '\u{faff}'),
            ('\u{ff00}', '\u{ff65}'),
            ('\u{20000}', '\u{2fa1f}'),
        ],
    ),
    ("segoeuib.ttf", &[('\u{f00}', '\u{10ff}'), ('\u{1200}', '\u{177f}'), ('\u{1800}', '\u{1c7f}'), ('\u{2190}', '\u{2bff}')]),
];

/// `svg_options` for these words, whatever script they are written in.
pub fn svg_options_for(words: &str) -> Arc<usvg::Options<'static>> {
    static KNOWN: Mutex<BTreeMap<u8, Arc<usvg::Options<'static>>>> = Mutex::new(BTreeMap::new());
    let needs = |ranges: &[(char, char)]| words.chars().any(|c| ranges.iter().any(|(first, last)| (first..=last).contains(&&c)));
    // The first of two fonts that have a letter is taken: Japanese stands before Chinese.
    let files = OTHERS.iter().enumerate().filter(|(_, (_, ranges))| needs(ranges)).map(|(n, _)| 1 << n).sum::<u8>();
    let usual = svg_options();
    if files == 0 {
        return usual;
    }
    let mut known = KNOWN.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let made = known.entry(files).or_insert_with(|| {
        let mut database = fontdb::Database::clone(&usual.fontdb);
        for (file, _) in OTHERS.iter().enumerate().filter(|(n, _)| files >> n & 1 == 1).map(|(_, other)| other) {
            match std::fs::read(font_folder().join(file)) {
                Ok(bytes) => database.load_font_data(bytes),
                Err(error) => eprintln!("font {file}: {error}"),
            }
        }
        Arc::new(usvg::Options { fontdb: Arc::new(database), ..usvg::Options::default() })
    });
    made.clone()
}

fn font_folder() -> PathBuf {
    PathBuf::from(std::env::var_os("WINDIR").unwrap_or_else(|| "C:/Windows".into())).join("Fonts")
}

/// Where the letters come from that no carried face has while the program speaks Chinese. Windows would find some by itself, but by the region that
/// is set there: beside a Russian one they may have the shapes of Japan.
fn fallbacks() -> Option<FontFallbacks> {
    thread_local! {
        static CHINESE: FontFallbacks = FontFallbacks::from_fonts(vec!["Microsoft YaHei UI".to_owned(), "Microsoft YaHei".to_owned()]);
    }
    (language() == Language::Zh).then(|| CHINESE.with(Clone::clone))
}

/// The weight of words that stand out in a text of this family. A family of Windows is asked for its bold cut, and draws one itself when it
/// has none.
pub fn bold_of(family: &str) -> f32 {
    KINDS.iter().find(|kind| kind.wanted == family).map_or(700., |kind| f32::from(kind.bold))
}

/// Lining figures: some faces have old-style ones by default.
pub fn lining() -> FontFeatures {
    FontFeatures(Arc::new(vec![("lnum".into(), 1)]))
}

thread_local! {
    /// Advances for a size of 1 in the sketch.
    static ADVANCES: RefCell<HashMap<(Face, u16, char), f32>> = RefCell::default();
    /// The same for the air before a letter.
    static AIRS: RefCell<HashMap<(Face, u16, char), f32>> = RefCell::default();
}

/// Another language may take the letters of another font.
pub fn forget_widths() {
    ADVANCES.with_borrow_mut(HashMap::clear);
    AIRS.with_borrow_mut(HashMap::clear);
}

impl Face {
    fn index(self) -> usize {
        ALL.iter().position(|face| *face == self).unwrap_or(0)
    }

    fn own(self) -> Own {
        let kind = &KINDS[self.index()];
        let missing = || Own { family: kind.wanted.into(), weight: kind.weight, scale: 1., raise: 0., real: false };
        FONTS.get().map_or_else(missing, |fonts| fonts.own[self.index()].clone())
    }

    /// The font to ask of gpui. Faces with one weight take that one, whatever is asked.
    pub fn font(self, weight: f32) -> Font {
        let own = self.own();
        let weight = FontWeight(own.weight.map_or(weight, f32::from));
        Font { weight, features: lining(), fallbacks: fallbacks(), ..font(own.family) }
    }

    pub fn family(self) -> SharedString {
        self.own().family
    }

    /// Size to ask of the font in use for a size of 1 in the sketch; 1 for the real one.
    pub fn scale(self) -> f32 {
        self.own().scale
    }

    /// How much letters of size 1 have to go up to stand on the baseline of the sketch.
    pub fn raise(self) -> f32 {
        self.own().raise
    }

    /// Height of capitals for a size of 1 in the sketch.
    pub fn cap(self) -> f32 {
        KINDS[self.index()].cap
    }

    /// Attributes for a `text` of an SVG.
    pub fn svg(self, weight: u16) -> String {
        let own = self.own();
        format!(r#"font-family="{}" font-weight="{}""#, own.family, own.weight.unwrap_or(weight))
    }

    /// Width of words at a size of 1, without kerning. For choosing sizes before anything is drawn; works for a line
    /// of any length without shaping it.
    pub fn width(self, weight: f32, text: &str, cx: &App) -> f32 {
        ADVANCES.with_borrow_mut(|known| {
            let mut id = None;
            let mut one = |c: char| {
                *known.entry((self, weight as u16, c)).or_insert_with(|| {
                    let system = cx.text_system();
                    let id = *id.get_or_insert_with(|| system.resolve_font(&self.font(weight)));
                    // As it is set, not as it stands in the file: a letter may have another shape in Russian.
                    let set = f32::from(system.layout_width(id, gpui::px(1000.), c));
                    let width =
                        if set > 0. { Some(set) } else { system.advance(id, gpui::px(1000.), c).ok().map(|size| size.width.into()) };
                    width.map_or(0.6, |width: f32| width / 1000. * self.scale())
                })
            };
            text.chars().map(&mut one).sum()
        })
    }

    /// The air before the first letter of a word at a size of 1. In large type it is seen: moved back by it, a title begins where the small
    /// words under it do.
    pub fn air(self, weight: f32, text: &str, cx: &App) -> f32 {
        let Some(first) = text.trim_start().chars().next() else { return 0. };
        AIRS.with_borrow_mut(|known| {
            *known.entry((self, weight as u16, first)).or_insert_with(|| {
                let system = cx.text_system();
                let bounds = system.typographic_bounds(system.resolve_font(&self.font(weight)), gpui::px(1000.), first);
                bounds.map_or(0., |bounds| f32::from(bounds.origin.x) / 1000. * self.scale())
            })
        })
    }

    /// Breaks a title into lines at the first step (size, line height, allowed lines) at which no word has to be cut. When there is none the
    /// last step takes what has room: a long word is cut, and what is too much ends with dots. No line is wider than the width, and there are
    /// never more of them than the step allows. Steps go from the largest to the smallest. Draw the lines one by one: gpui, when it
    /// breaks a line that is nearly full, begins the next one with the space.
    pub fn fit(self, weight: f32, text: &str, width: f32, steps: &[(f32, f32, usize)], cx: &App) -> Fitted {
        // A little less than the width: kerning and rounding may take it.
        fitted(text, width * 0.99, steps, &|word| self.width(weight, word, cx))
    }
}

/// A title in the largest type that has room.
#[derive(Clone, Debug, PartialEq)]
pub struct Fitted {
    pub size: f32,
    pub line: f32,
    pub lines: Vec<SharedString>,
}

impl Fitted {
    /// The title as an element, the lines under each other.
    pub fn show(&self, face: Face, weight: f32) -> Div {
        self.lines(face, weight, |_| 0.)
    }

    /// The same over other words: every line begins exactly where they do, without the air before its first letter.
    pub fn flush(&self, face: Face, weight: f32, cx: &App) -> Div {
        self.lines(face, weight, |line| -face.air(weight, line, cx) * self.size)
    }

    fn lines(&self, face: Face, weight: f32, from: impl Fn(&str) -> f32) -> Div {
        soft_edges(
            self.size,
            div()
                .typeface(face, weight, self.size, self.line)
                .whitespace_nowrap()
                .children(self.lines.iter().map(|line| div().ml(px(from(line))).child(line.clone()))),
        )
    }
}

/// A piece of a title that stays in one line.
#[derive(Clone, Debug, PartialEq)]
struct Word {
    text: String,
    /// A space stands before it, unless it begins a line. Chinese and Japanese have none.
    apart: bool,
}

/// Words of a title; a preposition or another short word goes with the next one, no line shall end with it. A script without spaces is cut
/// behind every sign where a line may end.
fn together(text: &str) -> Vec<Word> {
    let mut words: Vec<Word> = Vec::new();
    let mut short = false;
    for word in text.split_whitespace() {
        let mut from = 0;
        let ends = word.char_indices().zip(word.chars().skip(1)).filter(|((_, before), after)| {
            (is_written_close(*before) || is_written_close(*after)) && may_part(*before, *after)
        });
        let ends: Vec<usize> = ends.map(|((at, before), _)| at + before.len_utf8()).chain([word.len()]).collect();
        let pieces = ends.len();
        for end in ends {
            let piece = &word[std::mem::replace(&mut from, end)..end];
            match words.last_mut() {
                Some(last) if short => last.text = format!("{} {piece}", last.text),
                _ => words.push(Word { text: piece.to_owned(), apart: pieces == 1 || piece.len() == end }),
            }
            short = false;
        }
        short = pieces == 1 && word.chars().count() <= 2 && !word.chars().any(is_written_close);
    }
    words
}

/// Letters of the scripts that put no spaces between words: Chinese and Japanese, with their signs.
fn is_written_close(c: char) -> bool {
    matches!(c, '\u{2e80}'..='\u{9fff}' | '\u{f900}'..='\u{faff}' | '\u{ff00}'..='\u{ffef}' | '\u{20000}'..='\u{2fa1f}')
}

/// More characters of a title are never looked at: some files have half of their description in it.
const LONGEST: usize = 400;

/// `Face::fit` for letters of any width.
fn fitted(text: &str, width: f32, steps: &[(f32, f32, usize)], wide: &dyn Fn(&str) -> f32) -> Fitted {
    let short: String = text.chars().take(LONGEST).collect();
    let (space, mut words) = (wide(" "), together(&short));
    let measured = |words: &[Word]| words.iter().map(|word| (wide(&word.text), if word.apart { space } else { 0. })).collect::<Vec<_>>();
    let mut widths = measured(&words);
    let step = steps.iter().find(|&&(size, _, most)| {
        let (ends, whole) = lines_of(&widths, width / size);
        whole && ends.len() <= most
    });
    let &(size, line, most) = step.or(steps.last()).unwrap_or(&(16., 20., 1));
    let room = width / size;
    if step.is_none() {
        let cut = |(word, &(own, _)): (&Word, &(f32, f32))| {
            let pieces = if own <= room { vec![word.text.clone()] } else { pieces(&word.text, room, wide) };
            pieces.into_iter().map(|text| Word { text, apart: word.apart }).collect::<Vec<_>>()
        };
        words = words.iter().zip(&widths).flat_map(cut).collect();
        widths = measured(&words);
    }
    let mut from = 0;
    let line_of = |words: &[Word]| {
        let join = |line: String, word: &Word| if line.is_empty() || !word.apart { line + &word.text } else { line + " " + &word.text };
        words.iter().fold(String::new(), join)
    };
    let ends = lines_of(&widths, room).0;
    let mut lines: Vec<SharedString> = ends.into_iter().map(|to| line_of(&words[std::mem::replace(&mut from, to)..to]).into()).collect();
    if lines.len() > most.max(1) || short.len() < text.len() {
        lines.truncate(most.max(1));
        if let Some(last) = lines.last_mut() {
            *last = dotted(last, room, wide).into();
        }
    }
    Fitted { size, line, lines }
}

/// The beginning of a line with dots behind it, as much of it as has room.
fn dotted(line: &str, room: f32, wide: &dyn Fn(&str) -> f32) -> String {
    let dots = wide("\u{2026}");
    let (mut used, mut end) = (dots, 0);
    for (at, c) in line.char_indices() {
        used += wide(c.encode_utf8(&mut [0; 4]));
        if used > room {
            break;
        }
        end = at + c.len_utf8();
    }
    // Rather a word less than a piece of one.
    let whole = if end < line.len() { line[..end].rfind(' ').filter(|&at| at * 3 > end * 2).unwrap_or(end) } else { end };
    line[..whole].trim_end_matches([' ', ',', '.', ':', ';', '-', '\u{2013}', '\u{2014}']).to_owned() + "\u{2026}"
}

/// Cuts a word that is wider than a line: behind a sign that divides it, as names of files have them, otherwise behind the last letter that has
/// room. Languages without spaces are cut anywhere, but their stops do not begin a line.
fn pieces(word: &str, room: f32, wide: &dyn Fn(&str) -> f32) -> Vec<String> {
    let chars: Vec<char> = word.chars().collect();
    let widths: Vec<f32> = chars.iter().map(|c| wide(c.encode_utf8(&mut [0; 4]))).collect();
    let mut out = Vec::new();
    let mut from = 0;
    while from < chars.len() {
        let mut used = 0.;
        let fits = widths[from..]
            .iter()
            .take_while(|own| {
                used += **own;
                used <= room
            })
            .count()
            .max(1);
        let mut to = from + fits;
        if to < chars.len() {
            let divides = |n: &usize| matches!(chars[n - 1], '_' | '-' | '.' | '/' | ',' | ' ');
            to = (from + 1 + fits / 3..=to).rev().find(divides).unwrap_or(to);
            while to > from + 1 && !may_part(chars[to - 1], chars[to]) {
                to -= 1;
            }
        }
        out.push(chars[from..to].iter().collect::<String>().trim().to_owned());
        from = to;
    }
    out.retain(|piece| !piece.is_empty());
    out
}

/// Where lines end that are filled with words, each with its width and that of the space before it, and whether every word has room in a line.
fn lines_of(words: &[(f32, f32)], width: f32) -> (Vec<usize>, bool) {
    let (mut ends, mut used) = (Vec::new(), 0.);
    for (i, &(word, space)) in words.iter().enumerate() {
        if used > 0. && used + space + word > width {
            ends.push(i);
            used = word;
        } else {
            used += word + if used > 0. { space } else { 0. };
        }
    }
    ends.push(words.len());
    (ends, words.iter().all(|&(word, _)| word <= width))
}

/// Words in one face, by the numbers of the sketch: `size` and `line` in design units.
pub fn words(face: Face, weight: f32, size: f32, line: f32, text: impl Into<SharedString>) -> Div {
    div().typeface(face, weight, size, line).child(text.into())
}

/// Sets a face on an element, for text that comes as children.
pub trait Typeface: Styled + ParentElement + Sized {
    fn typeface(self, face: Face, weight: f32, size: f32, line: f32) -> Self {
        let own = face.own();
        let raise = own.raise * size;
        let mut this = self
            .font_family(own.family.clone())
            .font_weight(FontWeight(own.weight.map_or(weight, f32::from)))
            .font_features(lining())
            .text_size(px(size * own.scale))
            .line_height(px(line));
        if let Some(fallbacks) = fallbacks() {
            this.text_style().font_fallbacks = Some(fallbacks);
        }
        if raise.abs() < 0.05 { this } else { this.relative().top(px(-raise)) }
    }
}

impl<T: Styled + ParentElement> Typeface for T {}

/// Around large pale words: without the coloured edges of ClearType. gpui has one mode for the whole program and reads
/// it while a letter is painted, so it changes just before the child and back after it.
pub fn soft_edges(size: f32, child: impl IntoElement) -> Div {
    let mode = |mode| canvas(|_, _, _| (), move |_, _, _, cx| cx.set_text_rendering_mode(mode)).absolute().size_0();
    let large = size * super::scale() > CLEARTYPE_MAX;
    div().children(large.then(|| mode(TextRenderingMode::Grayscale))).child(child).children(large.then(|| mode(usual_edges())))
}

/// Tells what was found for every face, and whether gpui really uses it: the same widths as in the file itself.
pub fn report(cx: &App) {
    for face in ALL {
        let own = face.own();
        let weights: &[f32] = if own.weight.is_some() { &[400.] } else { &[300., 400., 500., 600., 700., 800.] };
        let sample = "Orbit 0123";
        let widths: Vec<String> = weights.iter().map(|&w| format!("{w}: {:.3}", face.width(w, sample, cx) / own.scale)).collect();
        println!("{face:?}: {} real {} scale {:.3} raise {:.3} widths {}", own.family, own.real, own.scale, own.raise, widths.join(", "));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // gpui has a macro of the same name.
    use std::prelude::v1::test;

    #[test]
    fn words_into_lines() {
        let of = |words: &[f32], width: f32| lines_of(&words.iter().map(|&word| (word, 1.)).collect::<Vec<_>>(), width);
        assert_eq!(of(&[3., 3., 3.], 7.), (vec![2, 3], true));
        assert_eq!(of(&[3., 3., 3.], 11.), (vec![3], true));
        assert_eq!(of(&[3., 8., 3.], 7.), (vec![1, 2, 3], false));
        assert_eq!(of(&[], 7.), (vec![0], true));
        // Without spaces.
        assert_eq!(lines_of(&[(3., 0.); 3], 9.), (vec![3], true));
    }

    #[test]
    fn letters_that_the_faces_do_not_have_come_from_windows() {
        let faces = |words: &str| svg_options_for(words).fontdb.len();
        let usual = faces("Sea and \u{43c}\u{43e}\u{440}\u{435} \u{3c9}\u{2026} 1984");
        assert_eq!(usual, svg_options().fontdb.len());
        for words in ["\u{5d4}\u{5d9}\u{5dd}", "\u{628}\u{62d}\u{631}", "\u{5317}\u{306e}\u{706f}", "\u{6c89}\u{9ed8}", "\u{bc14}\u{b2e4}"]
        {
            assert!(faces(words) > usual, "{words}");
        }
    }

    #[test]
    fn a_title_never_leaves_its_place() {
        // Every letter is as wide as its size, a point half of that.
        let wide = |text: &str| text.chars().map(|c| if c == '.' { 0.5 } else { 1. }).sum::<f32>();
        let fit = |text: &str, steps: &[(f32, f32, usize)]| {
            let found = fitted(text, 100., steps, &wide);
            let most = steps.iter().find(|step| step.0 == found.size).unwrap().2;
            assert!(found.lines.len() <= most && found.lines.iter().all(|line| wide(line) * found.size <= 100.), "{text}: {found:?}");
            (found.size, found.lines.iter().map(|line| line.to_string()).collect::<Vec<_>>())
        };
        let steps = [(20., 22., 1), (10., 12., 3)];
        assert_eq!(fit("Sea", &steps), (20., vec!["Sea".to_owned()]));
        assert_eq!(fit("The quiet sea", &steps), (10., vec!["The quiet".to_owned(), "sea".to_owned()]));
        // One word: it is cut where somebody has written a sign for a space, or anywhere.
        assert_eq!(fit("Tolstoj_Vojna_i_mir", &steps).1, ["Tolstoj_", "Vojna_i_", "mir"]);
        assert_eq!(fit("Donaudampfschifffahrt", &steps).1, ["Donaudampf", "schifffahr", "t"]);
        assert_eq!(
            fit("\u{5317}\u{306e}\u{706f}\u{53f0}\u{3068}\u{96ea}\u{306e}\u{624b}\u{7d19}\u{7d19}\u{3002}\u{5317}", &steps)
                .1
                .concat()
                .chars()
                .count(),
            12
        );
        // Without end.
        let endless = fit(&"words without end ".repeat(40), &steps);
        assert!(endless.1.len() == 3 && endless.1[2].ends_with('\u{2026}'), "{endless:?}");
        let letters = fit(&"x".repeat(60), &steps).1;
        assert_eq!((letters.len(), letters[2].as_str()), (3, "xxxxxxxxx\u{2026}"));
        assert_eq!((fit("", &steps).1, fit("One_", &[(50., 50., 1)]).1), (vec![String::new()], vec!["O\u{2026}".to_owned()]));
    }

    #[test]
    fn short_words_do_not_end_a_line() {
        let of = |text: &str| together(text).into_iter().map(|word| word.text).collect::<Vec<_>>();
        assert_eq!(of("The key to a door is lost"), ["The", "key", "to a door", "is lost"]);
        assert_eq!(of(" on "), ["on"]);
        assert!(together("").is_empty());
    }

    /// A Chinese title has one line in the largest type when it has room there, and two when it has not; no line begins with a stop.
    #[test]
    fn a_title_without_spaces_is_broken_between_its_signs() {
        let wide = |text: &str| text.chars().count() as f32;
        let fit = |text: &str, steps: &[(f32, f32, usize)]| {
            let found = fitted(text, 100., steps, &wide);
            (found.size, found.lines.iter().map(|line| line.to_string()).collect::<Vec<_>>())
        };
        let steps = [(20., 22., 1), (10., 12., 3)];
        let (short, long) = ("\u{5317}\u{65b9}\u{706f}\u{5854}", "\u{5317}\u{65b9}\u{706f}\u{5854}\u{548c}\u{5927}\u{6d77}\u{7684}\u{6545}\u{4e8b}\u{3002}\u{4e00}");
        assert_eq!(fit(short, &steps), (20., vec![short.to_owned()]));
        let (size, lines) = fit(long, &steps);
        assert_eq!((size, lines.concat(), lines.len()), (10., long.to_owned(), 2));
        assert!(!lines[1].starts_with('\u{3002}'), "{lines:?}");
        // Latin words among them keep their spaces.
        assert_eq!(fit("Orbit Reader \u{4e66}\u{67b6}", &[(5., 6., 1)]).1, ["Orbit Reader \u{4e66}\u{67b6}"]);
    }

    #[test]
    fn every_face_has_its_kind() {
        assert_eq!(ALL.len(), KINDS.len());
        assert_eq!(KINDS[Face::Narrow.index()].weight, Some(900));
        assert!(KINDS.iter().all(|kind| kind.alias.is_none_or(|alias| alias.len() == kind.wanted.len())));
        assert_eq!(Face::Book.family(), "Literata");
        assert!(Face::Wide.svg(400).contains("700"));
    }

    #[test]
    fn russian_letters_are_the_usual_ones() {
        let sofia = carried_fonts().iter().filter(|(name, _)| name.starts_with("SofiaSans"));
        let changed = sofia.map(|(_, bytes)| (russian_rules(bytes).unwrap(), bytes)).collect::<Vec<_>>();
        assert!(changed.len() >= 5);
        for ((at, rules), bytes) in changed {
            assert_ne!(bytes[at..at + 2], rules);
            assert_eq!(russian(Cow::Borrowed(bytes))[at..at + 2], rules);
        }
        assert!(russian_rules(b"no font").is_none());
    }

    #[test]
    fn carried_files_are_the_wanted_families() {
        let mut database = fontdb::Database::new();
        carried_fonts().iter().for_each(|(_, bytes)| database.load_font_data(bytes.to_vec()));
        for face in database.faces() {
            let known = |family: &str| KINDS.iter().any(|kind| kind.wanted == family);
            assert!(face.families.iter().any(|f| known(&f.0)), "nobody uses {:?}", face.families);
        }
    }
}
