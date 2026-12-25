//! Parts of the interface that know nothing of books: sizes, type, movement, layers, lists, fields, the window.
//! A screen takes everything it needs, also from gpui, with `use crate::ui::prelude::*;`. There `px` is ours: all
//! numbers are pixels of the sketch, 1440 x 900.

pub mod chrome;
pub mod clock;
pub mod drawing;
pub mod field;
pub mod fonts;
pub mod large;
pub mod layer;
mod line;
pub mod menu;
pub mod meter;
pub mod motion;
mod note;
pub mod numbers;
pub mod pixels;
pub mod scale;
pub mod scroll;
pub mod scrub;
mod shade;
pub mod text;
pub mod win32;

pub use chrome::{Caption, caption_buttons, drag_area};
pub use clock::{now, rest, since};
use drawing::thin_sign;
pub use drawing::{Drawing, arc, circle, icon_on, polar, pt, sign, sign_on};
pub use field::{Field, FieldEvent, FieldLook, clipboard};
pub use fonts::{Face, Fitted, Typeface, soft_edges, words};
pub use layer::{Close, Edge, Frame, Layer, Popover, Spot, above, awake, popover, tip};
pub use menu::{Item, MenuLook, menu};
pub use motion::{Ease, Glide, Mix, Moves, curve, step, still};
pub use note::Note;
pub use pixels::{NO_ROOM, draw_svg, filled, open_picture, read_picture, scaled, to_render};
pub use scale::{Room, design, picture_scale, px, room, scale};
pub use scroll::{Bar, Scroll, bar, rows, strip};
pub use scrub::{Phase, Scrub, ScrubArea, scrub};
pub use shade::{day, set_day, shade};
pub use text::{counted, fill, listed, pick, plural, plural_with, sentence, t};

/// A box at a place of its parent.
pub fn at(x: f32, y: f32) -> gpui::Div {
    use gpui::Styled;
    gpui::div().absolute().left(px(x)).top(px(y))
}

pub mod prelude {
    pub use super::*;
    pub use gpui::{prelude::*, *};
    // Both sides have these; ours are meant.
    pub use super::{fill, px};
    // And this one is meant to be that of Rust: gpui has a macro of the same name.
    #[cfg(test)]
    pub use std::prelude::v1::test;
}
