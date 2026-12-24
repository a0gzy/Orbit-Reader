//! Faces of this Windows in which a book can be read.
use gpui::{Font, SharedString, TextSystem, font, px};

/// Those that are made for long texts, the finest first; the last ones are without serifs. Offered is what is there and has Russian letters.
const GOOD: [&str; 17] = [
    "Georgia",
    "Cambria",
    "Constantia",
    "Palatino Linotype",
    "Sitka Text",
    "Book Antiqua",
    "Garamond",
    "Century Schoolbook",
    "Bookman Old Style",
    "Times New Roman",
    "Candara",
    "Corbel",
    "Calibri",
    "Segoe UI",
    "Verdana",
    "Trebuchet MS",
    "Tahoma",
];

/// A letter that a face does not have is a box, as wide as every other one: a narrow and a wide letter tell whether it knows them.
fn is_russian(system: &TextSystem, family: &str) -> bool {
    let id = system.resolve_font(&Font { ..font(family.to_owned()) });
    let wide = |letter: char| system.advance(id, px(100.), letter).map(|size| f32::from(size.width)).unwrap_or(0.);
    let (narrow, broad) = (wide('\u{433}'), wide('\u{448}'));
    narrow > 0. && broad > narrow + 5.
}

/// Asks Windows, which takes some milliseconds: for the background.
pub fn of_this_windows(system: &TextSystem) -> Vec<SharedString> {
    let there = system.all_font_names();
    let known = |family: &&&str| there.iter().any(|name| name == **family);
    GOOD.iter().filter(known).filter(|family| is_russian(system, family)).map(|family| (*family).into()).collect()
}
