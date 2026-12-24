//! A small menu: what a `Layer` opened with the right button of the mouse shows. Colours and type come from the screen.
use super::{Face, fonts::Typeface, px, shade, sign};
use gpui::{prelude::*, *};
use std::rc::Rc;

#[derive(Clone)]
pub struct MenuLook {
    pub face: Face,
    pub weight: f32,
    pub size: f32,
    pub ink: Hsla,
    /// Shortcuts, and lines that cannot be chosen now.
    pub faint: Hsla,
    pub ground: Hsla,
    /// Behind the line under the mouse.
    pub under: Hsla,
    pub edge: Hsla,
    pub radius: f32,
}

type Act = Rc<dyn Fn(&mut Window, &mut App)>;

#[derive(Clone)]
enum Kind {
    Line { label: SharedString, icon: Option<&'static str>, hint: SharedString, on: bool, lamp: Option<Hsla>, act: Act },
    Gap,
    Head(SharedString),
}

/// One line of a menu.
#[derive(Clone)]
pub struct Item(Kind);

impl Item {
    /// `act` also has to close the layer.
    pub fn new(label: impl Into<SharedString>, act: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        Self(Kind::Line { label: label.into(), icon: None, hint: SharedString::default(), on: true, lamp: None, act: Rc::new(act) })
    }

    /// A thin line between two groups.
    pub fn gap() -> Self {
        Self(Kind::Gap)
    }

    /// What the menu is about: quiet words over its lines, nothing to press.
    pub fn head(words: impl Into<SharedString>) -> Self {
        Self(Kind::Head(words.into()))
    }

    /// A sign before the words, drawn on a grid of 20.
    pub fn icon(mut self, d: &'static str) -> Self {
        if let Kind::Line { icon, .. } = &mut self.0 {
            *icon = Some(d);
        }
        self
    }

    /// The key that does the same.
    pub fn hint(mut self, keys: impl Into<SharedString>) -> Self {
        if let Kind::Line { hint, .. } = &mut self.0 {
            *hint = keys.into();
        }
        self
    }

    /// A small lamp of this colour at its end: of several lines this one is chosen.
    pub fn lamp(mut self, colour: Option<Hsla>) -> Self {
        if let Kind::Line { lamp, .. } = &mut self.0 {
            *lamp = colour;
        }
        self
    }

    pub fn on(mut self, possible: bool) -> Self {
        if let Kind::Line { on, .. } = &mut self.0 {
            *on = possible;
        }
        self
    }
}

pub fn menu(look: &MenuLook, items: Vec<Item>) -> Div {
    let signs = items.iter().any(|item| matches!(item.0, Kind::Line { icon: Some(_), .. }));
    let line = (look.size * 1.3).round();
    let row = |(index, Item(kind)): (usize, Item)| match kind {
        Kind::Gap => div().h(px(1.)).mx(px(10.)).my(px(4.)).bg(look.edge).into_any_element(),
        Kind::Head(words) => {
            let words = div().max_w(px(260.)).truncate().text_size(px(look.size - 1.)).child(words);
            div().px(px(12.)).pt(px(6.)).pb(px(3.)).flex().text_color(look.faint).child(words).into_any_element()
        }
        Kind::Line { label, icon, hint, on, lamp, act } => {
            let under = look.under;
            div()
                .id(index)
                .h(px(line + 12.))
                .px(px(12.))
                .rounded(px((look.radius - 4.).max(0.)))
                .flex()
                .items_center()
                .gap(px(10.))
                .text_color(if on { look.ink } else { look.faint })
                .children(signs.then(|| div().size(px(18.)).flex_none().children(icon.map(|d| sign(d, 18., 1.5)))))
                .child(div().flex_1().whitespace_nowrap().child(label))
                .child(div().pl(px(18.)).text_color(look.faint).child(hint))
                .children(lamp.map(|lamp| div().size(px(5.)).flex_none().rounded(px(2.5)).bg(lamp)))
                .when(on, |row| row.cursor_pointer().hover(move |s| s.bg(under)).on_click(move |_, window, cx| act(window, cx)))
                .into_any_element()
        }
    };
    div()
        .min_w(px(180.))
        .p(px(4.))
        .rounded(px(look.radius))
        .bg(look.ground)
        .border_1()
        .border_color(look.edge)
        .shadow(vec![BoxShadow::new(gpui::px(0.), px(6.), shade(0.45)).blur_radius(px(12.))])
        .flex()
        .flex_col()
        .children(items.into_iter().enumerate().map(row).collect::<Vec<_>>())
        .typeface(look.face, look.weight, look.size, line)
}
