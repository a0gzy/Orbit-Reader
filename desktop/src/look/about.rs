//! The page about a book: a small night of its own, with its cover as the light in it. It lies over the library and over the
//! statistics; who shows it opens it with `open` and puts the view as the last child of its page.
//!
//! Everything that is known of a book stands here once, and what a person may change is changed where it stands: a word becomes a
//! field when it is pressed (`words`). Under the words lies the whole book as the strip of its chapters (`strip`). At the right side stands
//! when it was read (`days`), and its file with what can be done with that (`file`).
mod days;
mod editions;
mod file;
mod gone;
mod strip;
mod words;

use super::*;
use crate::{
    book::Place,
    cloud::{CloudEvent, Kind},
    model::{Event, Stir, clock},
    start,
};
use file::{Anew, Question};
use gone::Gone;
pub use gone::Returned;
use std::time::Duration;
use strip::Strip;
use words::Edit;

/// The page, and the cover on it.
const PAGE: (f32, f32) = (1128., 604.);
const COVER: (f32, f32) = (304., 456.);
const EDGE: f32 = 36.;
/// Left edge of the words, and their width. A book that is not here has no file beside them.
const WORDS: (f32, f32) = (384., 456.);
/// The same of the file.
const FILE: (f32, f32) = (884., 208.);

pub struct About {
    kit: Kit,
    layer: Layer<usize>,
    editions: Option<editions::Dialog>,
    text: ScrollHandle,
    /// The chapters as a strip, and the day under the mouse.
    strip: Strip,
    day: Option<usize>,
    /// The word that is being changed.
    edit: Option<Edit>,
    /// Something that cannot be taken back waits for an answer.
    asks: Option<Question>,
    /// The clouds that the book was sent to while the page was open.
    sent: Vec<Kind>,
    /// Its file is read once more, or was.
    anew: Option<Anew>,
    /// All tags are shown, in the place of the description.
    all_tags: bool,
    /// The book of the page, also when it has just been closed.
    last: Option<usize>,
    /// A book that was taken off the shelf and can still be put back.
    gone: Option<Gone>,
}

impl EventEmitter<Asked> for About {}

impl About {
    pub fn new(kit: Kit, cx: &mut Context<Self>) -> Self {
        cx.observe(&kit.model, |_, _, cx| cx.notify()).detach();
        cx.subscribe(&kit.model, |this: &mut Self, _, stir: &Stir, cx| {
            if matches!(*stir, Stir::Renewed(book) if this.last == Some(book)) && this.anew.is_some() {
                this.anew = Some(Anew::Done);
                cx.notify();
            }
        })
        .detach();
        // The screen under the page says what was wrong.
        cx.subscribe(&kit.model, |this: &mut Self, _, event: &Event, cx| {
            if matches!(event, Event::Refused(_)) {
                this.anew = None;
                cx.notify();
            }
        })
        .detach();
        cx.observe(&kit.pictures, |_, _, cx| cx.notify()).detach();
        cx.observe(&kit.cloud, |_, _, cx| cx.notify()).detach();
        cx.subscribe(&kit.cloud, |this: &mut Self, _, event: &CloudEvent, cx| {
            if let CloudEvent::Sent(book, cloud) = event
                && this.last == Some(*book)
            {
                this.sent.push(*cloud);
                cx.notify();
            }
        })
        .detach();
        Self {
            layer: Layer::new(cx),
            editions: None,
            text: ScrollHandle::new(),
            strip: Strip::default(),
            day: None,
            edit: None,
            asks: None,
            sent: Vec::new(),
            anew: None,
            all_tags: false,
            last: None,
            gone: None,
            kit,
        }
    }

    pub fn is_open(&self) -> bool {
        self.layer.is_open()
    }

    pub fn open(&mut self, book: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.editions.is_some() && self.layer.is_open() {
            return;
        }
        self.editions = None;
        self.text.set_offset(Point::default());
        (self.day, self.edit, self.asks, self.anew, self.last) = (None, None, None, None, Some(book));
        self.all_tags = false;
        self.sent.clear();
        self.layer.open(book, Spot::Middle, window, cx);
        cx.notify();
    }

    /// The book that is the light of the screen under this page.
    fn lamp_book(&self, cx: &App) -> usize {
        if self.kit.screen == Screen::Stats { self.kit.told_book(cx) } else { self.kit.chosen.get() }
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.keep(window, cx);
        self.layer.close(window, cx);
        cx.notify();
    }

    fn read(&mut self, book: usize, window: &mut Window, cx: &mut Context<Self>) {
        let kit = self.kit.clone();
        let from = kit.model.read(cx).shelf().books.get(book).and_then(again);
        self.close(window, cx);
        // It is the cover of this page that flies and opens.
        let room = room();
        let place = [(room.w - PAGE.0) / 2. + EDGE, (room.h - PAGE.1) / 2. + EDGE, COVER.0, COVER.1];
        passage::starts(Seat { book, place, open: 0., light: palette::veil(book, false), lying: None });
        kit.read(book, from, window, cx);
    }

    fn sheet(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let shelf = self.kit.model.read(cx).shelf();
        let Some(book) = shelf.books.get(index) else { return div() };
        let own = night(index);
        let c = &own;
        let (w, h) = (if book.here() { PAGE.0 } else { WORDS.0 + WORDS.1 + EDGE }, PAGE.1);
        let middle = (EDGE + COVER.0 / 2., EDGE + COVER.1 / 2.);
        let light = halo(middle, 215., 230., c.glow.opacity(0.8));
        let picture = at(EDGE, EDGE).rounded(px(4.)).shadow(vec![shadow(16., 44., 0.6)]).child(picture(
            &self.kit,
            index,
            COVER,
            COVER,
            palette::veil(index, false),
            window,
            cx,
        ));
        let under = at(EDGE - 3., EDGE + COVER.1 + 12.)
            .w(px(COVER.0 + 6.))
            .flex()
            .items_center()
            .justify_between()
            .child(rating(&self.kit, index, 26., c, cx))
            .child(self.heart(index, book.favorite, c));
        let category = (book.favorite && book.here()).then(|| self.category(index, c, cx));
        let words = at(WORDS.0, 30.)
            .w(px(WORDS.1))
            .h(px(h - 30. - EDGE))
            .flex()
            .flex_col()
            .child(self.names(index, book, &shelf, c, cx))
            .children(self.figures(index, book, c, cx))
            .child(self.description(index, book, c, cx))
            .children(if book.here() { self.strip(index, book, c, cx) } else { self.days(index, book, c, cx).map(|days| days.mt(px(14.))) })
            .child(self.buttons(index, book, c, cx));
        let file = book.here().then(|| self.file(index, book, c, cx));
        div()
            .relative()
            .w(px(w))
            .h(px(h))
            .overflow_hidden()
            .rounded(px(20.))
            .bg(down(c.room, c.shelf))
            .border_1()
            .border_color(c.quiet.opacity(0.18))
            .shadow(vec![shadow(16., 56., 0.6)])
            .text_color(c.text)
            // Escape lets a word be as it was. The field itself would only empty it.
            .capture_action(cx.listener(|this, _: &keys::Back, window, cx| {
                if this.edit.is_some() {
                    this.leave_word(window, cx);
                    cx.stop_propagation();
                }
            }))
            .child(light)
            .child(picture)
            .child(under)
            .children(category)
            .child(words)
            .children(file)
            .child(
                at(w - 48., 12.)
                    .child(round_button("close", CROSS, 36., c).on_click(cx.listener(|this, _, window, cx| this.close(window, cx)))),
            )
    }

    /// How far it is read, chapters, hours. Of a book that is not here: where it is, or how much of it has come.
    fn figures(&self, index: usize, book: &Book, c: &Colours, cx: &App) -> Option<Div> {
        let fact = |value: SharedString, name: SharedString, colour: Hsla| {
            div().flex_none().child(figure(34., 34., value).text_color(colour)).child(say(600., 14., 18., name).text_color(c.soft))
        };
        if !book.here() {
            let coming = self.kit.cloud.read(cx).fetching(index);
            let (value, name) = match coming {
                Some(share) => (numbers::percent(share * 100.), t("about.coming")),
                None if in_folder(book) => (sentence(&state_words(book)), t("about.not.on.shelf")),
                None => (sentence(&state_words(book)), not_here(book)),
            };
            return Some(div().mt(px(16.)).child(fact(value, name, c.lamp)));
        }
        if book.chapters.is_empty() {
            return None;
        }
        let count = book.chapter_count();
        let read = match book.state {
            State::Unread => fact(sentence(&state_words(book)), SharedString::default(), c.lamp),
            _ => fact(numbers::percent(book.read()), t("ui.done"), c.lamp),
        };
        if book.fixed_pages() {
            let pages = fact(plural("ui.page.count", book.chapters.len() as u64), book.format.clone(), c.title);
            return Some(div().mt(px(14.)).flex().gap(px(28.)).child(read).child(pages));
        }
        let hours = match hours_read(book) {
            Some(hours) => fact(hours, t("about.hours.read"), c.title),
            None => {
                let speed = plural("about.speed", u64::from(book.words_per_minute));
                fact(fill("about.hours", &[("span", &numbers::rough_span(book.minutes))]), speed, c.title)
            }
        };
        Some(
            div()
                .mt(px(14.))
                .flex()
                .gap(px(28.))
                .child(read)
                .child(fact(count.to_string().into(), plural("about.chapters", count as u64), c.title))
                .child(hours),
        )
    }

    /// What the file says about the book; a long text scrolls. Its tags stand under it and stay in sight, two rows of them: some books have
    /// fifty, and all of those take the place of the text when they are asked for.
    fn description(&mut self, index: usize, book: &Book, c: &Colours, cx: &mut Context<Self>) -> Div {
        let empty = book.description.trim().is_empty();
        let text = if empty { t("about.no.text") } else { book.description.clone() };
        let (seen, all) = (self.text.bounds().size.height, self.text.max_offset().y);
        // A thin line at the side tells that there is more.
        let more = (all > gpui::px(1.) && seen > gpui::px(1.)).then(|| {
            let whole = design(seen + all);
            let (top, long) = (design(-self.text.offset().y) / whole, design(seen) / whole);
            div().absolute().right_0().top(relative(top)).h(relative(long)).w(px(3.)).rounded(px(1.5)).bg(c.quiet.opacity(0.6))
        });
        let text = div().relative().mt(px(14.)).flex_1().min_h_0().children(more).child(
            div().id("text").size_full().overflow_y_scroll().track_scroll(&self.text).pr(px(18.)).map(|place| match self.all_tags {
                true => place.child(self.tags(index, book, c, cx)),
                false => place.child(say(500., 16., 24., text).text_color(if empty { c.quiet } else { c.text })),
            }),
        );
        let tags = (!self.all_tags).then(|| self.tags(index, book, c, cx).mt(px(12.)));
        div().flex_1().min_h_0().flex().flex_col().child(text).children(tags)
    }

    /// The heart of a favourite.
    fn heart(&self, index: usize, on: bool, c: &Colours) -> Stateful<Div> {
        let kit = self.kit.clone();
        div()
            // Each state has its own name: the hint of the other one goes with the press.
            .id(("heart", usize::from(on)))
            .tooltip(hint(t(if on { "ui.favorite.off" } else { "ui.favorite.on" }), c))
            .p(px(3.))
            .cursor_pointer()
            .child(icon_on(24., HEART, 26., 1.9, if on { c.lamp } else { c.quiet }, on))
            .on_click(move |_, _, cx| toggle_favorite(&kit, index, cx))
    }

    fn buttons(&self, index: usize, book: &Book, c: &Colours, cx: &mut Context<Self>) -> Div {
        let (well, act) = (c.well, c.act);
        let row = div().mt(px(16.)).flex().flex_none().gap(px(10.));
        if !book.here() {
            return row.child(self.fetcher(index, book, c, cx));
        }
        let read = lamp_button("read", 48., c)
            .px(px(24.))
            .gap(px(10.))
            .child(say(
                700.,
                18.,
                22.,
                t(match book.state {
                    State::Finished => "ui.again",
                    State::Reading => "ui.go.on",
                    _ => "ui.begin",
                }),
            ))
            .child(sign_on(24., ARROW, 20., 2.6))
            .on_click(cx.listener(move |this, _, window, cx| this.read(index, window, cx)));
        let contents = div()
            .id("contents")
            .h(px(48.))
            .px(px(24.))
            .rounded(px(24.))
            .cursor_pointer()
            .flex()
            .items_center()
            .bg(well)
            .hover(move |s| s.bg(act))
            .child(say(700., 18., 22., t("ui.contents")))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.close(window, cx);
                this.kit.clone().read_contents(index, window, cx);
            }));
        row.child(read).child(contents)
    }

    /// Brings a book here that lies somewhere else. While it comes the button fills with the light of the lamp, and a press stops it.
    fn fetcher(&self, index: usize, book: &Book, c: &Colours, cx: &mut Context<Self>) -> Stateful<Div> {
        const WIDE: f32 = 210.;
        let (folder, share) = (in_folder(book), self.kit.cloud.read(cx).fetching(index));
        let words = t(match share {
            Some(_) => "about.stop",
            None if folder => "about.take",
            None => "ui.download",
        });
        let sign = if share.is_some() { CROSS } else { FETCH };
        let full = lamp_button("fetch", 48., c).w(px(WIDE)).gap(px(10.));
        let button = match share {
            None => full.child(say(700., 18., 22., words)).child(sign_on(24., sign, 20., 2.6)),
            Some(share) => full
                .relative()
                .overflow_hidden()
                .bg(c.well)
                .text_color(c.text)
                .hover(|s| s)
                .child(at(0., 0.).h_full().w(px(WIDE * share.clamp(0., 1.))).bg(c.lamp.opacity(0.4)))
                .child(say(700., 18., 22., words))
                .child(sign_on(24., sign, 18., 2.6)),
        };
        button.on_click(cx.listener(move |this, _, window, cx| {
            let kit = this.kit.clone();
            let cloud = kit.cloud.read(cx);
            match (cloud.fetching(index), cloud.asks_who(index, cx)) {
                (Some(_), _) => kit.cloud.update(cx, |cloud, cx| cloud.stop(index, cx)),
                (None, Some(wanted)) => {
                    this.close(window, cx);
                    kit.clouds(Some(wanted), window, cx);
                }
                (None, None) => kit.fetch(index, cx),
            }
        }))
    }
}

impl Render for About {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Whoever closes the page beside it has written what he has written.
        if !self.layer.is_open() && self.edit.is_some() {
            self.keep(window, cx);
        }
        let mut moving: Vec<&mut dyn Moves> = vec![&mut self.strip];
        moving.extend(self.gone.as_mut().map(|gone| gone as &mut dyn Moves));
        step(window, &mut moving);
        let back = self.line_back(cx);
        let layer = self.layer.show(window, cx).map(|(book, frame)| {
            if self.editions.is_some() {
                return self.edition_dialog(frame, cx);
            }
            // Escape and a press beside the page are a no to what is asked, before they close it.
            let close = cx.listener(|this, _: &Close, window, cx| match this.asks.take() {
                Some(_) => cx.notify(),
                None => this.close(window, cx),
            });
            // The room behind it is that of the book the screen shows.
            let floor = colours(self.lamp_book(cx)).floor;
            popover(frame, close).veil(floor.opacity(0.72)).child(self.sheet(book, window, cx))
        });
        // Release the parsed preview as soon as the closing animation ends.
        if layer.is_none() {
            self.editions = None;
        }
        // Tab leads from word to word, with or without one that is a field already.
        div().absolute().size_full().when(self.editions.is_none(), |page| page.on_key_down(cx.listener(Self::on_tab))).children(back).children(layer)
    }
}

/// The hours that a finished book took, the same number and the same rule as in the statistics. None when nobody counted them, or only those of
/// its last pages: then there is only the guess from its length, and that has to sound like one.
pub fn hours_read(book: &Book) -> Option<SharedString> {
    (book.state == State::Finished && book.is_timed()).then(|| numbers::span(book.spent))
}

/// Where a book opens that is finished and shall be read again: at its beginning. None for every other one, it opens where it was left.
pub fn again(book: &Book) -> Option<Place> {
    (book.state == State::Finished).then(Place::default)
}
