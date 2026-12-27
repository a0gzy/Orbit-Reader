//! Design units. The sketches are 1440 x 900; every number in the program is one of their pixels, and one scale
//! turns it into pixels of the screen. What a window has more than the sketch comes as room, never as less.
use gpui::Pixels;
use std::cell::Cell;

/// Size of the window in design units: always at least 1440 wide and 900 high.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Room {
    pub w: f32,
    pub h: f32,
}

/// The size of the sketches.
pub const SKETCH: Room = Room { w: 1440., h: 900. };
/// The smallest window, three quarters of a sketch.
pub const LEAST: Room = Room { w: 1080., h: 675. };

impl Room {
    /// How much wider than the sketch the window is.
    pub fn wide(self) -> f32 {
        self.w - SKETCH.w
    }

    pub fn high(self) -> f32 {
        self.h - SKETCH.h
    }

    /// A place of the sketch that keeps its distance from the right edge.
    pub fn right(self, x: f32) -> f32 {
        x + self.wide()
    }

    /// The same for the bottom edge.
    pub fn bottom(self, y: f32) -> f32 {
        y + self.high()
    }

    /// A place that stays in the middle.
    pub fn middle(self, x: f32) -> f32 {
        x + self.wide() / 2.
    }
}

#[derive(Clone, Copy)]
struct Now {
    scale: f32,
    room: Room,
    book: Room,
    pictures: f32,
}

thread_local! {
    /// The program has one window. Tests run in threads of their own and start with the size of the sketch.
    static NOW: Cell<Now> = const { Cell::new(Now { scale: 1., room: SKETCH, book: SKETCH, pictures: 1. }) };
}

/// Scale and room of a window of this size in pixels.
pub fn fit(w: f32, h: f32) -> (f32, Room) {
    let scale = (w / SKETCH.w).min(h / SKETCH.h).max(0.05);
    // Division and multiplication may lose the last bit; nobody shall get 1439.9999.
    (scale, Room { w: (w / scale).max(SKETCH.w), h: (h / scale).max(SKETCH.h) })
}

/// Design units to pixels. The only `px` to use: that of gpui does not know the size of the window.
pub fn px(v: f32) -> Pixels {
    gpui::px(v * NOW.get().scale)
}

/// Pixels to design units, for positions of the mouse and measured text.
pub fn design(p: Pixels) -> f32 {
    f32::from(p) / NOW.get().scale
}

pub fn scale() -> f32 {
    NOW.get().scale
}

pub fn room() -> Room {
    NOW.get().room
}

/// The book is typeset for the last ordinary window, even while the screen is filled.
pub fn book_room() -> Room {
    NOW.get().book
}

/// The scale that pictures are cut for: that of the last moment when the window kept its size. While somebody drags
/// its edge, pictures are stretched; a moment after the last movement everybody is asked to draw again.
pub fn picture_scale() -> f32 {
    NOW.get().pictures
}

/// While somebody drags an edge of the window, the scale goes in steps of this size: every other size of letters has to
/// be drawn anew, thirty times as long as moving known ones.
const STEP: f32 = 1. / 32.;

/// Called by the root of the window before anything is laid out. `dragged`: the size changes again and again. True when
/// the size is new.
pub fn follow(w: f32, h: f32, dragged: bool, expanded: bool, reading: bool) -> bool {
    let now = NOW.get();
    let (mut scale, mut room) = fit(w, h);
    if expanded && reading {
        // Fit the complete spread with its margins. Extra space stays outside the book.
        scale = (w / now.book.w).min(h / now.book.h).max(0.05);
        room = Room { w: (w / scale).max(now.book.w), h: (h / scale).max(now.book.h) };
    } else if dragged {
        // Downwards, so there is still never less room than in the sketch.
        scale = (scale / STEP).floor().max(1.) * STEP;
        room = Room { w: w / scale, h: h / scale };
    }
    let book = if expanded { now.book } else { room };
    NOW.set(Now { scale, room, book, ..now });
    (now.scale, now.room, now.book) != (scale, room, book)
}

/// The window keeps its size: pictures may be made for it.
pub fn settle() {
    let now = NOW.get();
    NOW.set(Now { pictures: now.scale, ..now });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn never_less_room_than_the_sketch() {
        for (w, h) in [(1080., 675.), (1440., 900.), (1920., 1032.), (1920., 1080.), (1080., 1000.), (2560., 1392.), (1233., 777.)] {
            let (scale, room) = fit(w, h);
            assert!(room.w >= 1440. && room.h >= 900., "{w} x {h}: {room:?}");
            assert!((room.w - 1440.).abs() < 0.01 || (room.h - 900.).abs() < 0.01, "{w} x {h}: {room:?}");
            assert!((room.w * scale - w).abs() < 0.1 && (room.h * scale - h).abs() < 0.1);
        }
        assert_eq!(fit(1080., 675.).0, 0.75);
        let (scale, room) = fit(1920., 1032.);
        assert!((scale - 1.14667).abs() < 1e-4 && (room.w - 1674.42).abs() < 0.01 && room.h == 900.);
    }

    #[test]
    fn few_sizes_while_the_window_is_dragged() {
        let mut scales = Vec::new();
        for w in (1080..1920).step_by(7) {
            follow(w as f32, w as f32 * 0.5375 + 95., true, false, true);
            let room = room();
            assert!(room.w >= 1439.99 && room.h >= 899.99, "{room:?}");
            assert!((room.w * scale() - w as f32).abs() < 0.01);
            scales.push((scale() * 1000.) as u32);
        }
        scales.dedup();
        assert!(scales.len() <= 16, "{scales:?}");
    }

    #[test]
    fn there_and_back() {
        assert_eq!(px(10.), gpui::px(10.));
        assert!(follow(1920., 1032., false, false, true));
        assert!(!follow(1920., 1032., false, false, true));
        assert!((design(px(123.4)) - 123.4).abs() < 1e-3);
        assert_eq!(picture_scale(), 1.);
        settle();
        assert_eq!(picture_scale(), scale());
        assert!((room().right(1376.) - (room().w - 64.)).abs() < 1e-3);
    }
}
