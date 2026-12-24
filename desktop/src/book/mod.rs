//! What the shelf and the reader both know of a book: its chapters with their titles, places in the text, bookmarks. Plain data
//! and arithmetic, the same words for the model, the reader and the screens.
pub mod contents;
pub mod letters;
mod places;
pub mod titles;

pub use contents::Line;
pub use places::{Chapter, Mark, Measure, Place, minutes, sums};
pub use titles::{Heading, Unit, heading};
