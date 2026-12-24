//! Letters into glyphs. A whole paragraph is shaped as one endless line: DirectWrite needs 0.2 ms for 1000 letters that
//! way, one word at a time it is ten times slower. Lines are cut out of it afterwards.
use super::accent::Accent;
use gpui::{Font, FontFeatures, FontId, FontStyle, FontWeight, Hsla, SharedString, TextRun, TextSystem, WindowTextSystem, px};
use std::{ops::Range, sync::Arc};

/// Which letters: the text itself, a heading, the small raised sign of a footnote.
#[derive(Clone, Debug, PartialEq)]
pub struct Face {
    pub family: SharedString,
    pub weight: f32,
    /// Of words that stand out.
    pub bold: f32,
    /// Figures as high as capitals, for titles. In a text the old ones with their ups and downs look better, where the font
    /// has them.
    pub lining: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glyph {
    pub id: u32,
    /// Left edge from the start of the paragraph. Letters are always one behind the other in the order of the text, also those that are
    /// written from the right: `bidi` turns them when a line is placed.
    pub x: f32,
    /// How far it stands under the line, for signs over and under other letters.
    pub y: f32,
    /// The character it stands for, counted from the start of the shaped text; the first of them for a ligature.
    pub at: u32,
    /// Index into `Shaped::fonts`: letters that the face does not have come from another one.
    pub font: u16,
    /// Has colours of its own.
    pub emoji: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Shaped {
    pub glyphs: Vec<Glyph>,
    /// Left edge of every character, and the end of the last one.
    pub edges: Vec<f32>,
    pub fonts: Vec<FontId>,
}

impl Shaped {
    /// Some of its characters as if they had been shaped alone.
    pub fn part(&self, chars: Range<usize>) -> Self {
        let (from, to, left) = (chars.start as u32, chars.end as u32, self.edges[chars.start]);
        let own = self.glyphs.iter().filter(|glyph| (from..to).contains(&glyph.at));
        Self {
            glyphs: own.map(|glyph| Glyph { x: glyph.x - left, at: glyph.at - from, ..*glyph }).collect(),
            edges: self.edges[chars.start..=chars.end].iter().map(|edge| edge - left).collect(),
            fonts: self.fonts.clone(),
        }
    }

    pub fn width(&self) -> f32 {
        self.edges.last().copied().unwrap_or(0.)
    }
}

/// In parts of the size.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Metrics {
    pub ascent: f32,
    pub descent: f32,
    pub cap: f32,
    pub x: f32,
}

pub trait Shaper {
    /// `cuts`: characters in italics or bold, one after the other.
    fn shape(&self, text: &[char], face: &Face, size: f32, cuts: &[(Range<usize>, Accent)]) -> Shaped;
    fn metrics(&self, face: &Face) -> Metrics;
    /// Free space left of the ink of a letter, in parts of the size.
    fn bearing(&self, letter: char, face: &Face) -> f32;
}

/// The text system of the program, usable from any thread: one of these is made for every job.
pub struct Gpui {
    system: WindowTextSystem,
    text: std::cell::RefCell<String>,
}

impl Gpui {
    pub fn new(system: Arc<TextSystem>) -> Self {
        Self { system: WindowTextSystem::new(system), text: Default::default() }
    }

    fn font(face: &Face, accent: Accent) -> Font {
        // DirectWrite leaves pairs like "To" and "TA" apart unless it is asked not to.
        let mut features = vec![("kern".into(), 1)];
        if face.lining {
            features.push(("lnum".into(), 1));
        }
        Font {
            family: face.family.clone(),
            features: FontFeatures(Arc::new(features)),
            fallbacks: None,
            weight: FontWeight(if accent.bold { face.bold } else { face.weight }),
            style: if accent.italic { FontStyle::Italic } else { FontStyle::Normal },
        }
    }
}

impl Shaper for Gpui {
    fn shape(&self, text: &[char], face: &Face, size: f32, cuts: &[(Range<usize>, Accent)]) -> Shaped {
        let mut line = self.text.borrow_mut();
        line.clear();
        let mut runs = Vec::with_capacity(cuts.len() * 2 + 1);
        let mut add = |chars: &[char], accent: Accent| {
            let before = line.len();
            line.extend(chars);
            if line.len() > before {
                runs.push(TextRun {
                    len: line.len() - before,
                    font: Self::font(face, accent),
                    color: Hsla::default(),
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                });
            }
        };
        let mut at = 0;
        for (chars, accent) in cuts {
            add(&text[at..chars.start], Accent::default());
            add(&text[chars.clone()], *accent);
            at = chars.end;
        }
        add(&text[at..], Accent::default());
        let layout = self.system.layout_line(line.as_str(), px(size), &runs, None);
        let mut out = Shaped { glyphs: Vec::with_capacity(text.len()), edges: Vec::with_capacity(text.len() + 1), fonts: Vec::new() };
        // Indices are bytes there and characters here. They grow with the glyphs, except in scripts written from the right.
        let (mut byte, mut char, mut turned) = (0, 0, false);
        for run in &layout.runs {
            let font = out.fonts.iter().position(|f| *f == run.font_id).unwrap_or_else(|| {
                out.fonts.push(run.font_id);
                out.fonts.len() - 1
            }) as u16;
            for glyph in run.glyphs.iter() {
                turned |= glyph.index < byte;
                while byte > glyph.index && char > 0 {
                    char -= 1;
                    byte -= text[char].len_utf8();
                }
                while byte < glyph.index && char < text.len() {
                    byte += text[char].len_utf8();
                    char += 1;
                }
                let (x, y) = (f32::from(glyph.position.x), f32::from(glyph.position.y));
                out.glyphs.push(Glyph { id: glyph.id.0, x, y, at: char as u32, font, emoji: glyph.is_emoji });
            }
        }
        let width = f32::from(layout.width);
        if turned {
            in_order(&mut out.glyphs, width, |at| text.get(at as usize).is_none_or(|c| is_nothing(*c)));
        }
        out.edges = edges_of(&out.glyphs, text.len(), width, |n| is_nothing(text[n]));
        out
    }

    fn metrics(&self, face: &Face) -> Metrics {
        let id = self.system.resolve_font(&Self::font(face, Accent::default()));
        let em = px(1000.);
        let part = |v: gpui::Pixels| f32::from(v) / 1000.;
        Metrics {
            ascent: part(self.system.ascent(id, em)),
            // Counted downwards here; the text system gives it with either sign.
            descent: part(self.system.descent(id, em)).abs(),
            cap: part(self.system.cap_height(id, em)),
            x: part(self.system.x_height(id, em)),
        }
    }

    fn bearing(&self, letter: char, face: &Face) -> f32 {
        let id = self.system.resolve_font(&Self::font(face, Accent::default()));
        self.system.typographic_bounds(id, px(1000.), letter).map_or(0., |b| f32::from(b.origin.x) / 1000.)
    }
}

/// Characters that take no room: marks for the direction of a text and for the joining of its letters.
fn is_nothing(c: char) -> bool {
    matches!(c, '\u{200b}'..='\u{200f}' | '\u{2060}' | '\u{feff}')
}

/// Lays glyphs one behind the other in the order of the text. They come as they are seen, those of a word written from the right with
/// its last letter first. `empty` tells of a character whether it takes no room.
fn in_order(glyphs: &mut [Glyph], width: f32, empty: impl Fn(u32) -> bool) {
    glyphs.sort_by_key(|glyph| glyph.at);
    // A letter with the signs on it is one thing. It is as wide as from its left edge to that of the next thing on its right.
    let ends: Vec<usize> = (1..=glyphs.len()).filter(|&n| glyphs.get(n).is_none_or(|next| next.at != glyphs[n - 1].at)).collect();
    let things = || ends.iter().scan(0, |from, &to| Some(std::mem::replace(from, to)..to));
    let lefts: Vec<f32> = things().map(|own| glyphs[own].iter().map(|glyph| glyph.x).fold(f32::INFINITY, f32::min)).collect();
    let starts: Vec<u32> = things().map(|own| glyphs[own.start].at).collect();
    let mut seen: Vec<usize> = (0..lefts.len()).collect();
    // At the same place what takes no room comes first, or it would get that of the letter.
    seen.sort_by_key(|&n| ((lefts[n] * 32.).round() as i64, !empty(starts[n])));
    let mut widths = vec![0.; lefts.len()];
    for (k, &n) in seen.iter().enumerate() {
        widths[n] = (seen.get(k + 1).map_or(width, |&next| lefts[next]) - lefts[n]).max(0.);
    }
    let mut x = 0.;
    for (n, own) in things().collect::<Vec<_>>().into_iter().enumerate() {
        glyphs[own].iter_mut().for_each(|glyph| glyph.x += x - lefts[n]);
        x += widths[n];
    }
}

/// Left edges of `count` characters. Those without a glyph of their own share the space of the ligature they are in, but for the `empty` ones,
/// which take no room.
fn edges_of(glyphs: &[Glyph], count: usize, width: f32, empty: impl Fn(usize) -> bool) -> Vec<f32> {
    let mut edges = vec![f32::INFINITY; count + 1];
    edges[count] = width;
    for glyph in glyphs {
        let edge = &mut edges[(glyph.at as usize).min(count)];
        *edge = edge.min(glyph.x);
    }
    if edges[0].is_infinite() {
        edges[0] = 0.;
    }
    let mut from = 0;
    for n in 1..=count {
        if edges[n].is_infinite() {
            continue;
        }
        let (start, end) = (edges[from], edges[n]);
        let parts = 1 + (from + 1..n).filter(|&k| !empty(k)).count();
        let mut before = 1;
        for (k, edge) in edges.iter_mut().enumerate().take(n).skip(from + 1) {
            *edge = start + (end - start) * before as f32 / parts as f32;
            before += usize::from(!empty(k));
        }
        from = n;
    }
    edges
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::{book::letters::NOTHING, reader::accent};

    /// Letters of a few widths, so that tests need no font and no window.
    pub struct Blocks;

    pub fn width(c: char) -> f32 {
        match c {
            NOTHING => 0.,
            ' ' => 0.25,
            '.' | ',' | ':' | ';' | '!' | 'i' | 'l' | '\'' | '\u{2019}' | '\u{2018}' => 0.27,
            '-' => 0.34,
            '\u{2014}' | '\u{448}' | '\u{449}' | '\u{44e}' | '\u{436}' | 'm' | 'w' => 0.8,
            c if c.is_uppercase() => 0.68,
            _ => 0.52,
        }
    }

    impl Shaper for Blocks {
        fn shape(&self, text: &[char], _: &Face, size: f32, cuts: &[(Range<usize>, Accent)]) -> Shaped {
            let mut x = 0.;
            let mut glyphs = vec![];
            for (at, c) in text.iter().enumerate() {
                // A font for every cut; bold letters are wider.
                let accent = accent::cut_at(cuts, at);
                let font = accent.italic as u16 + 2 * accent.bold as u16;
                glyphs.push(Glyph { id: *c as u32, x, y: 0., at: at as u32, font, emoji: false });
                x += width(*c) * size * if accent.bold { 1.08 } else { 1. };
            }
            let edges = edges_of(&glyphs, text.len(), x, |_| false);
            Shaped { glyphs, edges, fonts: (0..4).map(FontId).collect() }
        }

        fn metrics(&self, _: &Face) -> Metrics {
            Metrics { ascent: 0.92, descent: 0.22, cap: 0.69, x: 0.48 }
        }

        fn bearing(&self, _: char, _: &Face) -> f32 {
            0.05
        }
    }

    fn edges(glyphs: &[Glyph], count: usize, width: f32) -> Vec<f32> {
        edges_of(glyphs, count, width, |_| false)
    }

    #[test]
    fn a_part_of_a_line_is_as_if_it_stood_alone() {
        let text: Vec<char> = "One two three".chars().collect();
        let face = Face { family: "".into(), weight: 400., bold: 600., lining: false };
        let cuts = [(4..7, Accent { bold: true, italic: false })];
        let part = Blocks.shape(&text, &face, 20., &cuts).part(4..13);
        let alone = Blocks.shape(&text[4..], &face, 20., &[(0..3, cuts[0].1)]);
        let near = |a: &[f32], b: &[f32]| a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.001);
        assert!(near(&part.edges, &alone.edges) && (part.width() - alone.width()).abs() < 0.001);
        assert_eq!(
            part.glyphs.iter().map(|g| (g.at, g.font)).collect::<Vec<_>>(),
            alone.glyphs.iter().map(|g| (g.at, g.font)).collect::<Vec<_>>()
        );
    }

    #[test]
    fn letters_from_the_right_are_laid_in_the_order_of_the_text() {
        let glyph = |at, x| Glyph { id: at, x, y: 0., at, font: 0, emoji: false };
        // "ab", then three letters of which the first stands on the right with a sign on it, and a mark without room before the last one.
        let mut glyphs = vec![glyph(0, 0.), glyph(1, 10.), glyph(5, 20.), glyph(4, 28.), glyph(3, 28.), glyph(2, 40.), glyph(2, 41.)];
        in_order(&mut glyphs, 50., |at| at == 4);
        assert_eq!(
            glyphs.iter().map(|glyph| (glyph.at, glyph.x)).collect::<Vec<_>>(),
            [(0, 0.), (1, 10.), (2, 20.), (2, 21.), (3, 30.), (4, 42.), (5, 42.)]
        );
        assert_eq!(edges(&glyphs, 6, 50.), [0., 10., 20., 30., 42., 42., 50.]);
    }

    #[test]
    fn every_character_has_an_edge() {
        let glyph = |at, x| Glyph { id: 1, x, y: 0., at, font: 0, emoji: false };
        // "ffi" in the middle is one glyph; the last character is a mark without one.
        assert_eq!(edges(&[glyph(0, 0.), glyph(1, 10.), glyph(4, 40.)], 6, 60.), [0., 10., 20., 30., 40., 50., 60.]);
        assert_eq!(edges(&[], 2, 0.), [0., 0., 0.]);
        assert_eq!(edges(&[glyph(1, 0.)], 2, 9.), [0., 0., 9.]);
        // A mark for the direction behind a full stop, and one in the middle of a ligature.
        let glyphs = [glyph(0, 0.), glyph(1, 10.), glyph(3, 20.)];
        assert_eq!(edges_of(&glyphs, 6, 40., |n| n == 2 || n == 4), [0., 10., 20., 20., 30., 30., 40.]);
    }
}
