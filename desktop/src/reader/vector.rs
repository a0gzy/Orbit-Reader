//! Drawings in a book: files that say how a picture is drawn instead of holding its dots (SVG). They are drawn at the size of the page and are
//! sharp at every one.
use crate::ui::fonts;
use image::RgbaImage;
use resvg::{tiny_skia, usvg};
use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{Arc, LazyLock},
};

/// Larger files, and deeper ones, are left alone: a drawing for a book is a hundred times smaller.
const LARGEST: usize = 8 << 20;
const DEEPEST: usize = 200;
/// A drawing that says nothing of its size is as wide as the column: this is wider than any.
const WIDE: f32 = 1600.;

/// Whether a file holds a drawing, whatever its name says.
pub fn is_vector(bytes: &[u8]) -> bool {
    let head = &bytes[..bytes.len().min(1000)];
    head.windows(4).any(|word| word == b"<svg") && std::str::from_utf8(bytes).is_ok()
}

/// How many elements lie in each other, at most.
fn depth(text: &str) -> usize {
    let (mut now, mut most) = (0_usize, 0);
    for tag in text.split('<').skip(1) {
        let whole = tag.split('>').next().unwrap_or(tag);
        match whole.as_bytes().first() {
            Some(b'/') => now = now.saturating_sub(1),
            Some(b'!' | b'?') | None => {}
            _ if whole.ends_with('/') => {}
            _ => now += 1,
        }
        most = most.max(now);
    }
    most
}

/// The drawing, with the letters of the program and nothing from outside of its file.
fn tree(bytes: &[u8]) -> Option<usvg::Tree> {
    static OPTIONS: LazyLock<usvg::Options<'static>> = LazyLock::new(|| {
        let outside = usvg::ImageHrefResolver { resolve_string: Box::new(|_, _| None), ..usvg::ImageHrefResolver::default() };
        usvg::Options { fontdb: Arc::clone(&fonts::svg_options().fontdb), image_href_resolver: outside, ..usvg::Options::default() }
    });
    let text = std::str::from_utf8(bytes).ok().filter(|text| text.len() <= LARGEST && depth(text) <= DEEPEST)?;
    usvg::Tree::from_str(text, &OPTIONS).ok()
}

/// Whether the drawing says itself how large it wants to be. A share of the page is no size.
fn has_size(bytes: &[u8]) -> bool {
    let text = String::from_utf8_lossy(&bytes[..bytes.len().min(4000)]);
    let tag = text.split_once("<svg").and_then(|(_, rest)| rest.split_once('>')).map_or("", |(tag, _)| tag);
    let value = |name: &str| {
        let after = tag.split(name).skip(1).find(|rest| rest.trim_start().starts_with('='))?;
        after.trim_start()[1..].trim_start().trim_start_matches(['"', '\'']).split(['"', '\'']).next()
    };
    [" width", "\nwidth", "\twidth"].into_iter().find_map(value).is_some_and(|width| !width.contains('%') && !width.trim().is_empty())
}

/// How large it is shown when it has room: in its own size, or as wide as the page.
pub fn size(bytes: &[u8]) -> Option<(u32, u32)> {
    let read = || {
        let own = tree(bytes)?.size();
        let factor = if has_size(bytes) { 1. } else { WIDE / own.width() };
        let dots = |length: f32| (length * factor).round().clamp(1., 20_000.) as u32;
        Some((dots(own.width()), dots(own.height())))
    };
    catch_unwind(AssertUnwindSafe(read)).ok().flatten()
}

/// Whether it wants more than anybody can give: a tile of a pattern is made as large as the file says, and a noise of so many layers. Too much
/// memory is no panic, it ends the program; and too many layers never come to an end.
///
/// `left`: so many groups are looked at. Each pattern may be used by several shapes of the next one, and forty of them in each other never end.
fn asks_too_much(group: &usvg::Group, scale: tiny_skia::Transform, left: &mut u32) -> bool {
    const LAYERS: u32 = 16;
    if *left == 0 {
        return true;
    }
    *left -= 1;
    let is_endless =
        |one: &usvg::filter::Primitive| matches!(one.kind(), usvg::filter::Kind::Turbulence(noise) if noise.num_octaves() > LAYERS);
    group.filters().iter().any(|filter| filter.primitives().iter().any(is_endless))
        || group.children().iter().any(|node| {
            let own = match node {
                usvg::Node::Group(group) => asks_too_much(group, scale, left),
                usvg::Node::Path(path) => {
                    path.fill().is_some_and(|fill| is_large(fill.paint(), scale.pre_concat(path.abs_transform()), left))
                        || path.stroke().is_some_and(|stroke| is_large(stroke.paint(), scale.pre_concat(path.abs_transform()), left))
                }
                usvg::Node::Text(text) => asks_too_much(text.flattened(), scale, left),
                usvg::Node::Image(_) => false,
            };
            // Masks and clips. The patterns of a path were looked at.
            let mut inside = false;
            if !own && matches!(node, usvg::Node::Group(_) | usvg::Node::Image(_)) {
                node.subroots(|group| inside = inside || asks_too_much(group, scale, left));
            }
            own || inside
        })
}

/// The same of the tile of a pattern, as resvg reckons its size: by the lengths of its sides, however they lean.
fn is_large(paint: &usvg::Paint, own: tiny_skia::Transform, left: &mut u32) -> bool {
    const TILE: f32 = 40_000_000.;
    let usvg::Paint::Pattern(pattern) = paint else { return false };
    let (sx, sy) = own.pre_concat(pattern.transform()).get_scale();
    let tile = pattern.rect().width() * sx * pattern.rect().height() * sy;
    // Also what is no number at all.
    !matches!(tile.partial_cmp(&TILE), Some(std::cmp::Ordering::Less))
        || asks_too_much(pattern.root(), tiny_skia::Transform::from_scale(sx, sy), left)
}

/// Draws it in exactly this size.
pub fn drawn(bytes: &[u8], (w, h): (u32, u32)) -> Result<RgbaImage, String> {
    let draw = || {
        let tree = tree(bytes).ok_or("a drawing that cannot be read")?;
        let mut map = tiny_skia::Pixmap::new(w.max(1), h.max(1)).ok_or("a drawing without a size")?;
        let own = tree.size();
        let scale = tiny_skia::Transform::from_scale(w as f32 / own.width(), h as f32 / own.height());
        if asks_too_much(tree.root(), scale, &mut 100_000) {
            return Err("a drawing that asks for too much");
        }
        resvg::render(&tree, scale, &mut map.as_mut());
        let pixels = map.pixels().iter().flat_map(|pixel| {
            let c = pixel.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        });
        RgbaImage::from_raw(map.width(), map.height(), pixels.collect()).ok_or("a drawing of another size")
    };
    catch_unwind(AssertUnwindSafe(draw)).unwrap_or(Err("a drawing that nobody can draw")).map_err(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CIRCLE: &str =
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 50"><circle cx="50" cy="25" r="20" fill="#C80000"/></svg>"##;

    #[test]
    fn drawings_are_drawn_at_the_size_of_the_page() {
        assert!(is_vector(CIRCLE.as_bytes()) && !is_vector(b"no picture") && !is_vector(b""));
        assert_eq!(size(CIRCLE.as_bytes()), Some((1600, 800)));
        let own = CIRCLE.replace("viewBox", "width=\"60px\" height=\"30\" viewBox");
        assert_eq!(size(own.as_bytes()), Some((60, 30)));
        assert_eq!(size(CIRCLE.replace("viewBox", "width=\"100%\" viewBox").as_bytes()).map(|size| size.0), Some(1600));
        let picture = drawn(CIRCLE.as_bytes(), (200, 100)).unwrap();
        assert_eq!((picture.dimensions(), picture.get_pixel(100, 50).0, picture.get_pixel(2, 2).0[3]), ((200, 100), [200, 0, 0, 255], 0));
    }

    #[test]
    fn a_broken_or_endless_drawing_does_no_harm() {
        assert!(size(b"<svg").is_none() && drawn(b"<svg xmlns=\"x\"/>", (5, 5)).is_err());
        let deep = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"9\" height=\"9\">{}{}</svg>",
            "<g>".repeat(100_000),
            "</g>".repeat(100_000)
        );
        assert!(size(deep.as_bytes()).is_none());
        // A tile of a million dots in each direction, and a noise that nobody can wait for.
        let of = |inside: &str, how: &str| {
            let text = format!(
                "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"60\" height=\"50\">{inside}<rect width=\"50\" height=\"50\" {how}=\"url(#a)\"/></svg>"
            );
            drawn(text.as_bytes(), (60, 50)).is_ok()
        };
        let tile = |side: &str| {
            let pattern = format!(
                "<pattern id=\"a\" width=\"{side}\" height=\"{side}\" patternUnits=\"userSpaceOnUse\"><rect width=\"5\" height=\"5\"/></pattern>"
            );
            of(&pattern, "fill")
        };
        let noise = |layers: &str| {
            of(&format!("<filter id=\"a\"><feTurbulence baseFrequency=\"0.5\" numOctaves=\"{layers}\"/></filter>"), "filter")
        };
        assert_eq!((tile("20"), tile("1e6"), noise("3"), noise("1e6")), (true, false, true, false));
        let leaning = r#"<pattern id="a" width="50" height="50" patternUnits="userSpaceOnUse" patternTransform="matrix(1 0 1e6 1 0 0)"><rect width="5" height="5"/></pattern>"#;
        assert!(!of(leaning, "fill"));
        // It asks for a file of the computer: that stays where it is.
        let outside = r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:x="http://www.w3.org/1999/xlink" width="9" height="9"><image width="9" height="9" x:href="C:/Windows/Web/a.png"/></svg>"#;
        assert!(drawn(outside.as_bytes(), (9, 9)).unwrap().pixels().all(|pixel| pixel.0[3] == 0));
    }
}
