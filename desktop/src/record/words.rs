//! What a film shows besides the window, drawn once: the arrow of the mouse, a line of words, a title. The letters are those of the
//! program.
use crate::{
    look::GROUND,
    ui::{Face, draw_svg},
};
use orbit_film::Picture;
use std::sync::Arc;

/// The ground around the window, at its edge and where it is lightest: the night, and in it the light of a book.
pub const EDGE: u32 = GROUND;
pub const LIGHT: u32 = 0x4A2F1D;
/// The ring at a press.
pub const RING: u32 = 0xF9B73A;
const INK: u32 = 0xF3E3C6;
const QUIET: u32 = 0xA9B8B6;

fn picture(svg: &str, w: f32, h: f32) -> Result<Arc<Picture>, String> {
    let (w, h) = (w.ceil() as u32, h.ceil() as u32);
    let drawn = draw_svg(svg, w, h, 1.)?;
    Ok(Arc::new(Picture::from_rgba(w as usize, h as usize, drawn.as_raw())))
}

/// The tip of the arrow lies this part of the height of its picture away from the corner.
pub const TIP: f32 = 0.25;

/// The arrow of the mouse with its shadow, large: it is made smaller for the film.
pub fn arrow() -> Result<Arc<Picture>, String> {
    // A field of 40 by 40, the tip at 10,10; the arrow itself is 21 high.
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="320" height="320" viewBox="0 0 40 40">
        <defs><filter id="soft" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="1.7"/></filter></defs>
        <path d="M10 10V28.2L14.5 24.2L17.4 30.9L21 29.3L18.1 22.8H24.2Z" transform="translate(0.8 2)" fill="#000" fill-opacity="0.6" filter="url(#soft)"/>
        <path d="M10 10V28.2L14.5 24.2L17.4 30.9L21 29.3L18.1 22.8H24.2Z" fill="#fff" stroke="#10161B" stroke-width="1.25" stroke-linejoin="round"/>
    </svg>"##;
    picture(svg, 320., 320.)
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// A line of words with a soft dark edge, for a film as wide as this.
pub fn line(text: &str, w: f32, unit: f32) -> Result<Arc<Picture>, String> {
    let (face, size) = (Face::Serif, 66. * unit);
    let (h, scaled) = (size * 1.9, size * face.scale());
    let (font, text) = (face.svg(500), escaped(text));
    let (x, y, soft) = (w / 2., h / 2. + size * face.cap() / 2., 7. * unit);
    let words = |more: &str| format!(r#"<text x="{x}" y="{y}" text-anchor="middle" {font} font-size="{scaled}" {more}>{text}</text>"#);
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}">
        <defs><filter id="soft" x="-20%" y="-60%" width="140%" height="220%"><feGaussianBlur stdDeviation="{soft}"/></filter></defs>
        {}{}</svg>"##,
        words(r##"fill="#000" fill-opacity="0.85" filter="url(#soft)""##),
        words(&format!(r##"fill="#{INK:06x}""##)),
    );
    picture(&svg, w, h)
}

/// The name of the program with its sign, and a smaller line under it.
pub fn title(name: &str, under: &str, w: f32, unit: f32) -> Result<Arc<Picture>, String> {
    let (face, small) = (Face::Serif, Face::Sans);
    // As `look::mark` draws it.
    let sign = format!(
        r##"<circle r="9.6" fill="none" stroke="#{QUIET:06x}" stroke-opacity="0.75" stroke-width="1.6"/><path d="M0 -9.6A9.6 9.6 0 0 1 8.14 5.09" fill="none" stroke="#{RING:06x}" stroke-width="2.4" stroke-linecap="round"/><circle r="3.4" fill="#{INK:06x}"/>"##
    );
    let (size, small_size) = (250. * unit, 58. * unit);
    let (cap, gap) = (size * face.cap(), 58. * unit);
    let (sign_high, h) = (120. * unit, 760. * unit);
    // Sign, name and line stand in the middle together.
    let all = sign_high + gap + cap + gap + small_size * small.cap();
    let top = (h - all) / 2.;
    let base = top + sign_high + gap + cap;
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}">
        <g transform="translate({x} {sign_y}) scale({sign_scale})">{sign}</g>
        <text x="{x}" y="{base}" text-anchor="middle" {font} font-size="{scaled}" fill="#{ink:06x}">{name}</text>
        <text x="{x}" y="{under_y}" text-anchor="middle" {small_font} font-size="{small_scaled}" letter-spacing="{spaced}" fill="#{quiet:06x}">{under}</text>
        </svg>"##,
        x = w / 2.,
        sign_y = top + sign_high / 2.,
        sign_scale = sign_high / 24.,
        font = face.svg(400),
        scaled = size * face.scale(),
        ink = INK,
        name = escaped(name),
        under_y = base + gap + small_size * small.cap(),
        small_font = small.svg(700),
        small_scaled = small_size * small.scale(),
        spaced = 1.5 * unit,
        quiet = QUIET,
        under = escaped(under),
    );
    picture(&svg, w, h)
}
