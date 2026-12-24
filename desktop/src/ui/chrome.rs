//! What a window without the frame of the system needs. How it looks is the affair of the screens.
use super::{
    layer::{lifted, order},
    px, thin_sign, win32,
};
use gpui::*;

/// Invisible strip that moves the window: drag it, throw it at an edge of the screen, click it twice. Put it under
/// the controls of the title bar; those need `.occlude()`.
pub fn drag_area(height: f32) -> impl IntoElement {
    div().absolute().top_0().left_0().w_full().h(px(height)).window_control_area(WindowControlArea::Drag)
}

/// How the buttons of the window look.
#[derive(Clone, Copy)]
pub struct Caption {
    pub width: f32,
    pub height: f32,
    /// Size of the signs.
    pub glyph: f32,
    pub ink: Hsla,
    /// Behind a button under the mouse; that of "close" is always red.
    pub under: Hsla,
}

/// Minimise, maximise, close. They stay above every layer, so the window can always be closed.
pub fn caption_buttons(look: Caption, window: &Window) -> impl IntoElement + use<> {
    let whole = window.is_fullscreen();
    let button = |id: &'static str, area: WindowControlArea, d: &'static str, under: Hsla, ink: Hsla| {
        let button = div()
            .id(id)
            .w(px(look.width))
            .h(px(look.height))
            .flex()
            .items_center()
            .justify_center()
            .occlude()
            .text_color(look.ink)
            .hover(move |s| s.bg(under).text_color(ink))
            .active(move |s| s.bg(under.opacity(under.a * 0.7)))
            .child(thin_sign(d, look.glyph));
        // Windows itself presses these buttons, which also gives the choice of places when the mouse rests on
        // "maximise". On the whole screen it does not know them.
        if whole {
            button.on_click(move |_, window, _| match area {
                WindowControlArea::Min => window.minimize_window(),
                WindowControlArea::Close => win32::hwnd(window).into_iter().for_each(win32::close),
                _ => window.toggle_fullscreen(),
            })
        } else {
            button.window_control_area(area)
        }
    };
    let filled = whole || window.is_maximized();
    let size = if filled { "M7.5 7.5V5H15V12.5H12.5M5 7.5H12.5V15H5Z" } else { "M5 5H15V15H5Z" };
    lifted(
        div()
            .flex()
            .flex_none()
            .child(button("minimise", WindowControlArea::Min, "M4.5 10H15.5", look.under, look.ink))
            .child(button("maximise", WindowControlArea::Max, size, look.under, look.ink))
            .child(button("close", WindowControlArea::Close, "M5 5L15 15M15 5L5 15", rgb(0xc42b1c).into(), white())),
        order::CAPTION,
    )
}

/// The hairline that Windows draws around the window, in a colour of the screen.
pub fn edge(window: &Window, colour: u32) {
    if let Some(window) = win32::hwnd(window) {
        win32::border(window, colour);
    }
}
