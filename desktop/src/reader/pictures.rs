//! Pictures of the open book: decoded off the main thread to exactly the size they are shown at, and freed when they were not
//! seen for a while.
use super::{source::Texts, vector};
use crate::ui::{read_picture, to_render};
use gpui::*;
use image::RgbaImage;
use std::{cell::RefCell, collections::HashMap, rc::Rc, sync::Arc, time::Duration};

/// Pictures that stay ready. One for a whole page of a large window takes four megabytes.
const KEPT: usize = 8;
const THUMBNAILS: usize = 24;
const PREVIEW: &str = "\0preview:";

struct Slot {
    /// In device pixels.
    size: (u32, u32),
    ready: Option<Arc<RenderImage>>,
    /// Asked for in this size and not there yet.
    coming: Option<(u32, u32)>,
    broken: bool,
    used: u64,
}

struct Shelf {
    texts: Option<Arc<Texts>>,
    slots: HashMap<String, Slot>,
    clock: u64,
    /// Pixels of the screen for one of the window.
    dots: f32,
}

/// Shared by all pages of the open book.
#[derive(Clone)]
pub struct Pictures(Rc<RefCell<Shelf>>);

impl Default for Pictures {
    fn default() -> Self {
        Self(Rc::new(RefCell::new(Shelf { texts: None, slots: HashMap::new(), clock: 0, dots: 1. })))
    }
}

impl Pictures {
    /// Another book: the pictures of the last one are thrown away.
    pub fn open(&self, texts: Option<Arc<Texts>>, cx: &mut App) {
        let old = {
            let mut shelf = self.0.borrow_mut();
            shelf.texts = texts;
            std::mem::take(&mut shelf.slots)
        };
        for image in old.into_values().filter_map(|slot| slot.ready) {
            cx.drop_image(image, None);
        }
    }

    /// The picture in this size, or in the size it had a moment ago: then the right one is on its way.
    pub fn get(&self, file: &str, size: (u32, u32), view: EntityId, cx: &mut App) -> Option<Arc<RenderImage>> {
        self.fetch(file, file, size, view, cx)
    }

    /// The same picture larger, beside the one on the page: all of it in the window, or `near`, where only a part of it has room.
    pub fn get_large(&self, file: &str, near: bool, size: (u32, u32), view: EntityId, cx: &mut App) -> Option<Arc<RenderImage>> {
        self.fetch(&format!("{file} {}", if near { "near" } else { "large" }), file, size, view, cx)
    }

    pub fn thumbnail(&self, file: &str, size: (u32, u32), view: EntityId, cx: &mut App) -> Option<Arc<RenderImage>> {
        self.fetch(&format!("{PREVIEW}{file}"), file, size, view, cx)
    }

    pub fn thumbnail_broken(&self, file: &str) -> bool {
        self.broken(&format!("{PREVIEW}{file}"))
    }

    pub fn large_broken(&self, file: &str) -> bool {
        self.broken(&format!("{file} large"))
    }

    fn fetch(&self, name: &str, file: &str, size: (u32, u32), view: EntityId, cx: &mut App) -> Option<Arc<RenderImage>> {
        let mut shelf = self.0.borrow_mut();
        shelf.clock += 1;
        let clock = shelf.clock;
        let texts = shelf.texts.clone()?;
        let slot = shelf.slots.entry(name.to_owned()).or_insert(Slot { size: (0, 0), ready: None, coming: None, broken: false, used: 0 });
        slot.used = clock;
        if slot.broken || slot.size == size || slot.coming == Some(size) || size.0 == 0 || size.1 == 0 {
            return slot.ready.clone();
        }
        // While a window is being resized every frame asks for another size: only the last one is made.
        let wait = if slot.ready.is_some() {
            180
        } else if name.starts_with(PREVIEW) {
            60
        } else {
            0
        };
        slot.coming = Some(size);
        let (ready, this, name, file) = (slot.ready.clone(), self.clone(), name.to_owned(), file.to_owned());
        drop(shelf);
        cx.spawn(async move |cx| {
            cx.background_executor().timer(Duration::from_millis(wait)).await;
            let source = Arc::downgrade(&texts);
            let wanted = |this: &Self| {
                let shelf = this.0.borrow();
                shelf.texts.as_ref().is_some_and(|book| Arc::as_ptr(book) == source.as_ptr())
                    && shelf.slots.get(&name).is_some_and(|slot| slot.coming == Some(size))
            };
            if !wanted(&this) {
                return;
            }
            let made = cx.background_spawn(async move { made(&texts.picture(&file, size.0.max(size.1))?, size).map(to_render) }).await;
            if !wanted(&this) {
                return;
            }
            cx.update(|cx| {
                this.arrived(&name, size, made, cx);
                cx.notify(view);
            });
        })
        .detach();
        ready
    }

    fn arrived(&self, name: &str, size: (u32, u32), made: Result<Arc<RenderImage>, String>, cx: &mut App) {
        let mut gone = Vec::new();
        {
            let mut shelf = self.0.borrow_mut();
            let Some(slot) = shelf.slots.get_mut(name) else { return };
            slot.coming = None;
            match made {
                Ok(picture) => {
                    gone.extend(slot.ready.replace(picture));
                    slot.size = size;
                }
                Err(error) => {
                    eprintln!("picture of a book: {error}");
                    slot.broken = true;
                }
            }
            let preview = name.starts_with(PREVIEW);
            let limit = if preview { THUMBNAILS } else { KEPT };
            let same = |name: &str| name.starts_with(PREVIEW) == preview;
            while shelf.slots.keys().filter(|name| same(name)).count() > limit {
                let Some(oldest) =
                    shelf.slots.iter().filter(|(name, _)| same(name)).min_by_key(|(_, slot)| slot.used).map(|(name, _)| name.clone())
                else {
                    break;
                };
                gone.extend(shelf.slots.remove(&oldest).and_then(|slot| slot.ready));
            }
        }
        for image in gone {
            cx.drop_image(image, None);
        }
    }

    /// No picture that was asked for is still on its way.
    pub fn ready(&self) -> bool {
        self.0.borrow().slots.values().all(|slot| slot.coming.is_none())
    }

    /// The factor of the screen that the pages are shown on.
    pub fn see(&self, dots: f32) {
        self.0.borrow_mut().dots = dots;
    }

    pub fn dots(&self) -> f32 {
        self.0.borrow().dots
    }

    pub fn broken(&self, file: &str) -> bool {
        self.0.borrow().slots.get(file).is_some_and(|slot| slot.broken)
    }

    /// Bytes of the ready pictures.
    pub fn bytes(&self) -> usize {
        self.0.borrow().slots.values().filter(|slot| slot.ready.is_some()).map(|slot| slot.size.0 as usize * slot.size.1 as usize * 4).sum()
    }
}

fn made(bytes: &[u8], (w, h): (u32, u32)) -> Result<RgbaImage, String> {
    let mut picture = if vector::is_vector(bytes) { vector::drawn(bytes, (w, h))? } else { read_picture(bytes, w, h)? };
    lay_on_paper(&mut picture);
    Ok(picture)
}

/// A dark drawing without a ground of its own was made for white paper and would be lost on a dark page.
fn lay_on_paper(picture: &mut RgbaImage) {
    const PAPER: [f32; 3] = [232., 227., 214.];
    let (mut clear, mut seen, mut light) = (0u64, 0u64, 0f64);
    for p in picture.pixels() {
        let [r, g, b, a] = p.0.map(|v| v as f64);
        clear += (a < 250.) as u64;
        if a > 100. {
            seen += 1;
            light += (0.3 * r + 0.6 * g + 0.1 * b) / 255.;
        }
    }
    let all = picture.width() as u64 * picture.height() as u64;
    if clear * 50 < all || seen == 0 || light / seen as f64 > 0.42 {
        return;
    }
    for p in picture.pixels_mut() {
        let a = p.0[3] as f32 / 255.;
        for (v, paper) in p.0.iter_mut().zip(PAPER) {
            *v = (*v as f32 * a + paper * (1. - a)).round() as u8;
        }
        p.0[3] = 255;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // `gpui::*` has a `test` of its own that calls itself for ever.
    use core::prelude::v1::test;

    fn png(picture: RgbaImage) -> Vec<u8> {
        let mut out = std::io::Cursor::new(Vec::new());
        picture.write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    }

    #[test]
    fn dark_lines_without_a_ground_get_paper() {
        let lines = |ink: u8| {
            RgbaImage::from_fn(30, 30, |x, _| if x % 10 == 0 { image::Rgba([ink, ink, ink, 255]) } else { image::Rgba([0, 0, 0, 0]) })
        };
        let dark = made(&png(lines(10)), (30, 30)).unwrap();
        assert_eq!((dark.get_pixel(5, 5).0[3], dark.get_pixel(5, 5).0[0]), (255, 232));
        let light = made(&png(lines(240)), (30, 30)).unwrap();
        assert_eq!(light.get_pixel(5, 5).0[3], 0);
    }
}
