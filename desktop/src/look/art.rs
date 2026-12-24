//! Pictures made in the background and kept by `Pictures`: covers, strips of them with a slanted lower edge, turned
//! titles. gpui turns no text and cuts nothing at a slant, so these are drawn once, and a frame only puts them into place.
use super::{
    eye::hex,
    palette::{self, own},
    spines::{HEAVY, STAND, Spine},
};
use crate::{
    app::Kit,
    model::Paper,
    ui::{Face, draw_svg, open_picture, px},
};
use gpui::{App, Hsla, Img, ObjectFit, RenderImage, SharedString, Styled, StyledImage, Window, img};
use image::{DynamicImage, RgbaImage, imageops::FilterType};
use std::sync::Arc;

pub type Picture = Option<Arc<RenderImage>>;

/// A picture over the left upper part of its parent, stretched to this size.
pub fn over(picture: Arc<RenderImage>, w: f32, h: f32) -> Img {
    img(picture).object_fit(ObjectFit::Fill).absolute().top_0().left_0().w(px(w)).h(px(h))
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;")
}

/// A title without the small coloured pictures that people put into it: nobody could draw them on a spine, and an empty box says less than
/// nothing. One that has nothing else stays as it is.
fn lettered(title: &str) -> String {
    let picture = |c: char| matches!(c, '\u{1f000}'..='\u{1faff}' | '\u{2600}'..='\u{27bf}' | '\u{2b00}'..='\u{2bff}' | '\u{fe0e}' | '\u{fe0f}' | '\u{200d}' | '\u{e0020}'..='\u{e007f}');
    if !title.contains(picture) {
        return title.to_owned();
    }
    let words = title.replace(picture, " ").split_whitespace().collect::<Vec<_>>().join(" ");
    if words.is_empty() { title.to_owned() } else { words }
}

fn paint(inside: &str, paper: Paper) -> Result<RgbaImage, String> {
    let (w, h) = (paper.w as f32 / paper.scale, paper.h as f32 / paper.scale);
    draw_svg(&format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}">{inside}</svg>"#), paper.w, paper.h, paper.scale)
}

/// Words that read from the bottom to the top, starting at a point.
fn turned(x: f32, y: f32, face: Face, size: f32, ink: u32, text: &str) -> String {
    let (font, size) = (face.svg(HEAVY as u16), size * face.scale());
    format!(r##"<text transform="translate({x} {y}) rotate(-90)" {font} font-size="{size}" fill="#{ink:06x}">{}</text>"##, escape(text))
}

/// A number that stands upright, its middle at `x`.
fn upright(x: f32, y: f32, size: f32, ink: u32, text: &str) -> String {
    let (font, size) = (Face::Narrow.svg(HEAVY as u16), size * Face::Narrow.scale());
    format!(r##"<text x="{x}" y="{y}" text-anchor="middle" {font} font-size="{size}" fill="#{ink:06x}">{text}</text>"##)
}

/// How a spine is seen.
#[derive(Clone, Copy, PartialEq, Hash, Debug)]
pub enum Light {
    /// In the half-dark of the shelf.
    Dim,
    /// Raised or pulled out.
    Lit,
    /// It lies somewhere else: an outline of a book.
    Ghost,
}

/// Title and number of a spine, over its whole size. A title has one colour: a word in another one would look as if somebody had
/// searched for it. The number of the volume takes the second colour as soon as light falls on the book, and by day that is always.
pub fn words(kit: &Kit, book: usize, spine: &Arc<Spine>, light: Light, window: &Window, cx: &mut App) -> Picture {
    let (own, by_day) = (own(book), palette::is_light());
    let (title, second) = match light {
        Light::Dim if !by_day => (own.name, own.name),
        Light::Dim | Light::Lit => (own.text, own.title),
        Light::Ghost if by_day => (own.act, own.act),
        Light::Ghost => (own.quiet, own.quiet),
    };
    let frame = (light == Light::Ghost).then(|| hex(if by_day { own.disc } else { own.well }));
    let (title, second) = (hex(title), hex(second));
    // Where the cover is known, the arrow that says "not here" leaves room for it.
    let known = palette::measured(book).is_some();
    let what = ("words", &spine.lines.iter().map(|(line, x)| (line, x.to_bits())).collect::<Vec<_>>(), &spine.face, title, second, frame);
    let number = spine.number.as_ref().map(|(text, size)| (text, size.to_bits()));
    let what = (what, number, [spine.size, spine.foot, spine.strip].map(f32::to_bits), known);
    let s = spine.clone();
    let draw = move |paper: Paper| {
        let mut svg = String::new();
        for (line, x) in &s.lines {
            svg += &turned(*x, s.foot, s.face, s.size, title, &lettered(line));
        }
        if let Some((text, size)) = &s.number {
            svg += &upright(s.w / 2., s.h - STAND, *size, second, text);
        }
        if let Some(frame) = frame {
            // The dashes of gpui are shorter than those of the sketch.
            let (w, h, x) = (s.w - 1., s.h - 1., s.w / 2.);
            let (y, scale) = if known { (s.strip - s.cut / 2. - 26., 0.6) } else { (s.strip / 2., 1.) };
            svg += &format!(
                r##"<path transform="translate({x} {y}) scale({scale})" d="M0 -22V14M-13 2L0 15L13 2M-15 27H15" fill="none" stroke="#{title:06x}" stroke-width="{}" stroke-linecap="round" stroke-linejoin="round"/><path d="M1 1H{w}V{h}H1Z" fill="none" stroke="#{frame:06x}" stroke-width="2" stroke-dasharray="6 4"/>"##,
                if known { 3.8 } else { 3. }
            );
        }
        paint(&svg, paper)
    };
    let made = kit.pictures.update(cx, |pictures, cx| pictures.made(&what, spine.w, spine.h, draw, window, cx));
    // After a change of the theme the words are drawn anew. Those for the light are always there, and nobody sees a spine without a title.
    if made.is_none() && light == Light::Dim { words(kit, book, spine, Light::Lit, window, cx) } else { made }
}

/// One word that stands on its side, in a box of this width and height.
#[allow(clippy::too_many_arguments)]
pub fn turned_word(kit: &Kit, word: SharedString, size: f32, w: f32, h: f32, ink: Hsla, window: &Window, cx: &mut App) -> Picture {
    let ink = hex(ink);
    let what = ("word", word.as_ref(), size.to_bits(), ink);
    let kept = word.clone();
    let draw = move |paper: Paper| {
        let (x, font) = (w / 2. + size * Face::Sans.cap() / 2., Face::Sans.svg(700));
        let text =
            format!(r##"<text transform="translate({x} {h}) rotate(-90)" {font} font-size="{size}" fill="#{ink:06x}">{kept}</text>"##);
        paint(&text, paper)
    };
    kit.pictures.update(cx, |pictures, cx| pictures.made(&what, w, h, draw, window, cx))
}

/// The cover of a book; one that the program draws when the file has none.
pub fn cover(kit: &Kit, index: usize, w: f32, h: f32, window: &Window, cx: &mut App) -> Picture {
    if kit.pictures.read(cx).exists(index, cx) {
        return kit.pictures.update(cx, |pictures, cx| pictures.get(index, w, h, window, cx));
    }
    let shelf = kit.model.read(cx).shelf();
    let (book, own) = (shelf.books.get(index)?, own(index));
    // On a grid of 200 x 300.
    let steps = [(72., 64., 1), (56., 50., 1), (44., 39., 2), (38., 34., 3), (32., 29., 4), (24., 23., 6), (20., 19.5, 8)];
    let title = Face::Narrow.fit(HEAVY, &lettered(&book.short), 170., &steps, cx);
    let inks = [own.lit[1], own.lampdim, own.title, own.text].map(hex);
    let author = Face::Sans.fit(700., &lettered(&book.author), 170., &[(13., 16., 1)], cx).lines.first().cloned().unwrap_or_default();
    let (lines, size, line) = (title.lines, title.size, title.line);
    // The light field ends over the title, however long that is.
    let low = (262. - (lines.len() as f32 - 1.) * line - size * 0.72 - 10.).min(150.);
    let what = ("plain", lines.iter().map(|line| line.as_ref()).collect::<Vec<&str>>(), author.as_ref(), size.to_bits(), inks);
    let (kept, by) = (lines.clone(), author.clone());
    let draw = move |paper: Paper| {
        let [ground, light, title, text] = inks;
        let mut svg = format!(
            r##"<g transform="scale({} {})"><path d="M0 0H200V300H0Z" fill="#{ground:06x}"/><path d="M52 0H200V{low}L0 {}Z" fill="#{light:06x}"/>"##,
            w / 200.,
            h / 300.,
            low * 0.69
        );
        for (i, words) in kept.iter().enumerate() {
            let y = 262. - (kept.len() - 1 - i) as f32 * line;
            let (font, size) = (Face::Narrow.svg(HEAVY as u16), size * Face::Narrow.scale());
            svg += &format!(r##"<text x="15" y="{y}" {font} font-size="{size}" fill="#{title:06x}">{}</text>"##, escape(words));
        }
        let font = Face::Sans.svg(700);
        svg += &format!(r##"<text x="16" y="286" {font} font-size="13" fill="#{text:06x}">{}</text></g>"##, escape(&by));
        paint(&svg, paper)
    };
    kit.pictures.update(cx, |pictures, cx| pictures.made(&what, w, h, draw, window, cx))
}

/// The busiest part of the cover on a spine, its lower edge slanted: the cloth shows under it.
pub fn strip(kit: &Kit, book: usize, (w, h, cut): (f32, f32, f32), falls: bool, window: &Window, cx: &mut App) -> Picture {
    let measure = palette::measured(book);
    let file = kit.pictures.read(cx).file(book, cx).zip(measure);
    let own = own(book);
    let inks = [own.lit[1], own.lampdim].map(hex);
    let id = kit.model.read(cx).shelf().books.get(book)?.id.clone();
    let crop = file.as_ref().map(|(_, measure)| measure.crop.map(f32::to_bits));
    let what = ("strip", id, crop, cut.to_bits(), falls, crop.is_none().then_some(inks));
    let draw = move |paper: Paper| {
        let mut picture = match file {
            Some((file, measure)) => cut_out(&open_picture(&file)?, measure.crop, paper),
            None => {
                let [ground, light] = inks;
                let (right, low, high) = (w * 0.35, h * 0.62, h * 0.4);
                paint(
                    &format!(
                        r##"<path d="M0 0H{w}V{h}H0Z" fill="#{ground:06x}"/><path d="M{right} 0H{w}V{low}L0 {high}Z" fill="#{light:06x}"/>"##
                    ),
                    paper,
                )?
            }
        };
        slant(&mut picture, cut * paper.scale, falls);
        Ok(picture)
    };
    kit.pictures.update(cx, |pictures, cx| pictures.made(&what, w, h, draw, window, cx))
}

/// The measured window of a cover, filling the paper. The window has the shape 2:3 on a cover taken as 2:3.
fn cut_out(cover: &DynamicImage, crop: [f32; 3], paper: Paper) -> RgbaImage {
    let (w, h) = (paper.w as f32, paper.h as f32);
    let (have_w, have_h) = (cover.width() as f32, cover.height() as f32);
    let wide = (w / crop[2]).max(h / crop[2] / 1.5);
    let (part_w, part_h) = (w / wide, h / (wide * 1.5));
    let (left, top) = (crop[0] + (crop[2] - part_w) / 2., crop[1] + (crop[2] - part_h) / 2.);
    let pixels = |share: f32, have: f32| (share.max(0.) * have) as u32;
    let size = |share: f32, have: f32| (share * have).round().max(1.) as u32;
    let part = cover.crop_imm(pixels(left, have_w), pixels(top, have_h), size(part_w, have_w), size(part_h, have_h));
    part.resize_exact(paper.w, paper.h, FilterType::Lanczos3).to_rgba8()
}

fn slant(picture: &mut RgbaImage, cut: f32, falls: bool) {
    let (w, h) = (picture.width() as f32, picture.height() as f32);
    for (x, y, pixel) in picture.enumerate_pixels_mut() {
        let share = (x as f32 + 0.5) / w;
        let edge = h - cut * if falls { 1. - share } else { share };
        pixel.0[3] = (f32::from(pixel.0[3]) * (edge - y as f32).clamp(0., 1.)) as u8;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba as Pixel;
    use std::prelude::v1::test;

    #[test]
    fn small_pictures_leave_a_title() {
        assert_eq!(lettered("\u{1f680} Space and \u{1f319}\u{fe0f} moon"), "Space and moon");
        assert_eq!((lettered("One  two"), lettered("\u{2764}\u{fe0f}")), ("One  two".into(), "\u{2764}\u{fe0f}".into()));
    }

    #[test]
    fn the_lower_edge_is_slanted() {
        let mut picture = RgbaImage::from_pixel(10, 20, Pixel([9, 9, 9, 255]));
        slant(&mut picture, 10., true);
        let seen = |x: u32| (0..20).filter(|&y| picture.get_pixel(x, y).0[3] > 127).count();
        assert!(seen(0) <= 11 && seen(9) >= 19 && seen(5) > seen(2), "{} {} {}", seen(0), seen(5), seen(9));
    }

    #[test]
    fn the_window_of_a_cover_fills_the_paper() {
        // The right lower quarter is red.
        let cover = RgbaImage::from_fn(200, 300, |x, y| Pixel(if x >= 100 && y >= 150 { [200, 0, 0, 255] } else { [0, 0, 200, 255] }));
        let part = cut_out(&DynamicImage::ImageRgba8(cover), [0.5, 0.5, 0.5], Paper { w: 60, h: 90, scale: 1. });
        assert_eq!(part.dimensions(), (60, 90));
        assert!(part.pixels().all(|pixel| pixel.0[0] > 150 && pixel.0[2] < 50));
    }
}
