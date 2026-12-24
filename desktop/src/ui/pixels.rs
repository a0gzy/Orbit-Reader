//! Pictures made of pixels: read from files, scaled, drawn from SVG, and handed to gpui. All of it takes milliseconds and
//! belongs off the main thread.
use super::{fonts, large};
use gpui::RenderImage;
use image::{DynamicImage, Frame, ImageDecoder, ImageReader, RgbaImage, imageops};
use resvg::{tiny_skia, usvg};
use std::{
    hint::black_box,
    io::{BufRead, Cursor, Seek},
    panic::{AssertUnwindSafe, catch_unwind},
    path::Path,
    sync::Arc,
};

/// Larger pictures are not opened: nobody has such a screen, and they would take all memory.
const LARGEST: u32 = 12_000;
const MOST_BYTES: u64 = 256 << 20;
/// The end of the sentence about a picture that finds no room in the memory now. Another time there may be some.
pub const NO_ROOM: &str = "no room in the memory";

/// A picture that is not opened yet: how large it is stands in its first bytes.
fn closed<'a>(reader: ImageReader<impl BufRead + Seek + 'a>) -> Result<impl ImageDecoder + 'a, String> {
    let mut reader = reader.with_guessed_format().map_err(|error| error.to_string())?;
    let mut limits = image::Limits::default();
    (limits.max_image_width, limits.max_image_height, limits.max_alloc) = (Some(LARGEST), Some(LARGEST), Some(MOST_BYTES));
    reader.limits(limits);
    reader.into_decoder().map_err(|error| error.to_string())
}

/// Whether so much memory can be had now. A decoder that does not get what it wants ends the program instead of saying so.
fn has_room(bytes: u64) -> bool {
    let mut room = Vec::<u8>::new();
    let there = usize::try_from(bytes).is_ok_and(|bytes| room.try_reserve_exact(bytes).is_ok());
    // Memory that nobody looks at would not be asked for at all.
    black_box(room.as_ptr());
    there
}

/// A broken file is an error here, whatever its decoder does about it.
fn open(picture: impl ImageDecoder) -> Result<DynamicImage, String> {
    let bytes = picture.total_bytes();
    if bytes > MOST_BYTES {
        return Err("a picture that is too large".to_owned());
    }
    // Some kinds need twice as much again on their way to the pixels.
    if large::is_large(picture.dimensions()) && !has_room(bytes * 3) {
        return Err(NO_ROOM.to_owned());
    }
    let opened = catch_unwind(AssertUnwindSafe(|| DynamicImage::from_decoder(picture)));
    opened.map_err(|_| "its decoder has given up".to_owned())?.map_err(|error| error.to_string())
}

/// Opens the file of a cover, whatever its name says about the kind. A very large one comes as a smaller copy, see `large`.
pub fn open_picture(file: &Path) -> Result<DynamicImage, String> {
    let picture = ImageReader::open(file).map_err(|error| error.to_string()).and_then(closed);
    let opened = picture.and_then(|picture| match large::is_large(picture.dimensions()) {
        true => large::copy_of(file, || open(picture)),
        false => open(picture),
    });
    opened.map_err(|error| format!("{}: {error}", file.display()))
}

/// A picture from the bytes of its file, in exactly this size. A page may have several large ones: they come one after the other.
pub fn read_picture(bytes: &[u8], w: u32, h: u32) -> Result<RgbaImage, String> {
    let picture = closed(ImageReader::new(Cursor::new(bytes)))?;
    let _one = large::is_large(picture.dimensions()).then(large::one_at_a_time);
    Ok(scaled(&open(picture)?, w, h))
}

/// Exactly this size. gpui samples a picture without smaller copies of it, so a big one shown small would shimmer.
pub fn scaled(picture: &DynamicImage, w: u32, h: u32) -> RgbaImage {
    let (w, h) = (w.max(1), h.max(1));
    if (picture.width(), picture.height()) == (w, h) {
        return picture.to_rgba8();
    }
    // A plain average down to twice the size first: the good filter then has a tenth of the work, and nobody sees it.
    if picture.width() >= w * 4 && picture.height() >= h * 4 {
        return picture.thumbnail_exact(w * 2, h * 2).resize_exact(w, h, imageops::FilterType::Lanczos3).to_rgba8();
    }
    picture.resize_exact(w, h, imageops::FilterType::Lanczos3).to_rgba8()
}

/// This size, filled with the middle of the picture.
pub fn filled(picture: &DynamicImage, w: u32, h: u32) -> RgbaImage {
    let (have_w, have_h) = (picture.width().max(1), picture.height().max(1));
    let (w, h) = (w.max(1), h.max(1));
    let zoom = (w as f32 / have_w as f32).max(h as f32 / have_h as f32);
    let cut = |size: u32, have: u32| ((size as f32 / zoom).round() as u32).clamp(1, have);
    let (cut_w, cut_h) = (cut(w, have_w), cut(h, have_h));
    scaled(&picture.crop_imm((have_w - cut_w) / 2, (have_h - cut_h) / 2, cut_w, cut_h), w, h)
}

/// Draws an SVG, whose words may use our faces (`Face::svg`), into a picture of this size: for what gpui cannot draw, words
/// that stand on their side for example. `scale`: pixels for one unit of the SVG.
pub fn draw_svg(svg: &str, w: u32, h: u32, scale: f32) -> Result<RgbaImage, String> {
    let tree = usvg::Tree::from_str(svg, &fonts::svg_options_for(svg)).map_err(|error| error.to_string())?;
    let mut map = tiny_skia::Pixmap::new(w.max(1), h.max(1)).ok_or("a picture without a size")?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut map.as_mut());
    // The colours there are multiplied by their alpha.
    let pixels = map.pixels().iter().flat_map(|pixel| {
        let c = pixel.demultiply();
        [c.red(), c.green(), c.blue(), c.alpha()]
    });
    RgbaImage::from_raw(map.width(), map.height(), pixels.collect()).ok_or_else(|| "a picture of another size".to_owned())
}

/// For `img(..)`. gpui wants blue first.
pub fn to_render(mut picture: RgbaImage) -> Arc<RenderImage> {
    picture.pixels_mut().for_each(|pixel| pixel.0.swap(0, 2));
    Arc::new(RenderImage::new(vec![Frame::new(picture)]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{RgbImage, Rgba, codecs::jpeg::JpegEncoder};

    fn png(picture: &RgbaImage) -> Vec<u8> {
        let mut out = Cursor::new(Vec::new());
        picture.write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    }

    #[test]
    fn pictures_are_read_and_get_their_size() {
        let picture = png(&RgbaImage::from_pixel(400, 200, Rgba([200, 100, 50, 255])));
        for (w, h) in [(400, 200), (200, 100), (20, 10), (1, 1), (600, 90)] {
            let small = read_picture(&picture, w, h).unwrap();
            assert_eq!((small.dimensions(), small.get_pixel(w / 2, h / 2).0), ((w, h), [200, 100, 50, 255]));
        }
        assert!(read_picture(b"not a picture", 5, 5).is_err());
        // Half of a file is an error, or as much of the picture as there is: never the end of the program.
        let _ = read_picture(&picture[..picture.len() / 2], 5, 5);
    }

    #[test]
    fn a_picture_without_room_is_an_error() {
        assert!(has_room(1 << 20) && !has_room(1 << 46) && !has_room(u64::MAX));
        // A file of a few bytes that says it were twelve thousand pixels wide and high.
        let mut file = Vec::new();
        JpegEncoder::new(&mut file).encode_image(&RgbImage::new(8, 8)).unwrap();
        let frame = file.windows(2).position(|pair| pair == [0xFF, 0xC0]).unwrap();
        file[frame + 5..frame + 9].copy_from_slice(&12_000_u16.to_be_bytes().repeat(2));
        assert!(read_picture(&file, 5, 5).unwrap_err().contains("too large"));
    }

    #[test]
    fn covers_are_filled_from_their_middle() {
        // Three stripes; the size wanted is as narrow as the one in the middle.
        let stripes = RgbaImage::from_fn(900, 300, |x, _| Rgba(if (300..600).contains(&x) { [200, 0, 0, 255] } else { [0, 0, 200, 255] }));
        let picture = filled(&DynamicImage::ImageRgba8(stripes), 60, 60);
        assert_eq!(picture.dimensions(), (60, 60));
        assert!(picture.pixels().all(|pixel| pixel.0[0] > 150 && pixel.0[2] < 50));
        // A small cover is enlarged, a tiny one does no harm.
        let small = DynamicImage::ImageRgba8(RgbaImage::from_pixel(2, 1, Rgba([1, 2, 3, 255])));
        assert_eq!(filled(&small, 30, 45).dimensions(), (30, 45));
        assert_eq!(filled(&small, 0, 0).dimensions(), (1, 1));
        assert_eq!(to_render(filled(&small, 1, 1)).as_bytes(0), Some(&[3, 2, 1, 255][..]));
    }

    #[test]
    fn drawings_keep_their_colours() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="4"><rect width="5" height="4" fill="#C86432"/></svg>"##;
        let picture = draw_svg(svg, 20, 8, 2.).unwrap();
        assert_eq!((picture.get_pixel(3, 3).0, picture.get_pixel(15, 3).0[3]), ([200, 100, 50, 255], 0));
        assert!(draw_svg("no drawing", 5, 5, 1.).is_err());
    }
}
