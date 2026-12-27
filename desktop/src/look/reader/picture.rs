//! A picture of the book, large. First all of it as large as the window allows; a press on it, or the wheel, brings it nearer, and then the
//! mouse shows its parts by going there. Another press takes it back, one beside it or Escape closes it.
use super::*;

/// Free room around the whole picture, and how much nearer it comes.
const EDGE: f32 = 60.;
const NEARER: f32 = 2.4;
/// Less than this is not worth a press.
const WORTH: f32 = 1.15;
/// A layer keeps this distance from the edges of the window; the picture in it does not.
const LAYER: f32 = 8.;

/// How somebody looks at the open picture.
pub struct Looking {
    /// Only previews opened from Contents return to the grid.
    pub index: Option<usize>,
    /// 0 the whole picture, 1 near.
    pub near: Ease,
    /// The part of the window where the mouse is, 0 to 1 in both directions: the same part of the picture is seen.
    pub x: Glide,
    pub y: Glide,
}

impl Default for Looking {
    fn default() -> Self {
        let glide = || Glide::new(0.5, 10.).grain(0.0005);
        Self { index: None, near: Ease::new(0.).time(Duration::from_millis(280)).curve(curve::both), x: glide(), y: glide() }
    }
}

/// Left edge, top, width and height of a picture of this size. A side that is longer than the window shows the part that is looked at.
fn place((w, h): (f32, f32), looks: (f32, f32), room: Room) -> [f32; 4] {
    let along = |own: f32, whole: f32, share: f32| if own <= whole { (whole - own) / 2. } else { (whole - own) * share };
    [along(w, room.w, looks.0), along(h, room.h, looks.1), w, h]
}

impl Reading {
    pub fn preview(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(items) = self.kit.reader.read(cx).gallery() else { return };
        let Some(item) = items.get(index) else { return };
        self.looking = Looking { index: Some(index), ..Looking::default() };
        self.layer.open(Open::Picture(item.file.clone()), Spot::Middle, window, cx);
        cx.notify();
    }

    pub fn dismiss_picture(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(index) = self.looking.index.take() {
            self.layer.open(Open::Pictures, Spot::Above, window, cx);
            self.tall.set(self.list_height(&Open::Pictures, cx));
            self.reveal_picture(index);
            cx.notify();
        } else {
            self.close(window, cx);
        }
    }

    pub fn picture_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !matches!(self.layer.get(), Some(Open::Picture(_))) {
            return;
        }
        let Some(index) = self.looking.index else { return };
        match event.keystroke.key.as_str() {
            "left" if index > 0 => self.preview(index - 1, window, cx),
            "right" => self.preview(index + 1, window, cx),
            _ => return,
        }
        cx.stop_propagation();
    }

    fn picture_controls(&self, cx: &Context<Self>) -> Option<Div> {
        let index = self.looking.index?;
        let items = self.kit.reader.read(cx).gallery()?;
        let place = items.get(index)?.place;
        let paper = self.paper.at;
        let arrow = |forward: bool| {
            let button = paper.round(if forward { "next-picture" } else { "previous-picture" }, if forward { AFTER } else { BEFORE }, 42.);
            let next = if forward { Some(index + 1) } else { index.checked_sub(1) };
            match next.filter(|&n| n < items.len()) {
                Some(n) => button.on_click(cx.listener(move |this, _, window, cx| this.preview(n, window, cx))),
                None => button.opacity(0.35),
            }
        };
        let back = paper
            .press("to-grid")
            .h(px(42.))
            .px(px(14.))
            .rounded(px(20.))
            .gap(px(7.))
            .child(glyph(BEFORE, 18.))
            .child(say(600., 15., 20., t("reader.pictures")))
            .on_click(cx.listener(|this, _, window, cx| this.dismiss_picture(window, cx)));
        let go = paper
            .press("to-picture")
            .h(px(42.))
            .rounded(px(20.))
            .px(px(14.))
            .bg(paper.well)
            .text_color(paper.title)
            .child(say(600., 15., 20., t("reader.picture.place")))
            .on_click(cx.listener(move |this, _, window, cx| this.jump(place, window, cx)));
        let count = say(600., 16., 21., format!("{} / {}", index + 1, items.len()));
        let controls = div()
            .id("picture-controls")
            .flex()
            .items_center()
            .gap(px(10.))
            .px(px(6.))
            .h(px(52.))
            .rounded(px(26.))
            .bg(paper.shelf)
            .text_color(paper.text)
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(back)
            .child(arrow(false))
            .child(count)
            .child(arrow(true))
            .child(go);
        Some(at(0., room().h - 68.).w_full().flex().justify_center().child(controls))
    }

    /// The picture in the whole window, wherever it is on its way.
    pub fn large_picture(&self, file: &str, window: &Window, cx: &mut Context<Self>) -> Div {
        let all = div().relative().w(px(room().w - 2. * LAYER)).h(px(room().h - 2. * LAYER));
        let whole = size(room().w - 2. * EDGE, room().h - 2. * EDGE);
        let reader = self.kit.reader.read(cx);
        let Some(fitted) = reader.picture_size(file, whole).filter(|_| !reader.picture_broken(file)) else {
            return all
                .flex()
                .items_center()
                .justify_center()
                .text_color(white())
                .child(say(600., 18., 24., t("reader.picture.broken")))
                .children(self.picture_controls(cx));
        };
        // The file is as large as it is: a small drawing does not come nearer.
        let most = size(fitted.width * NEARER, fitted.height * NEARER);
        let near = self.kit.reader.read(cx).picture_size(file, most).filter(|near| near.width / fitted.width >= WORTH);
        let looks = (self.looking.x.at, self.looking.y.at);
        let small = place((fitted.width, fitted.height), looks, room());
        let large = near.map(|near| place((near.width, near.height), looks, room()));
        let [x, y, w, h] = small.mix(large.unwrap_or(small), self.looking.near.at);
        let comes = near.filter(|_| self.looking.near.target() > 0.);
        // The nearer one is made when it is wanted; until then the other one is stretched.
        let picture = self.kit.reader.update(cx, |reader, cx| {
            let fitting = reader.picture(file, fitted, false, window, cx);
            comes.and_then(|near| reader.picture(file, near, true, window, cx)).or(fitting)
        });
        let can = large.is_some();
        let on = move |at: Point<Pixels>| (x..x + w).contains(&design(at.x)) && (y..y + h).contains(&design(at.y));
        let press = cx.listener(move |this: &mut Self, event: &MouseDownEvent, window, cx| {
            if on(event.position) && can {
                this.look_nearer(this.looking.near.target() == 0., event.position, cx);
            } else {
                this.dismiss_picture(window, cx);
            }
        });
        let look = cx.listener(|this: &mut Self, event: &MouseMoveEvent, _, cx| {
            if this.looking.near.target() > 0. {
                this.look_at(event.position);
                cx.notify();
            }
        });
        let wheel = cx.listener(move |this: &mut Self, event: &ScrollEvent, window, cx| {
            let up = match event.delta {
                ScrollDelta::Lines(lines) => lines.y,
                ScrollDelta::Pixels(way) => f32::from(way.y),
            };
            match up > 0. {
                true if can => this.look_nearer(true, event.position, cx),
                false if this.looking.near.target() > 0. => this.look_nearer(false, event.position, cx),
                _ => {}
            }
            if up < 0. && !can {
                this.dismiss_picture(window, cx);
            }
            cx.stop_propagation();
        });
        let picture = picture.map(|picture| img(picture).object_fit(ObjectFit::Fill).size_full().rounded(px(4.)));
        all.child(at(x - LAYER, y - LAYER).w(px(w)).h(px(h)).cursor_pointer().children(picture))
            .children(self.picture_controls(cx))
            .on_mouse_down(MouseButton::Left, press)
            .on_mouse_move(look)
            .on_scroll(wheel)
    }

    fn look_at(&mut self, at: Point<Pixels>) {
        // A little before the edges of the window the edges of the picture are there.
        let share = |at: f32, whole: f32| ((at / whole - 0.08) / 0.84).clamp(0., 1.);
        self.looking.x.to(share(design(at.x), room().w));
        self.looking.y.to(share(design(at.y), room().h));
    }

    fn look_nearer(&mut self, near: bool, at: Point<Pixels>, cx: &mut Context<Self>) {
        if near && self.looking.near.at <= 0. {
            // What was pressed comes nearer, not the middle first.
            self.look_at(at);
            let (x, y) = (self.looking.x.target, self.looking.y.target);
            self.looking.x.set(x);
            self.looking.y.set(y);
        }
        self.looking.near.to(if near { 1. } else { 0. });
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // gpui has a macro of the same name.
    use std::prelude::v1::test;

    #[test]
    fn a_large_picture_shows_the_part_under_the_mouse() {
        let room = Room { w: 1440., h: 900. };
        // Smaller than the window it stands in the middle wherever the mouse is.
        assert_eq!(place((400., 300.), (0.9, 0.1), room), [520., 300., 400., 300.]);
        // At the edges of the window are the edges of the picture.
        assert_eq!(place((2440., 1500.), (0., 1.), room), [0., -600., 2440., 1500.]);
        assert_eq!(place((2440., 800.), (0.5, 0.5), room), [-500., 50., 2440., 800.]);
    }
}
