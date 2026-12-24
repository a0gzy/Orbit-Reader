//! Lists and shelves that glide after the wheel, with a thin scroll bar. All numbers are design units.
//!
//! `Scroll` is the state; it lives in the view and is cheap to clone. `rows` is a list of equal rows of which only the
//! visible ones are made (257 chapters cost as much as 17). `strip` makes a shelf of your own move by wheel and mouse.
use super::{
    design,
    motion::{Glide, Moves},
    now, px, scale, since,
};
use gpui::{prelude::*, *};
use std::{cell::RefCell, ops::Range, rc::Rc, time::Instant};

/// Way of one notch of the wheel.
pub const NOTCH: f32 = 108.;
/// Lines that Windows reports for one notch, if nobody changed it.
const LINES: f32 = 3.;
/// A press that moved less than this is still a click.
const CLICK: f32 = 5.;

/// Where to go. It is reckoned at once, and again when the list gets other lengths before it is drawn: whoever fills it anew
/// and asks for a line in the same moment means the new one.
#[derive(Clone, Copy)]
enum Wish {
    To(f32),
    Reveal(f32, f32, f32),
}

struct Pull {
    /// Place of the mouse and of the content at the press.
    mouse: f32,
    at: f32,
    /// Newest places of the mouse, to throw the content.
    last: [(Instant, f32); 2],
}

struct State {
    glide: Glide,
    all: f32,
    view: f32,
    wish: Option<Wish>,
    pull: Option<Pull>,
    dragged: bool,
    /// The mouse is on the bar; distance of the press from the start of the thumb.
    near_bar: bool,
    thumb: Option<f32>,
}

#[derive(Clone)]
pub struct Scroll(Rc<RefCell<State>>);

impl Default for Scroll {
    fn default() -> Self {
        Self::new()
    }
}

impl Moves for Scroll {
    fn step(&mut self) -> bool {
        self.0.borrow_mut().glide.step()
    }
}

impl Scroll {
    pub fn new() -> Self {
        let (glide, all, view) = (Glide::new(0., 14.), 0., 0.);
        Self(Rc::new(RefCell::new(State { glide, all, view, wish: None, pull: None, dragged: false, near_bar: false, thumb: None })))
    }

    /// Start of the visible part. Rounded to whole pixels of the screen, so letters and lines keep their distance.
    pub fn at(&self) -> f32 {
        let unit = scale();
        (self.0.borrow().glide.at * unit).round() / unit
    }

    /// Where it will come to rest.
    pub fn target(&self) -> f32 {
        self.0.borrow().glide.target
    }

    /// Length of the visible part, 0 before it was shown first.
    pub fn view(&self) -> f32 {
        self.0.borrow().view
    }

    /// The largest place, 0 when everything is seen.
    pub fn end(&self) -> f32 {
        let state = self.0.borrow();
        (state.all - state.view).max(0.)
    }

    /// Says how long everything and the visible part are. `rows` does it itself; for a `strip` call it in `render`.
    pub fn size(&self, all: f32, view: f32) {
        let wish = {
            let mut state = self.0.borrow_mut();
            let before = (state.all - state.view).max(0.);
            let (new, first) = ((state.all, state.view) != (all, view), state.view <= 0.);
            (state.all, state.view) = (all, view);
            let end = (all - view).max(0.);
            // Only when it got shorter: pulled past the end it shall glide back, not jump.
            if end < before && state.glide.target.max(state.glide.at) > end {
                let (at, target) = (state.glide.at.min(end), state.glide.target.min(end));
                state.glide.set(at);
                state.glide.to(target);
            }
            state.wish.take().filter(|_| new).map(|wish| (wish, first))
        };
        if let Some((wish, first)) = wish {
            let target = self.wished(wish);
            let glide = &mut self.0.borrow_mut().glide;
            // Nobody has seen it yet: then it begins there.
            if first { glide.set(target) } else { glide.to(target) }
        }
    }

    fn wished(&self, wish: Wish) -> f32 {
        let (view, now, end) = (self.view(), self.target(), self.end());
        match wish {
            Wish::To(at) => at,
            Wish::Reveal(from, _, margin) if from - margin < now => from - margin,
            Wish::Reveal(_, to, margin) if to + margin > now + view => to + margin - view,
            Wish::Reveal(..) => now,
        }
        .clamp(0., end)
    }

    /// Glides there, or is there from the beginning when nothing was shown yet.
    fn go(&self, wish: Wish) -> bool {
        self.0.borrow_mut().wish = Some(wish);
        if self.view() <= 0. {
            return false;
        }
        let target = self.wished(wish);
        let mut state = self.0.borrow_mut();
        let new = target != state.glide.target;
        state.glide.to(target);
        new
    }

    /// Glides to a place. All of these tell whether something changed: then ask for a new frame with `cx.notify()`.
    pub fn to(&self, at: f32) -> bool {
        self.go(Wish::To(at))
    }

    pub fn by(&self, way: f32) -> bool {
        self.to(self.target() + way)
    }

    /// At once.
    pub fn set(&self, at: f32) {
        self.go(Wish::To(at));
        let mut state = self.0.borrow_mut();
        // The wish of a list that was seen is fulfilled here, not again by a movement.
        if state.view > 0. {
            state.wish = None;
        }
        let target = state.glide.target;
        state.glide.set(target);
    }

    /// The shortest way that brings a piece into view, with some room around it.
    pub fn reveal(&self, from: f32, to: f32, margin: f32) -> bool {
        self.go(Wish::Reveal(from, to, margin))
    }

    /// The wheel, also turned sideways: `notch` design units for one notch, touch pads exactly. False when nothing
    /// moved because the end was reached; then somebody around may take the event.
    pub fn wheel(&self, event: &ScrollEvent, notch: f32) -> bool {
        match event.delta {
            ScrollDelta::Lines(lines) => self.by(-(lines.x + lines.y) * notch / LINES),
            ScrollDelta::Pixels(way) => {
                let before = self.target();
                self.set(before - design(way.x + way.y));
                before != self.target()
            }
        }
    }

    /// Rows of this height that are at least partly seen, when the first one begins at `start`.
    pub fn visible(&self, start: f32, height: f32, count: usize) -> Range<usize> {
        let (at, view) = (self.at() - start, self.view());
        let from = (at / height).floor().max(0.) as usize;
        let to = ((at + view) / height).ceil().max(0.) as usize;
        from.min(count)..to.min(count)
    }

    /// The mouse takes hold of the content, pulls it and lets it go.
    fn grab(&self, mouse: f32) {
        let mut state = self.0.borrow_mut();
        let at = state.glide.at;
        state.glide.set(at);
        let now = now();
        (state.pull, state.dragged) = (Some(Pull { mouse, at, last: [(now, mouse); 2] }), false);
    }

    fn pull(&self, mouse: f32) -> bool {
        let end = self.end();
        let mut state = self.0.borrow_mut();
        let State { pull: Some(pull), dragged, glide, .. } = &mut *state else { return false };
        if !*dragged && (mouse - pull.mouse).abs() < CLICK {
            return false;
        }
        *dragged = true;
        if since(pull.last[1].0).as_millis() > 30 {
            pull.last = [pull.last[1], (now(), mouse)];
        }
        // Past the end it follows a third of the way.
        let at = pull.at - (mouse - pull.mouse);
        let inside = at.clamp(0., end);
        glide.set(inside + (at - inside) / 3.);
        true
    }

    fn let_go(&self, mouse: f32) -> bool {
        let end = self.end();
        let mut state = self.0.borrow_mut();
        let Some(pull) = state.pull.take() else { return false };
        if !state.dragged {
            return false;
        }
        let (then, place) = pull.last[0];
        let seconds = since(then).as_secs_f32().max(0.01);
        // A mouse that stood still before it was released throws nothing.
        let speed = if seconds < 0.15 { (mouse - place) / seconds } else { 0. };
        let target = (state.glide.at - speed * 0.22).clamp(0., end);
        state.glide.to(target);
        true
    }

    /// The hand has taken something out of the content instead: the content stays where it is.
    pub fn release(&self) {
        let mut state = self.0.borrow_mut();
        (state.pull, state.dragged) = (None, false);
    }

    /// Whether the last press pulled the content: a click on a thing in it then means nothing.
    pub fn was_dragged(&self) -> bool {
        self.0.borrow().dragged
    }

    pub fn is_pulled(&self) -> bool {
        let state = self.0.borrow();
        state.dragged && state.pull.is_some()
    }
}

/// Start and length of the thumb on a rail.
fn thumb(at: f32, view: f32, all: f32, rail: f32) -> (f32, f32) {
    let length = (view / all * rail).max(32.).min(rail);
    (at / (all - view).max(0.001) * (rail - length), length)
}

/// The place that belongs to a start of the thumb.
fn place_of(start: f32, view: f32, all: f32, rail: f32) -> f32 {
    let (_, length) = thumb(0., view, all, rail);
    start / (rail - length).max(0.001) * (all - view)
}

/// Colours of a scroll bar: the thumb, and the rail that shows while the mouse is on it.
#[derive(Clone, Copy)]
pub struct Bar {
    pub thumb: Hsla,
    pub rail: Hsla,
}

/// Width of the thumb, and under the mouse; width of the zone that takes the mouse.
const THIN: f32 = 3.;
const THICK: f32 = 7.;
const ZONE: f32 = 14.;

/// A thin scroll bar over the whole of the element it is put into: at its right edge, or at its bottom for a shelf.
/// Nothing is drawn when everything is seen.
pub fn bar(scroll: &Scroll, axis: Axis, look: Bar) -> impl IntoElement + use<> {
    let scroll = scroll.clone();
    let place = move |bounds: Bounds<Pixels>, width: f32| match axis {
        Axis::Vertical => Bounds::new(point(bounds.right() - px(width), bounds.top()), size(px(width), bounds.size.height)),
        Axis::Horizontal => Bounds::new(point(bounds.left(), bounds.bottom() - px(width)), size(bounds.size.width, px(width))),
    };
    let along = move |at: Point<Pixels>, bounds: Bounds<Pixels>| design(at.along(axis) - bounds.origin.along(axis));
    canvas(
        move |bounds, window, _| window.insert_hitbox(place(bounds, ZONE), HitboxBehavior::Normal),
        move |bounds, hitbox, window, _| {
            let rail = design(bounds.size.along(axis));
            let (all, view, held, near) = {
                let state = scroll.0.borrow();
                (state.all, state.view, state.thumb.is_some(), state.near_bar)
            };
            if all <= view + 0.5 || rail <= 0. {
                return;
            }
            let wide = if held || near { THICK } else { THIN };
            let (start, length) = thumb(scroll.at(), view, all, rail);
            // Two units away from the edge.
            let line = |from: f32, length: f32, colour: Hsla| {
                let edge = place(bounds, wide + 2.);
                let origin = edge.origin.apply_along(axis, |o| o + px(from));
                let size = match axis {
                    Axis::Vertical => size(px(wide), px(length)),
                    Axis::Horizontal => size(px(length), px(wide)),
                };
                fill(Bounds::new(origin, size), colour).corner_radii(px(wide / 2.))
            };
            if wide > THIN {
                window.paint_quad(line(0., rail, look.rail));
            }
            window.paint_quad(line(start, length, look.thumb));
            window.set_cursor_style(CursorStyle::Arrow, &hitbox);

            let view_id = window.current_view();
            let (down, hover) = (scroll.clone(), scroll.clone());
            window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                if phase == DispatchPhase::Bubble && event.button == MouseButton::Left && hitbox.is_hovered(window) {
                    let at = along(event.position, bounds);
                    let grip = if (start..start + length).contains(&at) { at - start } else { length / 2. };
                    down.0.borrow_mut().thumb = Some(grip);
                    down.set(place_of(at - grip, view, all, rail));
                    cx.stop_propagation();
                    window.prevent_default();
                    cx.notify(view_id);
                }
            });
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture {
                    return;
                }
                let near = place(bounds, ZONE).contains(&event.position) && hover.0.borrow().pull.is_none();
                let grip = hover.0.borrow().thumb;
                if near != std::mem::replace(&mut hover.0.borrow_mut().near_bar, near) {
                    cx.notify(view_id);
                }
                if let Some(grip) = grip {
                    if event.pressed_button == Some(MouseButton::Left) {
                        hover.set(place_of(along(event.position, bounds) - grip, view, all, rail));
                        cx.stop_propagation();
                    } else {
                        hover.0.borrow_mut().thumb = None;
                    }
                    cx.notify(view_id);
                }
                let _ = window;
            });
            let up = scroll.clone();
            window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture && up.0.borrow_mut().thumb.take().is_some() {
                    cx.notify(view_id);
                }
            });
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// A shelf that follows the wheel and can be pulled with the mouse. It clips its children, which the screen places at
/// `x - scroll.at()` itself; say its lengths with `scroll.size(..)` and move it on with `ui::step`. In `on_click` of a
/// thing on it ask `scroll.was_dragged()` first.
pub fn strip(id: impl Into<ElementId>, scroll: &Scroll, axis: Axis, notch: f32) -> Stateful<Div> {
    let (wheel, down) = (scroll.clone(), scroll.clone());
    let hold = scroll.clone();
    let along = move |at: Point<Pixels>| design(at.along(axis));
    // Outside of the element the mouse keeps its hold, so these listeners belong to the window.
    let listeners = canvas(
        |_, _, _| (),
        move |_, _, window, _| {
            let view = window.current_view();
            let pulled = hold.clone();
            if pulled.is_pulled() {
                window.set_window_cursor_style(CursorStyle::ClosedHand);
            }
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                if phase != DispatchPhase::Capture {
                    return;
                }
                let moved = if event.pressed_button == Some(MouseButton::Left) {
                    pulled.pull(along(event.position))
                } else {
                    pulled.let_go(along(event.position))
                };
                if moved {
                    cx.notify(view);
                }
            });
            window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture && hold.let_go(along(event.position)) {
                    cx.notify(view);
                }
            });
        },
    );
    div()
        .id(id)
        .overflow_hidden()
        .on_scroll(move |event, window, cx| {
            if wheel.wheel(event, notch) {
                cx.stop_propagation();
                window.refresh();
            }
        })
        .on_mouse_down(MouseButton::Left, move |event, _, _| down.grab(along(event.position)))
        .child(listeners.absolute().size_0())
}

type MakeRows = Box<dyn Fn(Range<usize>, &mut Window, &mut App) -> Vec<AnyElement>>;

/// A list of `count` rows, each `height` high. The rows are asked for by their range, best with `cx.processor`:
///
/// ```ignore
/// rows("chapters", &self.scroll, 257, 36., cx.processor(|this, range, window, cx| ...)).bar(LOOK).w(px(264.)).h(px(520.))
/// ```
pub fn rows(
    id: impl Into<ElementId>,
    scroll: &Scroll,
    count: usize,
    height: f32,
    make: impl Fn(Range<usize>, &mut Window, &mut App) -> Vec<AnyElement> + 'static,
) -> Rows {
    Rows {
        id: id.into(),
        scroll: scroll.clone(),
        count,
        height,
        pad: (0., 0.),
        bar: None,
        style: StyleRefinement::default(),
        make: Box::new(make),
    }
}

pub struct Rows {
    id: ElementId,
    scroll: Scroll,
    count: usize,
    height: f32,
    pad: (f32, f32),
    bar: Option<Bar>,
    style: StyleRefinement,
    make: MakeRows,
}

impl Rows {
    pub fn bar(mut self, look: Bar) -> Self {
        self.bar = Some(look);
        self
    }

    /// Room before the first and after the last row that moves with them.
    pub fn pad(mut self, before: f32, after: f32) -> Self {
        self.pad = (before, after);
        self
    }
}

impl Styled for Rows {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl Element for Rows {
    type RequestLayoutState = Style;
    type PrepaintState = (Hitbox, Vec<AnyElement>);

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Style) {
        let mut style = Style::default();
        style.refine(&self.style);
        (window.request_layout(style.clone(), [], cx), style)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Style,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let (before, after) = self.pad;
        self.scroll.size(before + self.count as f32 * self.height + after, design(bounds.size.height));
        if self.scroll.step() {
            window.request_animation_frame();
        }
        let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
        let range = self.scroll.visible(before, self.height, self.count);
        let at = self.scroll.at();
        // Rows fill the width of the list; an element that is laid out by itself would only be as wide as its content.
        let row = |item: AnyElement| div().w(bounds.size.width).h(px(self.height)).child(item).into_any_element();
        let mut items: Vec<AnyElement> = (self.make)(range.clone(), window, cx).into_iter().map(row).collect();
        let room = size(bounds.size.width.into(), px(self.height).into());
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            for (item, index) in items.iter_mut().zip(range) {
                let y = px(before + index as f32 * self.height - at);
                item.prepaint_as_root(bounds.origin + point(Pixels::ZERO, y), room, window, cx);
            }
            if let Some(look) = self.bar {
                let mut bar = bar(&self.scroll, Axis::Vertical, look).into_any_element();
                bar.prepaint_as_root(bounds.origin, bounds.size.into(), window, cx);
                items.push(bar);
            }
        });
        (hitbox, items)
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        style: &mut Style,
        (hitbox, items): &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let (scroll, hitbox, view) = (self.scroll.clone(), hitbox.clone(), window.current_view());
        window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble && hitbox.should_handle_scroll(window) && scroll.wheel(event, NOTCH) {
                cx.stop_propagation();
                cx.notify(view);
            }
        });
        style.paint(bounds, window, cx, |window, cx| {
            window.with_content_mask(Some(ContentMask { bounds }), |window| {
                items.iter_mut().for_each(|item| item.paint(window, cx));
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // gpui has a macro of the same name.
    use std::prelude::v1::test;

    fn notch(lines: f32) -> ScrollEvent {
        ScrollEvent { delta: ScrollDelta::Lines(point(0., lines)), ..Default::default() }
    }

    #[test]
    fn the_wheel_stops_at_both_ends() {
        let scroll = Scroll::new();
        scroll.size(1000., 300.);
        assert!(!scroll.wheel(&notch(3.), 100.));
        assert!(scroll.wheel(&notch(-3.), 100.));
        assert_eq!(scroll.target(), 100.);
        for _ in 0..10 {
            scroll.wheel(&notch(-3.), 100.);
        }
        assert_eq!(scroll.target(), 700.);
        assert!(!scroll.wheel(&notch(-3.), 100.));
    }

    #[test]
    fn a_wish_waits_for_the_size() {
        let scroll = Scroll::new();
        scroll.to(370.);
        assert_eq!(scroll.at(), 0.);
        scroll.size(1000., 300.);
        assert_eq!((scroll.at(), scroll.target()), (370., 370.));
        assert!(!scroll.reveal(400., 440., 0.));
        assert!(scroll.reveal(700., 740., 10.));
        assert_eq!(scroll.target(), 450.);
        assert!(scroll.reveal(0., 40., 10.));
        assert_eq!(scroll.target(), 0.);
    }

    #[test]
    fn a_wish_means_the_list_that_comes() {
        // A list of 34 lines becomes one of 54, and its last line is asked for before it was drawn.
        let scroll = Scroll::new();
        scroll.size(340., 100.);
        scroll.reveal(530., 540., 0.);
        assert_eq!(scroll.target(), 240.);
        scroll.size(540., 100.);
        assert_eq!(scroll.target(), 440.);
        // Fulfilled: another length moves nothing any more.
        scroll.size(900., 100.);
        assert_eq!(scroll.target(), 440.);
        scroll.set(50.);
        scroll.size(950., 100.);
        assert_eq!((scroll.at(), scroll.target()), (50., 50.));
    }

    #[test]
    fn it_never_stays_behind_the_end() {
        let scroll = Scroll::new();
        scroll.size(1000., 300.);
        scroll.set(700.);
        scroll.size(400., 300.);
        assert_eq!((scroll.at(), scroll.target(), scroll.end()), (100., 100., 100.));
        scroll.size(200., 300.);
        assert_eq!((scroll.at(), scroll.end()), (0., 0.));
    }

    #[test]
    fn visible_rows() {
        let scroll = Scroll::new();
        scroll.size(257. * 36., 520.);
        assert_eq!(scroll.visible(0., 36., 257), 0..15);
        scroll.set(100. * 36. + 1.);
        assert_eq!(scroll.visible(0., 36., 257), 100..115);
        scroll.set(1e9);
        assert_eq!(scroll.visible(0., 36., 257).end, 257);
        assert_eq!(scroll.visible(0., 36., 0), 0..0);
    }

    #[test]
    fn the_thumb_and_the_place_agree() {
        for at in [0., 123., 700.] {
            let (start, length) = thumb(at, 300., 1000., 280.);
            assert!(start >= 0. && start + length <= 280.01);
            assert!((place_of(start, 300., 1000., 280.) - at).abs() < 0.01);
        }
        assert_eq!(thumb(0., 300., 100_000., 280.).1, 32.);
    }

    #[test]
    fn a_small_movement_is_a_click() {
        let scroll = Scroll::new();
        scroll.size(1000., 300.);
        scroll.set(200.);
        scroll.grab(50.);
        assert!(!scroll.pull(53.) && !scroll.let_go(53.) && !scroll.was_dragged());
        scroll.grab(50.);
        assert!(scroll.pull(20.) && scroll.was_dragged());
        assert_eq!(scroll.at(), 230.);
        assert!(scroll.pull(400.));
        assert!(scroll.at() < 0. && scroll.at() > -60.);
        assert!(scroll.let_go(400.) && scroll.target() == 0.);
    }
}
