//! Independent viewport pagination. Coordinates are Unicode scalars, including
//! one U+FFFC for each embedded illustration; never Android split offsets.
use crate::books::Chapter;
use eframe::egui::{self, Color32, FontId, Painter, Pos2, Rect, TextureHandle, Vec2};
use std::collections::BTreeMap;

pub fn texture(
    ctx: &egui::Context,
    cache: &mut BTreeMap<String, Option<TextureHandle>>,
    data: &str,
) -> Option<TextureHandle> {
    use base64::Engine;
    let key = crate::books::digest(data.as_bytes());
    cache
        .entry(key.clone())
        .or_insert_with(|| {
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(data)
                .ok()?;
            let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
                .with_guessed_format()
                .ok()?;
            let mut limits = image::Limits::default();
            limits.max_image_width = Some(12000);
            limits.max_image_height = Some(12000);
            limits.max_alloc = Some(128 * 1024 * 1024);
            reader.limits(limits);
            let img = reader.decode().ok()?.thumbnail(1600, 1600).to_rgba8();
            let size = [img.width() as usize, img.height() as usize];
            Some(ctx.load_texture(
                key,
                egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw()),
                egui::TextureOptions::LINEAR,
            ))
        })
        .clone()
}

fn galley(
    ui: &egui::Ui,
    text: String,
    font: FontId,
    width: f32,
    ink: Color32,
    heading: usize,
) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = width;
    let body = egui::TextFormat {
        font_id: font.clone(),
        color: ink,
        line_height: Some(font.size * 1.5),
        ..Default::default()
    };
    // The first `heading` characters are the chapter heading: set larger.
    let split = text
        .char_indices()
        .nth(heading)
        .map_or(text.len(), |(byte, _)| byte);
    if split > 0 && heading > 0 {
        let mut title = body.clone();
        title.font_id.size = font.size * 1.3;
        title.line_height = Some(font.size * 1.3 * 1.35);
        job.append(&text[..split], 0., title);
        job.append(&text[split..], 0., body);
    } else {
        job.append(&text, 0., body);
    }
    ui.fonts(|f| f.layout_job(job))
}

/// Length of the chapter heading when the text opens with it.
fn heading_len(chapter: &Chapter, chars: &[char]) -> usize {
    let line = chars.iter().take_while(|c| **c != '\n').count();
    let title = chapter.title.trim();
    if line > 0 && line <= 160 && chars[..line].iter().copied().eq(title.chars()) {
        line
    } else {
        0
    }
}

enum Piece {
    Text(Pos2, std::sync::Arc<egui::Galley>),
    Image(Rect, TextureHandle),
    Missing(Rect),
}

pub struct Page {
    pub end: usize,
    pieces: Vec<Piece>,
}

impl Page {
    pub fn paint(&self, painter: &Painter, origin: Pos2, ink: Color32, opacity: f32) {
        let tint = ink.gamma_multiply(opacity);
        for piece in &self.pieces {
            match piece {
                Piece::Text(pos, text) => painter.galley_with_override_text_color(
                    *pos + origin.to_vec2(),
                    text.clone(),
                    tint,
                ),
                Piece::Image(rect, texture) => {
                    painter.image(
                        texture.id(),
                        rect.translate(origin.to_vec2()),
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.)),
                        Color32::WHITE.gamma_multiply(opacity),
                    );
                }
                Piece::Missing(rect) => {
                    painter.text(
                        rect.center() + origin.to_vec2(),
                        egui::Align2::CENTER_CENTER,
                        "[Изображение недоступно]",
                        FontId::proportional(13.),
                        tint,
                    );
                }
            }
        }
    }
}

pub fn layout_page(
    ui: &egui::Ui,
    size: Vec2,
    chapter: &Chapter,
    chars: &[char],
    start: usize,
    font: &FontId,
    ink: Color32,
    textures: &mut BTreeMap<String, Option<TextureHandle>>,
    record: bool,
) -> Page {
    let mut pieces = Vec::new();
    let mut pos = start.min(chars.len());
    let mut y = 0.;
    let line_height = font.size * 1.5;
    let leading = chars[pos..]
        .iter()
        .take_while(|c| c.is_whitespace())
        .count();
    if chars.get(pos + leading) == Some(&'\u{fffc}') {
        pos += leading;
    }
    while pos < chars.len() && y + line_height <= size.y {
        if chars[pos] == '\u{fffc}' {
            let image = chapter.images.iter().find(|im| im.offset == pos);
            let tex = image.and_then(|im| texture(ui.ctx(), textures, &im.data));
            let native = tex
                .as_ref()
                .map(|t| t.size_vec2())
                .unwrap_or(Vec2::new(size.x, 80.));
            let scale = (size.x / native.x).min((size.y - 8.) / native.y).min(1.);
            let image_size = native * scale;
            if y + image_size.y > size.y && y > 0. {
                break;
            }
            if record {
                let rect =
                    Rect::from_min_size(Pos2::new((size.x - image_size.x) / 2., y), image_size);
                pieces.push(match tex {
                    Some(tex) => Piece::Image(rect, tex),
                    None => Piece::Missing(rect),
                });
            }
            pos += 1;
            if chars[pos..].iter().all(|c| c.is_whitespace()) {
                pos = chars.len();
                break;
            }
            y += image_size.y + 8.;
            continue;
        }
        // Lay out only as much text as can plausibly fill the remaining page.
        // If narrow glyphs fit the whole chunk, extend it before using its breaks.
        let mut length = (((size.y - y) / line_height + 2.) * size.x / font.size * 3.)
            .ceil()
            .max(160.) as usize;
        let title = if pos == 0 { heading_len(chapter, chars) } else { 0 };
        let (full, count, until) = loop {
            let cap = pos.saturating_add(length).min(chars.len());
            let until = chars[pos..cap]
                .iter()
                .position(|c| *c == '\u{fffc}')
                .map_or(cap, |n| pos + n);
            let full = galley(
                ui,
                chars[pos..until].iter().collect(),
                font.clone(),
                size.x,
                ink,
                title.min(until - pos),
            );
            let count: usize = full
                .rows
                .iter()
                .take_while(|r| y + r.rect.bottom() <= size.y + 0.1)
                .map(|r| r.char_count_including_newline())
                .sum();
            let count = count.min(until - pos);
            if count < until - pos
                || until < cap
                || cap == chars.len()
                || chars.get(until) == Some(&'\u{fffc}')
            {
                break (full, count, until);
            }
            length = length.saturating_mul(2);
        };
        if count == 0 {
            break;
        }
        let complete = pos + count == until;
        if record {
            let shown = if complete {
                full.clone()
            } else {
                galley(
                    ui,
                    chars[pos..pos + count].iter().collect(),
                    font.clone(),
                    size.x,
                    ink,
                    title.min(count),
                )
            };
            pieces.push(Piece::Text(Pos2::new(0., y), shown));
        }
        pos += count;
        if !complete {
            break;
        }
        y += full.size().y;
    }
    // The blank line between paragraphs belongs to the page that ends there,
    // so no page (and no saved position) starts with an empty row.
    while chars.get(pos) == Some(&'\n') {
        pos += 1;
    }
    Page { end: pos, pieces }
}

pub fn remaining_words(chapter: &Chapter, offset: usize) -> usize {
    let byte = chapter
        .text
        .char_indices()
        .nth(offset)
        .map_or(chapter.text.len(), |(byte, _)| byte);
    words(&chapter.text[byte..])
}

pub fn words(text: &str) -> usize {
    text.split_whitespace().filter(|s| *s != "\u{fffc}").count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_page_image_fits_with_surrounding_markup_whitespace() {
        use base64::Engine;
        let mut png = std::io::Cursor::new(Vec::new());
        image::DynamicImage::new_rgb8(200, 300)
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        let chapter = Chapter {
            title: "Обложка".into(),
            text: "\n    \u{fffc}\n  ".into(),
            images: vec![crate::books::Illustration {
                offset: 5,
                data: base64::engine::general_purpose::STANDARD.encode(png.into_inner()),
                alt: "Обложка".into(),
            }],
            anchors: Default::default(),
        };
        let mut cache = BTreeMap::new();
        let ctx = egui::Context::default();
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let end = layout_page(
                    ui,
                    Vec2::new(200., 150.),
                    &chapter,
                    &chapter.text.chars().collect::<Vec<_>>(),
                    0,
                    &FontId::proportional(21.),
                    Color32::BLACK,
                    &mut cache,
                    false,
                )
                .end;
                assert_eq!(end, chapter.text.chars().count());
                assert!(cache.values().any(Option::is_some));
            });
        });
    }

    #[test]
    fn image_not_a_word() {
        let c = Chapter {
            title: "x".into(),
            text: "Один два \u{fffc} три".into(),
            images: vec![],
            anchors: Default::default(),
        };
        assert_eq!(remaining_words(&c, 0), 3);
        assert_eq!(remaining_words(&c, 9), 1);
    }
    #[test]
    fn viewport_pagination_reaches_exact_end() {
        let ctx = egui::Context::default();
        let chapter = Chapter {
            title: "x".into(),
            text: "Привет мир.\n\nСледующая строка текста. ".repeat(80),
            images: vec![],
            anchors: Default::default(),
        };
        let len = chapter.text.chars().count();
        let mut cache = BTreeMap::new();
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let size = Vec2::new(310., 350.);
                let chars: Vec<_> = chapter.text.chars().collect();
                let font = FontId::proportional(21.);
                let mut offset = 0;
                let mut pages = 0;
                while offset < len {
                    let end = layout_page(
                        ui,
                        size,
                        &chapter,
                        &chars,
                        offset,
                        &font,
                        Color32::BLACK,
                        &mut cache,
                        false,
                    )
                    .end;
                    assert!(end > offset, "pagination stalled at {offset}");
                    assert!(end <= len);
                    offset = end;
                    pages += 1;
                    assert!(pages < 100);
                }
                assert_eq!(offset, len);
                assert!(pages > 2);
            });
        });
    }
}
