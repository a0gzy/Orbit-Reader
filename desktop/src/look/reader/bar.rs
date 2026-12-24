//! The bar that floats over the ground, the words in the corners beside it, and the top of the window. All of it goes away while
//! somebody reads.
use super::*;

const LIST: &str = "M4.5 6.5H5.5M4.5 12H5.5M4.5 17.5H5.5M9.5 6.5H19.5M9.5 12H19.5M9.5 17.5H16";

/// The bar in the sketch: its top, width and height.
pub const TOP: f32 = 826.;
pub const WIDE: f32 = 1060.;
const HIGH: f32 = 52.;

impl Reading {
    /// A button with a sign, a word and perhaps a number, its key under the mouse. `on` while its layer is open.
    fn word_button(&self, id: &'static str, (d, key): (&'static str, &'static str), words: SharedString, on: bool) -> Stateful<Div> {
        let paper = self.paper.at;
        let button = paper.press(id).h(px(36.)).px(px(12.)).mx(px(-12.)).gap(px(8.)).rounded(px(18.));
        let button = button.child(div().text_color(paper.soft).child(glyph(d, 20.))).child(say(600., 15., 18., words).whitespace_nowrap());
        // The word lies where the list opens.
        if on { button.bg(paper.well) } else { button.tooltip(paper.hint(t(key))) }
    }

    fn opens(&self, button: Stateful<Div>, what: Open, cx: &Context<Self>) -> Stateful<Div> {
        button.on_click(cx.listener(move |this, _, window, cx| this.toggle(what.clone(), window, cx)))
    }

    /// A small round button with less or more on it; pale when there is no more.
    fn step(&self, id: &'static str, more: bool, can: bool, hint: SharedString) -> Stateful<Div> {
        let paper = self.paper.at;
        let button = paper.round(id, if more { PLUS } else { MINUS }, 32.).tooltip(paper.hint(hint));
        if can { button } else { button.opacity(0.35) }
    }

    /// The button of the search, or, while words are looked for, how many there are and the way from one to the next.
    fn search_button(&self, open: bool, cx: &Context<Self>) -> AnyElement {
        let (paper, reader) = (self.paper.at, self.kit.reader.read(cx));
        let count = reader.found().len();
        if open || reader.query().is_empty() {
            let button = self.word_button("search", (SEARCH, "reader.search.key"), t("reader.search"), open);
            return self.opens(button, Open::Search, cx).into_any_element();
        }
        let words = match self.hit {
            _ if count == 0 => t("reader.search.none"),
            Some(hit) => fill("reader.search.at", &[("n", &(hit + 1).to_string()), ("all", &count.to_string())]),
            None => plural("reader.search.sum", count as u64),
        };
        let button = self.word_button("search", (SEARCH, "reader.search.key"), words, false).mr(px(0.));
        let go = |id: &'static str, d: &'static str, forward: bool, hint: &'static str| {
            let next = cx.listener(move |this: &mut Self, _: &ClickEvent, _, cx| this.next_hit(forward, cx));
            paper.round(id, d, 30.).tooltip(paper.hint(t(hint))).on_click(next)
        };
        let (before, after) = (go("before", BEFORE, false, "reader.search.before"), go("after", AFTER, true, "reader.search.after"));
        let stop = paper.round("forget", CROSS, 30.).tooltip(paper.hint(t("reader.search.stop")));
        let stop = stop.on_click(cx.listener(|this, _, _, cx| this.forget_search(cx)));
        let button = self.opens(button, Open::Search, cx);
        div()
            .flex()
            .items_center()
            .mr(px(-12.))
            .child(button)
            .when(count > 0, |all| all.child(before).child(after))
            .child(stop)
            .into_any_element()
    }

    fn papers(&self, cx: &Context<Self>) -> Div {
        let (paper, book, theme) = (self.paper.at, self.book.unwrap_or(0), prefs(cx).theme);
        let sample = |sort: Sort| {
            let chosen = sort == self.letters.paper;
            div()
                .id(("paper", sort as usize))
                .relative()
                .size(px(28.))
                .rounded(px(14.))
                .border_2()
                .border_color(if chosen { paper.lamp } else { paper.quiet.opacity(0.35) })
                .cursor_pointer()
                .when(!chosen, |sample| sample.hover(|s| s.border_color(paper.quiet)))
                .tooltip(paper.hint(sort.name()))
                // The ground reaches half under the ring: as a ground of the ring itself a light one would shine out around it.
                .child(at(-1., -1.).child(sort.disc(self.letters.paper, book, theme, 26.)))
                .on_click(cx.listener(move |this, _, _, cx| this.choose_paper(sort, cx)))
        };
        div().flex().flex_none().gap(px(7.)).children(Sort::ALL.map(sample))
    }

    /// The bar with its layers.
    pub fn bar(&self, opened: Option<(Open, Frame)>, cx: &mut Context<Self>) -> Div {
        let paper = self.paper.at;
        let open = self.layer.get().cloned();
        let is = |what: Open| open.as_ref() == Some(&what);
        let (mut lists, mut letters) = (None, None);
        if let Some((what, frame)) = opened {
            let close = cx.listener(|this, _: &Close, window, cx| this.close(window, cx));
            match what {
                Open::Type => letters = Some(popover(frame, close).edge(Edge::Middle).gap(22.).child(self.type_sheet(cx))),
                // All lists stand in the same place: from one to the other only the content changes.
                what => {
                    let list = popover(frame, close).gap(14.).child(self.list_sheet(&what, cx));
                    // The list of the search makes way for the word on the page.
                    lists = Some(at(self.aside.at.round(), 0.).w_full().h_full().child(list));
                }
            }
        }
        let reader = self.kit.reader.read(cx);
        let (marks, auto, speed) = (reader.marks().len(), reader.auto(), reader.auto_speed());
        let gap = || div().w(px(1.)).h(px(24.)).flex_none().bg(paper.quiet.opacity(0.22));
        let resize = |more: bool| cx.listener(move |this: &mut Self, _: &ClickEvent, _, cx| this.bigger(if more { 1. } else { -1. }, cx));
        let pace = |more: bool| cx.listener(move |this: &mut Self, _: &ClickEvent, _, cx| this.pace(more, cx));
        let size = self.letters.size;
        let name = title(19., 24., t("reader.letters")).whitespace_nowrap();
        let letters_button =
            paper.press("letters").h(px(36.)).px(px(9.)).gap(px(7.)).rounded(px(18.)).when(is(Open::Type), |b| b.bg(paper.well));
        let letters_button = letters_button.child(name).child(figure(22., 24., numbers::decimal(size)));
        // Over the open layer the hint would cover the size.
        let letters_button = letters_button.when(!is(Open::Type), |button| button.tooltip(paper.hint(t("reader.type"))));
        let letters_button = self.opens(letters_button, Open::Type, cx);
        let running = auto.is_some_and(|auto| !auto.held);
        let play = paper
            .glowing("auto", 38.)
            .w(px(38.))
            .mr(px(6.))
            .child(if running { icon_on(24., PAUSE, 21., 2.8, paper.ink, false) } else { icon_on(24., PLAY, 21., 1., paper.ink, true) })
            .tooltip(paper.hint(t(if running { "ui.auto.pause" } else { "ui.auto" })))
            .on_click(cx.listener(|this, _, window, cx| this.play(window, cx)));
        let words = plural("ui.speed", speed as u64);
        let (number, rest) = words.split_once(char::is_whitespace).unwrap_or((&words, ""));
        let pace_words = div()
            .px(px(3.))
            .flex()
            .items_center()
            .gap(px(6.))
            .child(figure(22., 24., number.to_owned()))
            .child(say(500., 14., 18., rest.to_owned()).whitespace_nowrap().text_color(paper.hush));
        let pace_group = div()
            .flex()
            .flex_none()
            .items_center()
            .child(play)
            .child(self.step("slower", false, speed > SLOWEST, t("reader.auto.slower")).on_click(pace(false)))
            .child(pace_words)
            .child(self.step("faster", true, speed < FASTEST, t("reader.auto.faster")).on_click(pace(true)));
        let size_group = div()
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .child(self.step("smaller", false, size > page::SMALLEST, t("reader.smaller")).on_click(resize(false)))
            .child(div().mx(px(-4.)).child(letters_button))
            .child(self.step("bigger", true, size < page::LARGEST, t("reader.bigger")).on_click(resize(true)))
            .children(letters);
        let contents = self.word_button("contents", (LIST, "reader.contents.key"), t("ui.contents"), is(Open::Contents));
        let flags = self.word_button("marks", (FLAG, "reader.marks.key"), t("ui.marks"), is(Open::Marks));
        let flags = flags.when(marks > 0, |flags| flags.child(figure(20., 22., marks.to_string()).text_color(paper.quiet)));
        let bar = div()
            .id("bar")
            .relative()
            .w(px(WIDE))
            .h(px(HIGH))
            .pl(px(24.))
            .pr(px(16.))
            .rounded(px(HIGH / 2.))
            .bg(paper.shelf)
            .border_1()
            .border_color(paper.quiet.opacity(0.14))
            .shadow(vec![shadow(12., 36., 0.45)])
            .text_color(paper.text)
            .typeface(Face::Sans, 600., 15., 18.)
            .occlude()
            .flex()
            .items_center()
            .justify_between()
            .child(self.opens(contents, Open::Contents, cx))
            .child(self.opens(flags, Open::Marks, cx))
            .child(self.search_button(is(Open::Search), cx))
            .child(gap())
            .child(size_group)
            .child(self.papers(cx))
            .child(gap())
            .child(pace_group)
            .children(lists)
            .opacity(self.calm.bar_seen());
        at((room().w - WIDE) / 2., room().bottom(TOP) + self.calm.bar_down).w(px(WIDE)).h(px(HIGH)).child(bar)
    }

    /// Time to the end of the chapter and of the book, from `held` while the hand pulls the lamp. At the end nothing is left to say.
    pub fn corners_below(&self, held: Option<f32>, cx: &App) -> Vec<Div> {
        let (reader, paper, seen) = (self.kit.reader.read(cx), self.paper.at, self.calm.bar_seen());
        if seen <= 0. {
            return Vec::new();
        }
        let left = reader.left();
        let (chapter, all) = held.zip(self.book).map_or((left.chapter_minutes, left.book_minutes), |(share, book)| {
            let shelf = self.kit.model.read(cx).shelf();
            let Some(book) = shelf.books.get(book) else { return (0, 0) };
            let (chapter, all) = book.words_left(reader.peek(share).place);
            let speed = reader.auto().map_or(book.words_per_minute, |auto| auto.speed);
            (minutes(chapter, speed), minutes(all, speed))
        });
        let words = |time: u32, key: &str| {
            let share = if time == 0 { 0. } else { seen };
            let number = figure(26., 27., numbers::span(time)).text_color(paper.title);
            div()
                .opacity(share)
                .flex()
                .flex_col()
                .child(number)
                .child(say(500., 14., 18., t(key)).whitespace_nowrap().text_color(paper.quiet))
        };
        let y = room().bottom(830.) + self.calm.bar_down;
        vec![
            at(MARGIN, y).child(words(chapter, "ui.to.chapter")),
            at(room().right(1440. - MARGIN - 140.), y).w(px(140.)).child(words(all, "ui.to.book").items_end()),
        ]
    }

    /// The top of the window: the same bar as on the other screens, but here it goes away.
    pub fn top(&self, window: &Window, cx: &App) -> Div {
        top_bar(&self.passage, &self.paper.at, Vec::new(), self.calm.top_seen(), window, cx).top(px(-self.calm.top_up))
    }
}
