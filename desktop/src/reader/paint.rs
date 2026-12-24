//! A set page on the screen, and the way back: which character is under a point.
use super::{
    pictures::Pictures,
    set::{HYPHEN, Look, Row, Set, Tone},
};
use crate::{
    book::letters::PICTURE,
    ui::{Face, px, scale, t},
};
use gpui::*;
use std::{ops::Range, rc::Rc, sync::Arc};

/// One page of a chapter: a light handle, the letters are shared.
pub struct Page {
    pub(super) set: Arc<Set>,
    /// Page of the chapter, from 0.
    pub index: usize,
    pub(super) pictures: Pictures,
    /// Drawn again when a picture has arrived.
    pub(super) view: EntityId,
}

/// A rectangle on the page, in design units from the corner of the text.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Area {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Page {
    pub(super) fn new(set: Arc<Set>, index: usize, pictures: Pictures, view: EntityId) -> Self {
        Self { set, index, pictures, view }
    }

    pub fn chapter(&self) -> usize {
        self.set.chapter
    }

    /// Characters of the chapter that this page holds. The pages of a chapter hold all of them, each on one page.
    pub fn chars(&self) -> Range<usize> {
        let chars = &self.set.sheets[self.index].chars;
        chars.start as usize..chars.end as usize
    }

    /// Room above the text for the title that the screen draws, on the first page of a chapter.
    pub fn opening(&self) -> f32 {
        if self.index == 0 { self.set.opening } else { 0. }
    }

    /// Is the character on this page?
    pub fn holds(&self, offset: usize) -> bool {
        let last = self.index + 1 == self.set.sheets.len();
        let chars = self.chars();
        chars.contains(&offset) || last && offset >= chars.end || chars.is_empty() && offset == chars.start
    }

    /// Asks for the pictures of the page before it is shown.
    pub(super) fn prepare(&self, cx: &mut App) {
        let dots = self.pictures.dots();
        for row in self.rows() {
            if let Look::Picture(n) = row.look
                && let Some(plate) = self.set.plates.get(n as usize)
            {
                let dots = |v: f32| (v * scale() * dots).round().max(1.) as u32;
                self.pictures.get(&plate.file, (dots(plate.width), dots(plate.height)), self.view, cx);
            }
        }
    }

    pub fn words(&self) -> usize {
        let chars = &self.set.sheets[self.index].chars;
        (self.set.words_at(chars.end) - self.set.words_at(chars.start)) as usize
    }

    pub(super) fn rows(&self) -> &[Row] {
        let rows = &self.set.sheets[self.index].rows;
        &self.set.rows[rows.start as usize..rows.end as usize]
    }

    /// Number of lines, and the place of each: where a light over the line goes.
    pub fn lines(&self) -> usize {
        self.rows().len()
    }

    pub fn line(&self, n: usize) -> Option<Area> {
        let row = self.rows().get(n)?;
        let line = self.set.line;
        Some(Area { x: row.left, y: row.at * line, w: row.right - row.left, h: row.tall as f32 * line })
    }

    /// The line that holds a character of the chapter.
    pub fn line_of(&self, offset: usize) -> Option<usize> {
        let rows = self.rows();
        let n = rows.partition_point(|r| r.chars.end as usize <= offset);
        (n < rows.len() && rows[n].chars.start as usize <= offset).then_some(n)
    }

    fn inks(&self, row: &Row) -> impl Iterator<Item = (&super::set::Run, &super::set::Ink)> {
        self.set.runs[row.runs.start as usize..row.runs.end as usize]
            .iter()
            .flat_map(|run| self.set.inks[run.glyphs.start as usize..run.glyphs.end as usize].iter().map(move |ink| (run, ink)))
    }

    /// Left edge of a character on its line; of the first one that is drawn after it, if it is not seen itself.
    fn x_of(&self, row: &Row, offset: u32) -> f32 {
        self.inks(row)
            .filter(|(run, _)| run.tone != Tone::DropCap || offset == row.chars.start)
            // The sign before an item of a list is none of its letters.
            .find(|(_, ink)| ink.at & HYPHEN == 0 && ink.at >= offset)
            .map_or(row.right, |(_, ink)| ink.x)
    }

    /// The letters of some characters of a line with words that are written from the right: their edges. `None` for every other line.
    fn turned(&self, row: &Row, chars: Range<u32>) -> Option<(f32, f32)> {
        let letters = || self.inks(row).filter(|(run, ink)| ink.at & HYPHEN == 0 && run.tone != Tone::DropCap);
        if letters().zip(letters().skip(1)).all(|((_, a), (_, b))| a.x <= b.x) {
            return None;
        }
        // Letters are half as wide as they are high, about.
        let own = letters().filter(|(_, ink)| chars.contains(&ink.at)).map(|(run, ink)| (ink.x, ink.x + run.size * 0.5));
        let (left, right) = own.fold((f32::INFINITY, f32::NEG_INFINITY), |all, one| (all.0.min(one.0), all.1.max(one.1)));
        Some((left, right.min(row.right)))
    }

    /// Right edge of the character before `offset`: a mark does not cover the space after a word.
    fn end_of(&self, row: &Row, offset: u32) -> f32 {
        let mut last = offset;
        while last > row.chars.start && !super::lines::drawn(self.set.chars[last as usize - 1]) {
            last -= 1;
        }
        // The next letter that is drawn begins where this one ends, unless a space stands between.
        let next = self.inks(row).find(|(_, ink)| (ink.at & !HYPHEN) >= last);
        match next {
            None => row.right,
            Some((_, ink)) if (ink.at & !HYPHEN) == last => ink.x,
            Some((run, ink)) => {
                let before = self.inks(row).take_while(|(_, i)| (i.at & !HYPHEN) < last).last();
                before.map_or(ink.x, |(_, b)| (b.x + run.size * 0.56).min(ink.x))
            }
        }
    }

    /// Bands behind the characters of a range, one for each line that has some of them.
    pub fn bands(&self, range: Range<usize>) -> Vec<Area> {
        let (from, to) = (range.start as u32, range.end as u32);
        let mut out = Vec::new();
        for row in self.rows().iter().filter(|r| r.chars.start < to && r.chars.end > from) {
            let y = row.at * self.set.line;
            if let Look::Picture(_) = row.look {
                out.push(Area { x: row.left, y, w: row.right - row.left, h: row.tall as f32 * self.set.line });
                continue;
            }
            let (left, right) = self.turned(row, from..to).unwrap_or_else(|| {
                let right = if to >= row.chars.end { row.right } else { self.end_of(row, to) };
                (self.x_of(row, from.max(row.chars.start)), right)
            });
            if right > left {
                out.push(Area { x: left, y: y + self.set.band.0, w: right - left, h: self.set.band.1 - self.set.band.0 });
            }
        }
        out
    }

    /// The character nearest to a point given in design units from the corner of the text. `None` outside of all lines.
    pub fn hit(&self, x: f32, y: f32) -> Option<usize> {
        let (row, line) = (self.row_at(y)?, self.set.line);
        if x < row.left - line || x > row.right + line {
            return None;
        }
        Some(self.nearest(row, x))
    }

    /// The row at a height of the page.
    fn row_at(&self, y: f32) -> Option<&Row> {
        let at = y / self.set.line;
        self.rows().iter().find(|row| (row.at..row.at + row.tall as f32).contains(&at))
    }

    fn nearest(&self, row: &Row, x: f32) -> usize {
        let (mut found, mut near) = (row.chars.start, f32::NEG_INFINITY);
        for (run, ink) in self.inks(row) {
            // The large letter reaches down over the lines beside it, the others only over their own. Where words are written from the right
            // the last letter before the point is not the one that was drawn last.
            let edge = if run.tone == Tone::DropCap { f32::MIN } else { ink.x };
            if edge <= x && edge >= near {
                (found, near) = (ink.at & !HYPHEN, edge);
            }
        }
        found.min(row.chars.end.saturating_sub(1)).max(row.chars.start) as usize
    }

    /// The word around a character, without the signs beside it; the sign of a footnote is none of its letters.
    pub fn word(&self, offset: usize) -> Range<usize> {
        let chars = &self.set.chars;
        let sign = self.sign(offset);
        let part = |i: usize| {
            let c = chars[i];
            if self.sign(i) != sign {
                return false;
            }
            c.is_alphanumeric()
                || matches!(c, '\u{ad}' | '\u{301}')
                || matches!(c, '-' | '\'' | '\u{2019}')
                    && i > 0
                    && i + 1 < chars.len()
                    && chars[i - 1].is_alphanumeric()
                    && chars[i + 1].is_alphanumeric()
        };
        if offset >= chars.len() || !part(offset) {
            return offset..offset;
        }
        let from = (0..offset).rev().take_while(|&i| part(i)).last().unwrap_or(offset);
        let to = (offset..chars.len()).take_while(|&i| part(i)).last().map_or(offset, |i| i + 1);
        from..to
    }

    /// The word at a character, or the next one for the space between two; the sign itself where there is no word.
    pub fn word_near(&self, offset: usize) -> Range<usize> {
        let chars = &self.set.chars;
        let word = Some(self.word(offset)).filter(|word| !word.is_empty()).unwrap_or_else(|| self.word(offset + 1));
        let sign = offset..(offset + chars.get(offset).is_some_and(|c| !c.is_whitespace()) as usize);
        if word.is_empty() { sign } else { word }
    }

    /// The character nearest to a point, also outside of all lines: beyond the last line that is the last one.
    pub fn nearest_to(&self, x: f32, y: f32) -> usize {
        let at = y / self.set.line;
        let away = |row: &Row| (row.at - at).max(at - row.at - row.tall as f32).max(0.);
        let nearest = self.rows().iter().min_by(|a, b| away(a).total_cmp(&away(b)));
        nearest.map_or(self.chars().start, |row| self.nearest(row, x))
    }

    /// The paragraph around some characters, without the space at its ends. It may go on over the next page.
    pub fn paragraph(&self, range: Range<usize>) -> Range<usize> {
        let chars = &self.set.chars;
        let ends = |n: &usize| chars[*n] == PICTURE || chars[*n] == '\n' && !self.is_joined(*n);
        let (from, to) = (range.start.min(chars.len()), range.end.min(chars.len()));
        let from = (0..from).rev().find(ends).map_or(0, |n| n + 1);
        let to = (to..chars.len()).find(ends).unwrap_or(chars.len());
        let first = chars[from..to].iter().position(|c| !c.is_whitespace()).map_or(from, |n| from + n);
        let last = chars[first..to].iter().rposition(|c| !c.is_whitespace()).map_or(first, |n| first + n + 1);
        first..last
    }

    /// The raised sign of a footnote around a character, "[12]" or "12".
    pub fn sign(&self, offset: usize) -> Option<Range<usize>> {
        let next = self.set.signs.partition_point(|sign| sign.end as usize <= offset);
        let sign = self.set.signs.get(next).filter(|sign| sign.start as usize <= offset)?;
        Some(sign.start as usize..sign.end as usize)
    }

    /// The text of some characters as somebody wants to have it who copies it: paragraphs on lines of their own, and nothing of what only
    /// a page needs.
    pub fn text(&self, range: Range<usize>) -> String {
        let chars = &self.set.chars;
        let to = range.end.min(chars.len());
        let hidden = |n: usize| self.set.hidden.iter().any(|signs| signs.contains(&(n as u32)));
        let seen = (range.start.min(to)..to).filter(|&n| !matches!(chars[n], '\u{ad}' | PICTURE) && !hidden(n));
        let mut text = String::new();
        for n in seen {
            if let Ok(at) = self.set.divided.binary_search_by_key(&(n as u32), |divided| divided.0) {
                text.truncate(text.trim_end_matches(' ').len());
                text.push(self.set.divided[at].1);
            }
            text.push(if self.is_joined(n) { ' ' } else { chars[n] });
        }
        // A line that was typed for a screen may have white space at both ends.
        let tidy = |line: &str| {
            if self.set.joined.is_empty() { line.trim().to_owned() } else { line.split_whitespace().collect::<Vec<_>>().join(" ") }
        };
        text.lines().map(tidy).filter(|line| !line.is_empty()).collect::<Vec<_>>().join("\n")
    }

    /// Whether the end of a line is none on the page: the paragraph goes on behind it.
    fn is_joined(&self, n: usize) -> bool {
        self.set.joined.binary_search(&(n as u32)).is_ok()
    }

    /// The picture under a point: its file and its place in the chapter.
    pub fn picture(&self, x: f32, y: f32) -> Option<(&str, usize)> {
        let row = self.row_at(y)?;
        match row.look {
            Look::Picture(n) if x >= row.left && x <= row.right => self.set.plates.get(n as usize).map(|p| (p.file.as_str(), p.offset)),
            _ => None,
        }
    }
}

impl Set {
    /// Bytes that it takes.
    pub(super) fn weight(&self) -> usize {
        fn of<T>(v: &[T]) -> usize {
            std::mem::size_of_val(v)
        }
        of(&self.chars) + of(&self.rows) + of(&self.runs) + of(&self.inks) + of(&self.sheets) + of(&self.signs)
    }

    /// Words that begin before a character, exactly for the first character of a line.
    pub(super) fn words_at(&self, offset: u32) -> u32 {
        let n = self.rows.partition_point(|r| r.chars.end <= offset);
        match self.rows.get(n) {
            Some(row) if row.chars.start >= offset => row.words,
            Some(row) => {
                row.words + super::text::words_before(&self.chars[row.chars.start as usize..offset as usize]).last().copied().unwrap_or(0)
            }
            None => self.words,
        }
    }
}

/// Colours of the letters.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Inks {
    pub text: Hsla,
    pub quiet: Hsla,
    pub drop_cap: Hsla,
    /// Laid over pictures, so that they do not outshine a dark page.
    pub veil: Hsla,
}

/// A lamp over one line of a page: the others are darker, the ones beside it a little less.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    /// The line, also half-way between two of them or on the page beside this one.
    pub line: f32,
    /// What the far lines lose, 0 to 1.
    pub dim: f32,
}

impl Light {
    /// How bright a line is.
    fn on(&self, line: usize) -> f32 {
        let far = (line as f32 - self.line).abs();
        1. - self.dim * (0.75 * far.min(1.) + 0.25 * (far / 4.).min(1.))
    }
}

/// The element of a page: as wide and high as the column of the style that it was set for.
pub fn element(page: &Rc<Page>, inks: Inks, tints: &[(Range<usize>, Hsla)], light: Option<Light>) -> impl IntoElement + use<> {
    let (page, (width, height)) = (page.clone(), page.set.size);
    let bands: Vec<(Area, Hsla)> =
        tints.iter().flat_map(|(range, color)| page.bands(range.clone()).into_iter().map(move |b| (b, *color))).collect();
    canvas(|_, _, _| (), move |bounds, _, window, cx| paint(&page, bounds.origin, inks, &bands, light, window, cx))
        .w(px(width))
        .h(px(height))
        .flex_none()
}

/// Sizes of letters in steps of an eighth of a pixel. Nobody sees a difference, but while the window is pulled larger the
/// letters of one frame serve the next ones too, instead of filling the memory of the graphics card with hundreds of sizes.
fn eighths(letters: Pixels, window: &Window) -> Pixels {
    let steps = 8. * window.scale_factor();
    gpui::px((f32::from(letters) * steps).round() / steps)
}

/// Size in pixels of the screen, for a picture that is drawn dot for dot.
fn device(size: Size<Pixels>, window: &Window) -> (u32, u32) {
    let dots = |v: Pixels| (f32::from(v) * window.scale_factor()).round().max(1.) as u32;
    (dots(size.width), dots(size.height))
}

fn paint(page: &Page, origin: Point<Pixels>, inks: Inks, bands: &[(Area, Hsla)], light: Option<Light>, window: &mut Window, cx: &mut App) {
    let scale = scale();
    // The page moves by whole pixels: letters keep their distances while it slides.
    let origin = window.pixel_snap_point(origin);
    let set = &page.set;
    for (area, color) in bands {
        let corner = origin + point(px(area.x - 2.), px(area.y));
        window.paint_quad(fill(Bounds::new(corner, size(px(area.w + 4.), px(area.h))), *color).corner_radii(px(3.)));
    }
    let mask = window.content_mask().bounds;
    for row in page.rows() {
        let top = origin.y + px(row.at * set.line);
        match row.look {
            Look::Picture(n) => {
                let Some(plate) = set.plates.get(n as usize) else { continue };
                let space = row.tall as f32 * set.line;
                let corner = point(origin.x + px(row.left), top + px((space - plate.height) / 2.));
                let area = Bounds::new(corner, size(px(plate.width), px(plate.height)));
                page.pictures.see(window.scale_factor());
                match page.pictures.get(&plate.file, device(area.size, window), page.view, cx) {
                    Some(picture) => {
                        window.paint_image(area, area, Corners::default(), picture, 0, false).ok();
                        if inks.veil.a > 0. {
                            window.paint_quad(fill(area, inks.veil));
                        }
                    }
                    None if plate.file.is_empty() || page.pictures.broken(&plate.file) => {
                        window.paint_quad(outline(area, inks.quiet.opacity(0.4), BorderStyle::Dashed));
                        paint_words(&instead(&plate.alt), area, inks.quiet, window, cx);
                    }
                    None => {}
                }
            }
            Look::Rule => {
                let y = top + px(set.line * 0.5);
                window.paint_quad(fill(
                    Bounds::new(point(origin.x + px(row.left), y), size(px(row.right - row.left), window.pixel_snap(px(1.)).max(px(0.5)))),
                    inks.quiet.opacity(0.6),
                ));
            }
            _ => {}
        }
    }
    let first = set.sheets[page.index].rows.start;
    window.paint_layer(|window| {
        for (n, row) in page.rows().iter().enumerate() {
            let bright = light.map_or(1., |light| light.on(n));
            let top = origin.y + px(row.at * set.line);
            if top > mask.bottom() {
                break;
            }
            for run in &set.runs[row.runs.start as usize..row.runs.end as usize] {
                let color = match run.tone {
                    Tone::Text => inks.text,
                    Tone::Quiet => inks.quiet,
                    Tone::DropCap => inks.drop_cap,
                };
                let color = color.opacity(bright);
                let (y, letters) = (top + px(run.base), eighths(px(run.size), window));
                // The large letter without the coloured edges of ClearType: pale on dark they show, as around all large titles.
                let large = run.tone == Tone::DropCap;
                if large {
                    cx.set_text_rendering_mode(TextRenderingMode::Grayscale);
                }
                for ink in &set.inks[run.glyphs.start as usize..run.glyphs.end as usize] {
                    let at = point(origin.x + gpui::px(ink.x * scale), y);
                    let done = if run.emoji {
                        window.paint_emoji(at, run.font, GlyphId(ink.id), letters)
                    } else {
                        window.paint_glyph(at, run.font, GlyphId(ink.id), letters, color)
                    };
                    // A glyph that cannot be drawn leaves a gap; the rest of the page is worth reading.
                    done.ok();
                }
                if large {
                    cx.set_text_rendering_mode(crate::ui::fonts::usual_edges());
                }
            }
            let own = first + n as u32;
            let strokes = set.strokes.partition_point(|stroke| stroke.row < own);
            for stroke in set.strokes[strokes..].iter().take_while(|stroke| stroke.row == own) {
                let corner = point(origin.x + px(stroke.left), window.pixel_snap(top + px(stroke.y)));
                let long = size(px(stroke.right - stroke.left), window.pixel_snap(px(stroke.thick)).max(gpui::px(1.)));
                let ink = if stroke.between { inks.quiet.opacity(0.5) } else { inks.text };
                window.paint_quad(fill(Bounds::new(corner, long), ink.opacity(bright)));
            }
        }
    });
}

/// What stands in the place of a picture that cannot be shown: the words that the book has for it.
fn instead(alt: &str) -> SharedString {
    // The core gives this name to a picture without one.
    const NAMELESS: &str = "\u{418}\u{43b}\u{43b}\u{44e}\u{441}\u{442}\u{440}\u{430}\u{446}\u{438}\u{44f}";
    let alt = alt.split_whitespace().collect::<Vec<_>>().join(" ");
    if alt.is_empty() || alt == NAMELESS { t("reader.picture.broken") } else { alt.into() }
}

/// A few small words in the middle of an area; what has no room ends with dots.
fn paint_words(words: &SharedString, area: Bounds<Pixels>, ink: Hsla, window: &mut Window, cx: &mut App) {
    let (letters, room) = (px(14.), area.size.width - px(24.));
    let shaped = |words: SharedString, window: &Window| {
        let run = TextRun {
            len: words.len(),
            font: Face::Sans.font(500.),
            color: ink,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        window.text_system().shape_line(words, letters, &[run], None)
    };
    let mut line = shaped(words.clone(), window);
    if line.width > room {
        let count = (words.chars().count() as f32 * (room / line.width)) as usize;
        let short: String = words.chars().take(count.saturating_sub(2)).collect();
        line = shaped(format!("{}\u{2026}", short.trim_end()).into(), window);
    }
    let high = px(18.);
    let at = area.origin + point((area.size.width - line.width) / 2., (area.size.height - high) / 2.);
    line.paint(at, high, TextAlign::Left, None, window, cx).ok();
}

#[cfg(test)]
mod tests {
    use super::{Light, instead};
    use crate::ui::t;

    #[test]
    fn a_picture_that_cannot_be_shown_says_what_it_was() {
        assert_eq!((instead(" The  ship "), instead("")), ("The ship".into(), t("reader.picture.broken")));
    }

    #[test]
    fn a_lamp_lights_one_line() {
        let light = Light { line: 3., dim: 0.4 };
        assert_eq!(light.on(3), 1.);
        assert!((light.on(2) - 0.675).abs() < 1e-6 && light.on(2) == light.on(4));
        assert!((light.on(12) - 0.6).abs() < 1e-6);
        // Half-way down both lines are lit alike.
        let between = Light { line: 3.5, dim: 0.4 };
        assert_eq!(between.on(3), between.on(4));
    }
}
