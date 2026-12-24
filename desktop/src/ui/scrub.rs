//! Following the mouse from the press to the release, also outside of the element and of the window: the arc of a
//! book, the ribbon of chapters, a dot on a circle, a forecast that can be dragged.
use super::{design, layer, px};
use gpui::*;
use std::{cell::Cell, rc::Rc};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Phase {
    Down,
    /// Moved while pressed.
    Move,
    Up,
    /// Moved over it without a press.
    Hover,
    /// The mouse left it, or a layer came between. Comes after `Up` too when the mouse was released outside.
    Leave,
}

/// Where the mouse is, in design units from the corner of the element, and how large that is. While pressed the place
/// may lie outside.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Scrub {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub phase: Phase,
}

impl Scrub {
    /// Share of the width, from 0 to 1 also when the mouse is outside.
    pub fn along(&self) -> f32 {
        (self.x / self.w.max(0.001)).clamp(0., 1.)
    }

    /// While the mouse is pressed.
    pub fn held(&self) -> bool {
        matches!(self.phase, Phase::Down | Phase::Move)
    }
}

type On = Rc<dyn Fn(Scrub, &mut Window, &mut App)>;
type Within = Rc<dyn Fn(f32, f32) -> bool>;

/// An invisible area over the whole of its parent (or of the size its style says) that tells where the mouse is.
/// Best with `cx.listener`-like closures: `scrub("arc", { let view = cx.entity(); move |s, _, cx| view.update(cx, |this, cx| ...) })`.
pub fn scrub(id: impl Into<ElementId>, on: impl Fn(Scrub, &mut Window, &mut App) + 'static) -> ScrubArea {
    let mut style = StyleRefinement { position: Some(Position::Absolute), ..Default::default() };
    style.inset.top = Some(gpui::px(0.).into());
    style.inset.left = Some(gpui::px(0.).into());
    style.size.width = Some(relative(1.).into());
    style.size.height = Some(relative(1.).into());
    ScrubArea { id: id.into(), on: Rc::new(on), within: None, reach: 0., cursor: CursorStyle::PointingHand, style }
}

pub struct ScrubArea {
    id: ElementId,
    on: On,
    within: Option<Within>,
    reach: f32,
    cursor: CursorStyle,
    style: StyleRefinement,
}

impl ScrubArea {
    /// Only where this says yes: near a circle or an arc. The rest lets everything through to what lies under it.
    pub fn within(mut self, within: impl Fn(f32, f32) -> bool + 'static) -> Self {
        self.within = Some(Rc::new(within));
        self
    }

    /// Takes the mouse this much around its edges too: a thin ribbon is easier to hit.
    pub fn reach(mut self, reach: f32) -> Self {
        self.reach = reach;
        self
    }

    pub fn cursor(mut self, cursor: CursorStyle) -> Self {
        self.cursor = cursor;
        self
    }
}

impl Styled for ScrubArea {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// What is remembered from frame to frame.
#[derive(Default, Clone)]
pub struct Hold {
    held: Rc<Cell<bool>>,
    over: Rc<Cell<bool>>,
}

impl Element for ScrubArea {
    type RequestLayoutState = ();
    type PrepaintState = (Hitbox, Hold);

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
    ) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.refine(&self.style);
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let hold = match id {
            Some(id) => window.with_element_state(id, |hold: Option<Hold>, _| {
                let hold = hold.unwrap_or_default();
                (hold.clone(), hold)
            }),
            None => Hold::default(),
        };
        let hitbox = window.insert_hitbox(bounds.dilate(px(self.reach)), HitboxBehavior::Normal);
        if hold.held.get() {
            // Nothing else shall light up on the way, and the hand stays closed everywhere.
            let whole = window.viewport_size();
            let cover = div().w(whole.width).h(whole.height).occlude().cursor(CursorStyle::ClosedHand);
            layer::cover(cover.into_any_element(), layer::order::CAPTION + 1, window, cx);
        }
        (hitbox, hold)
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        (hitbox, hold): &mut Self::PrepaintState,
        window: &mut Window,
        _: &mut App,
    ) {
        let scrub = move |at: Point<Pixels>, phase: Phase| Scrub {
            x: design(at.x - bounds.left()),
            y: design(at.y - bounds.top()),
            w: design(bounds.size.width),
            h: design(bounds.size.height),
            phase,
        };
        let within = self.within.clone();
        let inside = move |at: Scrub| within.as_ref().is_none_or(|within| within(at.x, at.y));
        let now = scrub(window.mouse_position(), Phase::Hover);
        if hitbox.is_hovered(window) && inside(now) {
            window.set_cursor_style(self.cursor, hitbox);
        }

        let (on, down, hold_down, inside_down) = (self.on.clone(), hitbox.clone(), hold.clone(), inside.clone());
        window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
            let at = scrub(event.position, Phase::Down);
            if phase == DispatchPhase::Bubble && event.button == MouseButton::Left && down.is_hovered(window) && inside_down(at) {
                hold_down.held.set(true);
                hold_down.over.set(true);
                on(at, window, cx);
                cx.stop_propagation();
                window.refresh();
            }
        });
        let (on, over, hold_move, view, inside_move) =
            (self.on.clone(), hitbox.clone(), hold.clone(), window.current_view(), inside.clone());
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
            if hold_move.held.get() {
                // Before everybody else: while something is dragged nobody else needs the mouse.
                if phase == DispatchPhase::Capture {
                    let pressed = event.pressed_button == Some(MouseButton::Left);
                    // The release may be lost to another window; then the first movement without a press ends it.
                    hold_move.held.set(pressed);
                    on(scrub(event.position, if pressed { Phase::Move } else { Phase::Up }), window, cx);
                    cx.stop_propagation();
                    if !pressed {
                        window.refresh();
                    }
                }
                return;
            }
            if phase != DispatchPhase::Bubble {
                return;
            }
            let at = scrub(event.position, Phase::Hover);
            let is_over = over.is_hovered(window) && inside_move(at);
            let was_over = hold_move.over.replace(is_over);
            if is_over {
                on(at, window, cx);
            } else if was_over {
                on(Scrub { phase: Phase::Leave, ..at }, window, cx);
            }
            if is_over != was_over {
                // For the cursor.
                cx.notify(view);
            }
        });
        let (on, hold_up, area) = (self.on.clone(), hold.clone(), hitbox.bounds);
        window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
            if phase == DispatchPhase::Capture && event.button == MouseButton::Left && hold_up.held.replace(false) {
                let at = scrub(event.position, Phase::Up);
                on(at, window, cx);
                if !area.contains(&event.position) || !inside(at) {
                    hold_up.over.set(false);
                    on(Scrub { phase: Phase::Leave, ..at }, window, cx);
                }
                window.refresh();
            }
        });
        let (on, hold_exit) = (self.on.clone(), hold.clone());
        window.on_mouse_event(move |event: &MouseExitEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble && !hold_exit.held.get() && hold_exit.over.replace(false) {
                on(scrub(event.position, Phase::Leave), window, cx);
            }
        });
    }
}
