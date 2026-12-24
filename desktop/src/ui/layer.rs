//! Layers above everything else: menus, small panels beside a button, a page about a book.
//!
//! A screen keeps a `Layer<T>`, where `T` says what is open, and shows it in `render`:
//!
//! ```ignore
//! // in an event:   this.menu.open(Menu::Book(index), Spot::At(event.position), window, cx);
//! // in render, as a child of the thing it belongs to:
//! .children(self.menu.show(window, cx).map(|(what, frame)| {
//!     popover(frame, cx.listener(|this, _: &Close, window, cx| this.menu.close(window, cx))).child(self.menu(what, cx))
//! }))
//! ```
//! Escape and a press outside close it, the keyboard goes to it and back to where it was, it appears and goes softly.
use super::{
    clock, curve,
    motion::{Ease, Moves},
    now, px, since,
};
use crate::keys::Back;
use gpui::*;
use std::{
    cell::{Cell, RefCell},
    time::{Duration, Instant},
};

/// What lies over what. The page of a screen has 0.
pub mod order {
    /// Takes the presses beside an open layer.
    pub const SHIELD: usize = 10;
    /// Bars that stay usable while a layer is open.
    pub const ABOVE: usize = 20;
    pub const LAYER: usize = 30;
    pub const CAPTION: usize = 100;
}

/// Draws an element above the shield of an open layer: another button of the same bar then works with one press.
pub fn above(child: impl IntoElement) -> AnyElement {
    lifted(child, order::ABOVE)
}

/// A bar of the page that stays awake while a small layer is open: one press closes the layer and does what it says. Over a page that lies in
/// the dark, with a veil on it, nothing is awake. The child needs its own colour and letters: what is drawn later has none of its parents.
pub fn awake(child: impl IntoElement) -> AnyElement {
    if BESIDE.get() { above(child) } else { child.into_any_element() }
}

/// What is drawn above a page neither fades with it nor lies under the next one, so while one screen gives way to another, or is drawn
/// once under another to be ready, it stays among the rest.
pub(super) fn lifted(child: impl IntoElement, order: usize) -> AnyElement {
    if CHANGING.get() { child.into_any_element() } else { raised(child, order).into_any_element() }
}

/// Draws an element later, over what has a lower order, and leaves a hole for it in the shield of an open layer: gpui
/// paints by order, but asks for the mouse whoever was laid out last, and that is the shield.
fn raised(child: impl IntoElement, order: usize) -> Raised {
    Raised { child: Some(child.into_any_element()), order }
}

pub struct Raised {
    child: Option<AnyElement>,
    order: usize,
}

impl Element for Raised {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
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
    ) -> (LayoutId, ()) {
        let child = self.child.get_or_insert_with(|| Empty.into_any_element());
        (child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        _: &mut App,
    ) {
        HOLES.with_borrow_mut(|holes| holes.push(bounds));
        if let Some(child) = self.child.take() {
            window.defer_draw(child, window.element_offset(), self.order, None);
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        _: &mut Window,
        _: &mut App,
    ) {
    }
}

/// What is left of a rectangle without some others.
fn without(whole: Bounds<Pixels>, holes: &[Bounds<Pixels>]) -> Vec<Bounds<Pixels>> {
    let mut rest = vec![whole];
    for hole in holes {
        rest = rest
            .into_iter()
            .flat_map(|r| {
                let cut = r.intersect(hole);
                if cut.size.width <= Pixels::ZERO || cut.size.height <= Pixels::ZERO {
                    return vec![r];
                }
                let piece = |l: Pixels, t: Pixels, r: Pixels, b: Pixels| Bounds::from_corners(point(l, t), point(r, b));
                let all = [
                    piece(r.left(), r.top(), r.right(), cut.top()),
                    piece(r.left(), cut.bottom(), r.right(), r.bottom()),
                    piece(r.left(), cut.top(), cut.left(), cut.bottom()),
                    piece(cut.right(), cut.top(), r.right(), cut.bottom()),
                ];
                all.into_iter().filter(|p| p.size.width > Pixels::ZERO && p.size.height > Pixels::ZERO).collect()
            })
            .collect();
    }
    rest
}

/// Where a layer stands. Below and above mean the parent of the popover; when there is no room on that side
/// it goes to the other one, and it never leaves the window.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Spot {
    Below,
    Above,
    /// A point of the window, for the right button of the mouse.
    At(Point<Pixels>),
    /// In the middle of the window.
    Middle,
}

/// Which side a layer below or above its parent shares with it.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Edge {
    #[default]
    Start,
    Middle,
    End,
}

thread_local! {
    /// Presses of the mouse so far, and the one that closed a layer by falling beside it.
    static PRESSES: Cell<u64> = const { Cell::new(0) };
    static SHUT: Cell<Option<u64>> = const { Cell::new(None) };
    /// One screen gives way to another.
    static CHANGING: Cell<bool> = const { Cell::new(false) };
    /// Some layer is open in this frame.
    static OPEN: Cell<bool> = const { Cell::new(false) };
    /// One of them takes the presses beside it, and one has a veil. In the next frame the bars of the page know it: `BESIDE`.
    static SHIELDED: Cell<bool> = const { Cell::new(false) };
    static VEILED: Cell<bool> = const { Cell::new(false) };
    static BESIDE: Cell<bool> = const { Cell::new(false) };
    /// Places of this frame that the shield of a layer leaves free.
    static HOLES: RefCell<Vec<Bounds<Pixels>>> = const { RefCell::new(Vec::new()) };
}

/// Called by the root of the window at the start of a frame.
pub(crate) fn begin(changing: bool) {
    CHANGING.set(changing);
    OPEN.set(false);
    let (shielded, veiled) = (SHIELDED.take(), VEILED.take());
    BESIDE.set(shielded && !veiled);
    HOLES.with_borrow_mut(Vec::clear);
}

/// Whether the last frame had an open layer.
pub(crate) fn is_any_open() -> bool {
    OPEN.get()
}

/// Called by the root of the window before anybody else sees a press.
pub(crate) fn count_press() {
    PRESSES.set(PRESSES.get() + 1);
}

/// What the popover asks its owner for.
pub struct Close;

/// How a layer is shown in this frame.
#[derive(Clone)]
pub struct Frame {
    place: Spot,
    /// From 0, not there, to 1.
    pub share: f32,
    open: bool,
    focus: FocusHandle,
}

/// One layer that can be open, and what it shows.
pub struct Layer<T> {
    what: Option<T>,
    open: bool,
    place: Spot,
    share: Ease,
    focus: FocusHandle,
    before: Option<FocusHandle>,
    shut: Option<u64>,
}

impl<T: Clone> Layer<T> {
    pub fn new(cx: &App) -> Self {
        Self {
            what: None,
            open: false,
            place: Spot::Below,
            share: Ease::new(0.).time(Duration::from_millis(140)).curve(curve::out),
            focus: cx.focus_handle(),
            before: None,
            shut: None,
        }
    }

    pub fn open(&mut self, what: T, place: Spot, window: &mut Window, cx: &mut App) {
        if !self.open {
            self.before = window.focused(cx).filter(|focus| *focus != self.focus);
        }
        (self.what, self.place, self.open) = (Some(what), place, true);
        self.share.to(1.);
        window.focus(&self.focus, cx);
        // Opened by a press, not by a click: the page under the mouse would take the keyboard in the same moment.
        window.prevent_default();
        window.refresh();
    }

    /// For the button that belongs to the layer: opens it, closes it when the same thing is open, changes to another
    /// thing. The press that closed the layer by falling beside it does not open it again.
    pub fn toggle(&mut self, what: T, place: Spot, window: &mut Window, cx: &mut App)
    where
        T: PartialEq,
    {
        let closed_now = self.shut.take() == Some(PRESSES.get()) && self.what.as_ref() == Some(&what);
        if self.get() == Some(&what) {
            self.close(window, cx);
        } else if !closed_now {
            self.open(what, place, window, cx);
        }
    }

    pub fn close(&mut self, window: &mut Window, cx: &mut App) {
        if !std::mem::take(&mut self.open) {
            return;
        }
        self.shut = SHUT.get().filter(|&press| press == PRESSES.get());
        self.share.to(0.);
        // The keyboard goes back only if it is still here: a press beside the layer may have given it to somebody.
        if self.focus.contains_focused(window, cx) {
            match self.before.take() {
                Some(before) => window.focus(&before, cx),
                None => window.blur(cx),
            }
        }
        window.refresh();
    }

    /// What is open, nothing while it goes away.
    pub fn get(&self) -> Option<&T> {
        self.what.as_ref().filter(|_| self.open)
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Changes what is shown without opening or closing.
    pub fn change(&mut self, change: impl FnOnce(&mut T)) {
        self.what.as_mut().map(change);
    }

    /// Once per `render`: what is to be drawn, also while it appears and goes away.
    pub fn show(&mut self, window: &mut Window, cx: &mut App) -> Option<(T, Frame)> {
        // Somebody outside has the keyboard now, another screen for example: then the layer has nothing to do here.
        let elsewhere = window.focused(cx).is_some_and(|focus| focus.is_rendered(window)) && !self.focus.contains_focused(window, cx);
        if self.open && self.focus.is_rendered(window) && elsewhere {
            self.close(window, cx);
        }
        if self.share.step() {
            window.request_animation_frame();
        }
        if !self.open && self.share.at <= 0. {
            self.what = None;
        }
        let frame = Frame { place: self.place, share: self.share.at, open: self.open, focus: self.focus.clone() };
        self.what.clone().map(|what| (what, frame))
    }
}

type OnClose = std::rc::Rc<dyn Fn(&Close, &mut Window, &mut App)>;

/// The element of an open layer; its children are what it shows, with the ground and the edge of the screen.
pub fn popover(frame: Frame, close: impl Fn(&Close, &mut Window, &mut App) + 'static) -> Popover {
    Popover { frame, close: std::rc::Rc::new(close), edge: Edge::Start, gap: 8., light: false, veil: None, children: Vec::new() }
}

pub struct Popover {
    frame: Frame,
    close: OnClose,
    edge: Edge,
    gap: f32,
    light: bool,
    veil: Option<Hsla>,
    children: Vec<AnyElement>,
}

impl Popover {
    /// The side it shares with its parent.
    pub fn edge(mut self, edge: Edge) -> Self {
        self.edge = edge;
        self
    }

    /// Distance from its parent in design units.
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }

    /// For menus: the press that closes it also reaches what lies under it.
    pub fn light(mut self) -> Self {
        self.light = true;
        self
    }

    /// Darkens everything behind it.
    pub fn veil(mut self, colour: impl Into<Hsla>) -> Self {
        self.veil = Some(colour.into());
        self
    }
}

impl ParentElement for Popover {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

/// Draws an element later, over everything of a lower order, from the corner of the window.
pub(super) fn cover(mut element: AnyElement, order: usize, window: &mut Window, cx: &mut App) {
    // Whoever is drawn later has to be laid out now.
    element.layout_as_root(window.viewport_size().into(), window, cx);
    window.defer_draw(element, Point::default(), order, None);
}

/// Distance that a layer keeps from the edges of the window.
const MARGIN: f32 = 8.;
/// How far it moves while it appears.
const WAY: f32 = 6.;

/// Left upper corner of a layer, and from which side it comes. All in the same units.
fn corner(
    place: Spot,
    edge: Edge,
    gap: f32,
    margin: f32,
    parent: Bounds<Pixels>,
    own: Size<Pixels>,
    window: Size<Pixels>,
) -> (Point<Pixels>, (f32, f32)) {
    let (gap, margin) = (gpui::px(gap), gpui::px(margin));
    let along = |start: Pixels, length: Pixels, own: Pixels| match edge {
        Edge::Start => start,
        Edge::Middle => start + (length - own) / 2.,
        Edge::End => start + length - own,
    };
    let left = along(parent.left(), parent.size.width, own.width);
    let (below, above) = (parent.bottom() + gap, parent.top() - gap - own.height);
    let fits_below = below + own.height <= window.height - margin;
    let fits_above = above >= margin;
    let (corner, from) = match place {
        Spot::Below if fits_below || !fits_above => (point(left, below), (0., -1.)),
        Spot::Above if !fits_above && fits_below => (point(left, below), (0., -1.)),
        Spot::Below | Spot::Above => (point(left, above), (0., 1.)),
        Spot::At(at) => {
            // As menus of Windows do: right of and under the mouse, on the other side where the room ends.
            let side =
                |at: Pixels, own: Pixels, window: Pixels| if at + own > window - margin && at - own >= margin { at - own } else { at };
            (point(side(at.x, own.width, window.width), side(at.y, own.height, window.height)), (0., -1.))
        }
        Spot::Middle => (point((window.width - own.width) / 2., (window.height - own.height) / 2.), (0., 1.)),
    };
    let inside = |at: Pixels, own: Pixels, window: Pixels| at.min(window - margin - own).max(margin);
    (point(inside(corner.x, own.width, window.width), inside(corner.y, own.height, window.height)), from)
}

impl Element for Popover {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    /// Covers its parent, which tells where that is.
    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = Style { position: Position::Absolute, ..Default::default() };
        (style.inset.top, style.inset.left) = (gpui::px(0.).into(), gpui::px(0.).into());
        style.size = size(relative(1.).into(), relative(1.).into());
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        parent: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let Frame { place, share, open, focus } = self.frame.clone();
        OPEN.set(true);
        let whole = window.viewport_size();
        if self.veil.is_some() || (open && !self.light) {
            let blocks = open && !self.light;
            VEILED.set(VEILED.get() || self.veil.is_some());
            SHIELDED.set(SHIELDED.get() || blocks);
            if blocks && self.veil.is_none() && !BESIDE.get() {
                // The bars were drawn before anybody knew of the layer: once more with it.
                window.on_next_frame(|window, _| window.refresh());
            }
            // The mouse is stopped by areas made when the shield itself is laid out: then all holes are known.
            let stop = canvas(
                move |bounds, window, _| {
                    if blocks {
                        for area in HOLES.with_borrow(|holes| without(bounds, holes)) {
                            window.insert_hitbox(area, HitboxBehavior::BlockMouse);
                        }
                    }
                },
                |_, _, _, _| (),
            );
            let shield = div()
                .w(whole.width)
                .h(whole.height)
                .children(self.veil.map(|veil| div().absolute().size_full().bg(veil.opacity(veil.a * share))))
                .child(stop.absolute().size_full());
            cover(shield.into_any_element(), order::SHIELD, window, cx);
        }
        let close = self.close.clone();
        let inside = std::rc::Rc::new(Cell::new(Bounds::default()));
        let outside = open.then(|| {
            // Seen before anybody else sees the press. With a shield nobody else will.
            let (close, inside, light) = (close.clone(), inside.clone(), self.light);
            canvas(
                |_, _, _| (),
                move |_, _, window, _| {
                    window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                        if phase == DispatchPhase::Capture && !inside.get().contains(&event.position) {
                            SHUT.set(Some(PRESSES.get()));
                            close(&Close, window, cx);
                            if !light {
                                window.prevent_default();
                            }
                        }
                    });
                },
            )
            .absolute()
            .size_0()
        });
        // While it goes away nobody shall press anything in it.
        let gone = (!open).then(|| div().absolute().top_0().left_0().size_full().occlude());
        let mut layer = div()
            .track_focus(&focus)
            .key_context("Layer")
            .on_action(move |_: &Back, window, cx| close(&Close, window, cx))
            .occlude()
            .children(outside)
            .child(div().opacity(share).children(std::mem::take(&mut self.children)))
            .children(gone)
            .into_any_element();
        let own = layer.layout_as_root(AvailableSpace::min_size(), window, cx);
        let unit = super::scale();
        let (corner, from) = corner(place, self.edge, self.gap * unit, MARGIN * unit, parent, own, whole);
        inside.set(Bounds::new(corner, own));
        let way = WAY * unit * (1. - share);
        let start = corner + point(gpui::px(from.0 * way), gpui::px(from.1 * way));
        window.defer_draw(layer, start, order::LAYER, None);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        _: &mut Window,
        _: &mut App,
    ) {
    }
}

/// A short explanation under the mouse, only for signs without words: `.tooltip(tip(text, look))`.
pub fn tip(text: impl Into<SharedString>, look: impl Fn(Div) -> Div + Clone + 'static) -> impl Fn(&mut Window, &mut App) -> AnyView {
    /// gpui waits this long with it, by the real clock.
    const WAITS: Duration = Duration::from_millis(500);
    struct Tip<L>(SharedString, L, Instant);
    impl<L: Fn(Div) -> Div + 'static> Render for Tip<L> {
        fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            // In a film half a second is over long before it is seen.
            if clock::is_held() && since(self.2) < WAITS {
                window.request_animation_frame();
                return div();
            }
            // Beside the arrow of the mouse, not under it.
            div().pl(px(12.)).pt(px(14.)).child((self.1)(div()).child(self.0.clone()))
        }
    }
    let text = text.into();
    move |_, cx| cx.new(|_| Tip(text.clone(), look.clone(), now())).into()
}

#[cfg(test)]
mod tests {
    use super::*;
    // gpui has a macro of the same name.
    use std::prelude::v1::test;

    fn at(place: Spot, edge: Edge, x: f32, y: f32) -> (f32, f32) {
        let p = gpui::px;
        let parent = Bounds::new(point(p(x), p(y)), size(p(100.), p(30.)));
        let (corner, _) = corner(place, edge, 8., 8., parent, size(p(300.), p(200.)), size(p(1000.), p(700.)));
        (corner.x.into(), corner.y.into())
    }

    #[test]
    fn beside_its_parent_and_inside_the_window() {
        assert_eq!(at(Spot::Below, Edge::Start, 100., 100.), (100., 138.));
        assert_eq!(at(Spot::Below, Edge::Middle, 400., 100.), (300., 138.));
        assert_eq!(at(Spot::Below, Edge::End, 400., 100.), (200., 138.));
        assert_eq!(at(Spot::Above, Edge::Start, 100., 600.), (100., 392.));
        // No room under it, none above it, too far to the right.
        assert_eq!(at(Spot::Below, Edge::Start, 100., 600.), (100., 392.));
        assert_eq!(at(Spot::Above, Edge::Start, 100., 20.), (100., 58.));
        assert_eq!(at(Spot::Below, Edge::Start, 880., 100.), (692., 138.));

        assert_eq!(at(Spot::Middle, Edge::Start, 0., 0.), (350., 250.));
    }

    #[test]
    fn bars_are_awake_beside_a_layer_and_not_under_a_veil() {
        let next = |shielded: bool, veiled: bool| {
            SHIELDED.set(shielded);
            VEILED.set(veiled);
            begin(false);
            BESIDE.get()
        };
        assert_eq!([next(true, false), next(true, true), next(false, true), next(false, false)], [true, false, false, false]);
        // What was seen in one frame counts for the next one only.
        assert!(next(true, false));
        begin(false);
        assert!(!BESIDE.get());
    }

    #[test]
    fn a_shield_has_holes() {
        let b = |x: f32, y: f32, w: f32, h: f32| Bounds::new(point(gpui::px(x), gpui::px(y)), size(gpui::px(w), gpui::px(h)));
        let rest = without(b(0., 0., 1000., 700.), &[b(300., 600., 400., 50.), b(900., 0., 200., 48.)]);
        let area: f32 = rest.iter().map(|r| f32::from(r.size.width) * f32::from(r.size.height)).sum();
        assert_eq!(area, 1000. * 700. - 400. * 50. - 100. * 48.);
        let free = |x: f32, y: f32| !rest.iter().any(|r| r.contains(&point(gpui::px(x), gpui::px(y))));
        assert!(free(500., 620.) && free(950., 20.) && !free(500., 500.) && !free(100., 620.) && !free(800., 20.));
        assert_eq!(without(b(0., 0., 10., 10.), &[]), [b(0., 0., 10., 10.)]);
    }

    #[test]
    fn a_menu_opens_to_the_side_with_room() {
        let menu = |x: f32, y: f32| at(Spot::At(point(gpui::px(x), gpui::px(y))), Edge::Start, 0., 0.);
        assert_eq!(menu(10., 10.), (10., 10.));
        assert_eq!(menu(990., 690.), (690., 490.));
        assert_eq!(menu(0., 0.), (8., 8.));
    }
}
