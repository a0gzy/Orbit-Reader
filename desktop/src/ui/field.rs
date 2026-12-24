//! A field for one line of text, as everybody knows it from Windows: caret, selection by keys and mouse, words,
//! clipboard, undo, a menu under the right button, input methods, text longer than the field. It draws only the text;
//! the ground, the edge and the sign beside it belong to the screen.
use super::{
    Close, Face, Frame, Item, Layer, MenuLook, Spot,
    fonts::Typeface,
    line::{Line, To},
    menu, now, popover, px, rest, since, still, t, win32,
};
use crate::keys::Back;
use gpui::{prelude::*, *};
use std::{
    ops::Range,
    time::{Duration, Instant},
};

#[derive(Clone, PartialEq, Debug)]
pub enum FieldEvent {
    /// The text is another one.
    Changed(SharedString),
    Enter,
    /// Into the list below the field, and back.
    Down,
    Up,
    /// It has given the keyboard back: Escape in the empty field, or a press beside it.
    Left,
}

#[derive(Clone)]
pub struct FieldLook {
    pub face: Face,
    pub weight: f32,
    pub size: f32,
    pub line: f32,
    pub ink: Hsla,
    /// The words that stand there while it is empty.
    pub faint: Hsla,
    pub caret: Hsla,
    pub selection: Hsla,
    pub menu: MenuLook,
}

pub struct Field {
    line: Line,
    hint: SharedString,
    look: FieldLook,
    focus: FocusHandle,
    /// Who had the keyboard before.
    before: Option<FocusHandle>,
    was_focused: bool,
    /// Of the last frame: the shaped text, where it stands, how far it is moved to the left.
    shaped: Option<ShapedLine>,
    bounds: Bounds<Pixels>,
    shift: Pixels,
    /// While the mouse selects: what the press took, a place, a word or everything.
    taking: Option<Range<usize>>,
    caret_on: bool,
    active_since: Instant,
    blinking: Option<Task<()>>,
    menu: Layer<()>,
}

impl EventEmitter<FieldEvent> for Field {}

impl Focusable for Field {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

/// The caret stands still after this time without a key, as Windows has it: then nothing is drawn any more.
const BLINKS_FOR: Duration = Duration::from_secs(5);

impl Field {
    pub fn new(hint: impl Into<SharedString>, look: FieldLook, cx: &mut Context<Self>) -> Self {
        Self {
            line: Line::new(200),
            hint: hint.into(),
            look,
            focus: cx.focus_handle(),
            before: None,
            was_focused: false,
            shaped: None,
            bounds: Bounds::default(),
            shift: Pixels::ZERO,
            taking: None,
            caret_on: true,
            active_since: now(),
            blinking: None,
            menu: Layer::new(cx),
        }
    }

    pub fn text(&self) -> SharedString {
        self.line.text().to_owned().into()
    }

    pub fn is_empty(&self) -> bool {
        self.line.text().is_empty()
    }

    /// Another text from the program; nobody is told.
    pub fn set_text(&mut self, text: &str, cx: &mut Context<Self>) {
        self.line.set(text);
        cx.notify();
    }

    /// Empties it as if somebody had deleted the text.
    pub fn clear(&mut self, cx: &mut Context<Self>) {
        if !self.is_empty() {
            self.line.set("");
            self.changed(cx);
        }
    }

    pub fn set_look(&mut self, look: FieldLook, cx: &mut Context<Self>) {
        self.look = look;
        cx.notify();
    }

    pub fn is_focused(&self, window: &Window) -> bool {
        self.focus.is_focused(window)
    }

    /// Gives it the keyboard; what stands there is selected, so typing replaces it.
    pub fn focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.take_focus(window, cx);
        self.line.select_all();
        self.wake(cx);
    }

    fn take_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.focus.is_focused(window) {
            self.before = window.focused(cx);
            window.focus(&self.focus, cx);
        }
    }

    /// Gives the keyboard back to who had it.
    pub fn leave(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.focus.is_focused(window) {
            match self.before.take().filter(|before| before.is_rendered(window)) {
                Some(before) => window.focus(&before, cx),
                None => window.blur(cx),
            }
            cx.emit(FieldEvent::Left);
            cx.notify();
        }
    }

    fn changed(&mut self, cx: &mut Context<Self>) {
        cx.emit(FieldEvent::Changed(self.text()));
        self.wake(cx);
    }

    /// Shows the caret and starts its blinking anew.
    fn wake(&mut self, cx: &mut Context<Self>) {
        (self.caret_on, self.active_since) = (true, now());
        cx.notify();
        let (blink, _) = win32::caret();
        let Some(blink) = blink.filter(|_| !still()) else {
            self.blinking = None;
            return;
        };
        self.blinking = Some(cx.spawn(async move |this, cx| {
            loop {
                rest(Duration::from_millis(blink as u64), cx).await;
                let goes_on = this.update(cx, |this, cx| {
                    let over = since(this.active_since) > BLINKS_FOR || !this.was_focused;
                    this.caret_on = over || !this.caret_on;
                    cx.notify();
                    !over
                });
                if !goes_on.unwrap_or(false) {
                    return;
                }
            }
        }));
    }

    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Keystroke { modifiers: m, key, .. } = &event.keystroke;
        if m.alt || m.platform {
            return;
        }
        let (ctrl, shift) = (m.control, m.shift);
        match (key.as_str(), ctrl) {
            ("left", _) => self.go(if ctrl { To::WordLeft } else { To::Left }, shift, cx),
            ("right", _) => self.go(if ctrl { To::WordRight } else { To::Right }, shift, cx),
            ("home", _) => self.go(To::Start, shift, cx),
            ("end", _) => self.go(To::End, shift, cx),
            ("backspace", _) => self.delete(if ctrl { To::WordLeft } else { To::Left }, cx),
            ("delete", _) if shift => self.cut(cx),
            ("delete", _) => self.delete(if ctrl { To::WordRight } else { To::Right }, cx),
            ("insert", true) => self.copy(cx),
            ("insert", false) if shift => self.paste(cx),
            ("a", true) => {
                self.line.select_all();
                self.wake(cx);
            }
            ("c", true) => self.copy(cx),
            ("x", true) => self.cut(cx),
            ("v", true) => self.paste(cx),
            ("z", true) if shift => self.step(Line::redo, cx),
            ("z", true) => self.step(Line::undo, cx),
            ("y", true) => self.step(Line::redo, cx),
            ("enter", false) => cx.emit(FieldEvent::Enter),
            ("up", false) => cx.emit(FieldEvent::Up),
            ("down", false) => cx.emit(FieldEvent::Down),
            _ => return,
        }
        cx.stop_propagation();
        window.prevent_default();
    }

    fn go(&mut self, to: To, select: bool, cx: &mut Context<Self>) {
        self.line.go(to, select);
        self.wake(cx);
    }

    fn delete(&mut self, to: To, cx: &mut Context<Self>) {
        if self.line.delete(to) { self.changed(cx) } else { self.wake(cx) }
    }

    fn step(&mut self, step: fn(&mut Line) -> bool, cx: &mut Context<Self>) {
        if step(&mut self.line) {
            self.changed(cx);
        }
    }

    fn copy(&mut self, cx: &mut Context<Self>) {
        if !self.line.selection().is_empty() {
            clipboard::write(self.line.selected().to_owned(), cx);
        }
    }

    fn cut(&mut self, cx: &mut Context<Self>) {
        if !self.line.selection().is_empty() {
            self.copy(cx);
            self.delete(To::Left, cx);
        }
    }

    fn paste(&mut self, cx: &mut Context<Self>) {
        if let Some(text) = clipboard::read(cx)
            && self.line.insert(None, &text)
        {
            self.changed(cx);
        }
    }

    /// The letter nearest to a point of the window.
    fn place(&self, at: Point<Pixels>) -> usize {
        let Some(shaped) = &self.shaped else { return 0 };
        self.line.whole(shaped.closest_index_for_x(at.x - self.bounds.left() + self.shift).min(self.line.text().len()))
    }

    fn press(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.take_focus(window, cx);
        // The window would give the keyboard to the field once more, and to nobody else.
        window.prevent_default();
        cx.stop_propagation();
        let at = self.place(event.position);
        let took = match event.click_count {
            0 | 1 => at..at,
            2 => self.line.word_at(at),
            _ => 0..self.line.text().len(),
        };
        if event.modifiers.shift && event.click_count < 2 {
            self.line.go(To::At(at), true);
            let anchor = if self.line.reversed() { self.line.selection().end } else { self.line.selection().start };
            self.taking = Some(anchor..anchor);
        } else {
            self.line.select(took.clone());
            self.taking = Some(took);
        }
        self.wake(cx);
    }

    /// The mouse moves while pressed: whole words after a double click.
    fn pull(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(took) = self.taking.clone() else { return };
        let at = self.place(at);
        let reach = if took.is_empty() { at..at } else { self.line.word_at(at) };
        let select = if at < took.start { took.end..reach.start.min(took.start) } else { took.start..reach.end.max(took.end) };
        self.line.select(select);
        self.wake(cx);
    }

    fn open_menu(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.take_focus(window, cx);
        window.prevent_default();
        cx.stop_propagation();
        let at = self.place(event.position);
        if !self.line.selection().contains(&at) {
            self.line.go(To::At(at), false);
        }
        self.menu.open((), Spot::At(event.position), window, cx);
        cx.notify();
    }

    fn menu(&self, frame: Frame, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity();
        let act = move |act: fn(&mut Self, &mut Context<Self>)| {
            let this = this.clone();
            move |window: &mut Window, cx: &mut App| {
                this.update(cx, |this, cx| {
                    this.menu.close(window, cx);
                    act(this, cx);
                });
            }
        };
        let selected = !self.line.selection().is_empty();
        let items = vec![
            Item::new(t("ui.field.undo"), act(|this, cx| this.step(Line::undo, cx))).hint("Ctrl+Z").on(self.line.can_undo()),
            Item::gap(),
            Item::new(t("ui.field.cut"), act(|this, cx| this.cut(cx))).hint("Ctrl+X").on(selected),
            Item::new(t("ui.field.copy"), act(|this, cx| this.copy(cx))).hint("Ctrl+C").on(selected),
            Item::new(t("ui.field.paste"), act(|this, cx| this.paste(cx))).hint("Ctrl+V").on(clipboard::read(cx).is_some()),
            Item::gap(),
            Item::new(
                t("ui.field.all"),
                act(|this, cx| {
                    this.line.select_all();
                    this.wake(cx);
                }),
            )
            .hint("Ctrl+A")
            .on(!self.is_empty()),
        ];
        popover(frame, cx.listener(|this, _: &Close, window, cx| this.menu.close(window, cx)))
            .light()
            .child(menu::menu(&self.look.menu, items))
    }
}

impl Render for Field {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focused = self.focus.is_focused(window) || self.menu.is_open();
        if focused != std::mem::replace(&mut self.was_focused, focused) && focused {
            self.wake(cx);
        }
        let menu = self.menu.show(window, cx).map(|(_, frame)| self.menu(frame, cx).into_any_element());
        div()
            .id("field")
            .key_context("Field")
            .track_focus(&self.focus)
            .cursor(CursorStyle::IBeam)
            .w_full()
            .on_key_down(cx.listener(Self::key))
            // Escape first empties the field. In an empty one it gives the keyboard back, and closes the layer around it.
            .on_action(cx.listener(|this, _: &Back, window, cx| {
                if !this.is_empty() {
                    this.clear(cx);
                    return;
                }
                let in_layer = window.context_stack().iter().any(|context| context.contains("Layer"));
                this.leave(window, cx);
                if in_layer {
                    cx.propagate();
                }
            }))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::press))
            .on_mouse_down(MouseButton::Right, cx.listener(Self::open_menu))
            .on_mouse_down_out(cx.listener(|this, _, window, cx| {
                if !this.menu.is_open() {
                    this.leave(window, cx);
                }
            }))
            .typeface(self.look.face, self.look.weight, self.look.size, self.look.line)
            .text_color(self.look.ink)
            .child(FieldText { field: cx.entity() })
            .children(menu)
    }
}

impl EntityInputHandler for Field {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        actual: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let own = self.line.at_utf16(range.start)..self.line.at_utf16(range.end);
        actual.replace(self.line.to_utf16(own.start)..self.line.to_utf16(own.end));
        self.line.text().get(own).map(str::to_owned)
    }

    fn selected_text_range(&mut self, _: bool, _: &mut Window, _: &mut Context<Self>) -> Option<UTF16Selection> {
        let own = self.line.selection();
        Some(UTF16Selection { range: self.line.to_utf16(own.start)..self.line.to_utf16(own.end), reversed: self.line.reversed() })
    }

    fn set_selected_text_range(&mut self, range: Range<usize>, _: &mut Window, cx: &mut Context<Self>) {
        let own = self.line.at_utf16(range.start)..self.line.at_utf16(range.end);
        self.line.select(own);
        self.wake(cx);
    }

    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(self.line.to_utf16(self.line.text().len()))
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.line.marked.as_ref().map(|own| self.line.to_utf16(own.start)..self.line.to_utf16(own.end))
    }

    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.line.marked = None;
        cx.notify();
    }

    fn replace_text_in_range(&mut self, range: Option<Range<usize>>, text: &str, _: &mut Window, cx: &mut Context<Self>) {
        let own = range.map(|range| self.line.at_utf16(range.start)..self.line.at_utf16(range.end)).or(self.line.marked.clone());
        if self.line.insert(own, text) {
            self.changed(cx);
        }
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        select: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let own = range
            .map(|range| self.line.at_utf16(range.start)..self.line.at_utf16(range.end))
            .or(self.line.marked.clone())
            .unwrap_or_else(|| self.line.selection());
        // The wish counts from the start of the new text, in units of UTF-16.
        let bytes = |units: usize| {
            text.char_indices()
                .scan(0, |sum, (i, c)| {
                    let here = *sum;
                    *sum += c.len_utf16();
                    Some((here, i))
                })
                .find(|(here, _)| *here >= units)
                .map_or(text.len(), |(_, i)| i)
        };
        let select = select.map(|select| own.start + bytes(select.start)..own.start + bytes(select.end));
        self.line.mark(own, text, select);
        self.changed(cx);
    }

    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let shaped = self.shaped.as_ref().filter(|shaped| shaped.text == self.line.text())?;
        let x = |at: usize| bounds.left() - self.shift + shaped.x_for_index(self.line.at_utf16(at));
        Some(Bounds::from_corners(point(x(range.start), bounds.top()), point(x(range.end), bounds.bottom())))
    }

    fn selection_bounds_for_range(
        &mut self,
        range: Range<usize>,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Bounds<Pixels>> {
        self.bounds_for_range(range, bounds, window, cx).into_iter().collect()
    }

    fn character_index_for_point(&mut self, at: Point<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(self.line.to_utf16(self.place(at)))
    }
}

/// The clipboard of Windows; while the program is played by itself one of its own, because that of the person at this
/// computer is not ours to change or to show on pictures.
pub mod clipboard {
    use gpui::{App, ClipboardItem};
    use std::cell::RefCell;

    thread_local! {
        static OWN: RefCell<Option<String>> = const { RefCell::new(None) };
    }

    pub fn write(text: String, cx: &App) {
        if crate::play::playing() { OWN.set(Some(text)) } else { cx.write_to_clipboard(ClipboardItem::new_string(text)) }
    }

    pub fn read(cx: &App) -> Option<String> {
        if crate::play::playing() { OWN.with_borrow(Clone::clone) } else { cx.read_from_clipboard().and_then(|item| item.text()) }
    }
}

/// How far the text goes to the left, so that the caret is seen and no room stays empty at the end.
fn shift(before: f32, caret: f32, text: f32, room: f32) -> f32 {
    let most = (text - room).max(0.);
    // A little ahead of the caret, to see where one goes.
    let margin = (room * 0.12).min(24.);
    let low = (caret + margin - room).max(0.);
    let high = (caret - margin).max(0.);
    before.clamp(low.min(most), high.min(most).max(low.min(most)))
}

struct FieldText {
    field: Entity<Field>,
}

impl Element for FieldText {
    type RequestLayoutState = ();
    type PrepaintState = Option<(ShapedLine, bool)>;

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
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = window.line_height().into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let style = window.text_style();
        let size = style.font_size.to_pixels(window.rem_size());
        self.field.update(cx, |field, _| {
            let empty = field.is_empty();
            let text = if empty { field.hint.clone() } else { field.text() };
            let run = |len| TextRun {
                len,
                font: style.font(),
                color: if empty { field.look.faint } else { style.color },
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            let runs = match field.line.marked.clone().filter(|_| !empty) {
                Some(marked) => {
                    let line = UnderlineStyle { color: Some(style.color), thickness: px(1.), wavy: false };
                    let middle = TextRun { underline: Some(line), ..run(marked.len()) };
                    vec![run(marked.start), middle, run(text.len() - marked.end)].into_iter().filter(|run| run.len > 0).collect()
                }
                None => vec![run(text.len())],
            };
            let shaped = window.text_system().shape_line(text, size, &runs, None);
            if empty {
                field.shift = Pixels::ZERO;
            } else {
                let caret = f32::from(shaped.x_for_index(field.line.caret()));
                field.shift = gpui::px(shift(f32::from(field.shift), caret, f32::from(shaped.width()) + 2., f32::from(bounds.size.width)));
            }
            field.bounds = bounds;
            field.shaped = Some(shaped.clone());
            Some((shaped, empty))
        })
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        shown: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some((shaped, empty)) = shown.take() else { return };
        let field = self.field.read(cx);
        let (focus, focused, shift) = (field.focus.clone(), field.was_focused, field.shift);
        let (selection, caret, look, caret_on) = (field.line.selection(), field.line.caret(), field.look.clone(), field.caret_on);
        let taking = field.taking.is_some();
        // Also when the program is not the one in front, if it is played by itself: the caret has to be on the picture.
        let front = window.is_window_active() || crate::play::playing();
        window.handle_input(&focus, ElementInputHandler::new(bounds, self.field.clone()), cx);
        let height = window.line_height();
        // Letters may stand a little over the edges at both ends.
        let mask = Bounds::from_corners(bounds.origin - point(px(1.), px(4.)), bounds.bottom_right() + point(px(2.), px(4.)));
        window.with_content_mask(Some(ContentMask { bounds: mask }), |window| {
            let x = |at: usize| bounds.left() - shift + if empty { Pixels::ZERO } else { shaped.x_for_index(at) };
            if focused && !selection.is_empty() {
                let area = Bounds::from_corners(point(x(selection.start), bounds.top()), point(x(selection.end), bounds.bottom()));
                let colour = if front { look.selection } else { look.selection.opacity(0.6) };
                window.paint_quad(fill(area, colour));
            }
            let _ = shaped.paint(point(bounds.left() - shift, bounds.top()), height, TextAlign::Left, None, window, cx);
            if focused && front && caret_on && selection.is_empty() {
                let (_, width) = win32::caret();
                let width = (width as f32).max(1.) * super::scale().max(1.);
                let tall = px(look.size * 1.25).min(height);
                let top = bounds.top() + (height - tall) / 2.;
                window.paint_quad(fill(Bounds::new(point(x(caret), top), size(gpui::px(width), tall)), look.caret));
            }
        });
        if taking {
            let (moved, up) = (self.field.clone(), self.field.clone());
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture {
                    moved.update(cx, |field, cx| {
                        if event.pressed_button == Some(MouseButton::Left) { field.pull(event.position, cx) } else { field.taking = None }
                    });
                    cx.stop_propagation();
                }
            });
            window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture {
                    up.update(cx, |field, cx| {
                        field.taking = None;
                        cx.notify();
                    });
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::shift;

    #[test]
    fn the_caret_stays_in_view() {
        assert_eq!(shift(0., 50., 100., 200.), 0.);
        // At the end of a long text, back to the start, a step inside.
        let end = shift(0., 500., 500., 200.);
        assert_eq!(end, 300.);
        assert_eq!(shift(end, 0., 500., 200.), 0.);
        assert_eq!(shift(end, 450., 500., 200.), 300.);
        let left = shift(end, 310., 500., 200.);
        assert!(left < 310. && left > 200.);
        // Text that became shorter leaves no gap.
        assert_eq!(shift(300., 210., 210., 200.), 10.);
    }
}
