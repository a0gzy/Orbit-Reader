//! The bar that floats over the ground, the words in the corners beside it, and the top of the window. All of it goes away while
//! somebody reads.
use super::*;
use crate::app::Topic;

const LIST: &str = "M4.5 6.5H5.5M4.5 12H5.5M4.5 17.5H5.5M9.5 6.5H19.5M9.5 12H19.5M9.5 17.5H16";

/// The bar in the sketch: its top, width and height.
pub const TOP: f32 = 826.;
pub const WIDE: f32 = 1000.;
const HIGH: f32 = 60.;
pub const FOOTER: f32 = 44.;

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

    pub(super) fn papers(&self, cx: &Context<Self>) -> Div {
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
        let pace = |more: bool| cx.listener(move |this: &mut Self, _: &ClickEvent, _, cx| this.pace(more, cx));
        let name = title(20., 24., t("reader.letters")).whitespace_nowrap().text_color(paper.soft);
        let letters_button =
            paper.press("letters").h(px(40.)).px(px(12.)).gap(px(8.)).rounded(px(20.)).when(is(Open::Type), |b| b.bg(paper.well));
        let letters_button = letters_button.child(name).child(say(600., 15., 18., t("settings.text")));
        // Over the open layer the hint would cover the size.
        let letters_button = letters_button.when(!is(Open::Type), |button| button.tooltip(paper.hint(t("reader.type"))));
        let letters_button = self.opens(letters_button, Open::Type, cx);
        let light = paper.sky[0].l > 0.5;
        let next = if light { Sort::Night } else { Sort::Day };
        let icon = if light {
            "M20 14A8.5 8.5 0 0 1 10 4A8.5 8.5 0 1 0 20 14Z"
        } else {
            "M17 12A5 5 0 1 1 7 12A5 5 0 1 1 17 12M12 2V4M12 20V22M2 12H4M20 12H22M5 5L6.5 6.5M17.5 17.5L19 19M5 19L6.5 17.5M17.5 6.5L19 5"
        };
        let day = paper
            .round("day-night", icon, 40.)
            .tooltip(paper.hint(next.name()))
            .on_click(cx.listener(move |this, _, _, cx| this.choose_paper(next, cx)));
        let running = auto.is_some_and(|auto| !auto.held);
        let play = paper
            .glowing("auto", 38.)
            .w(px(38.))
            .mr(px(6.))
            .child(if running { icon_on(24., PAUSE, 21., 2.8, paper.ink, false) } else { icon_on(24., PLAY, 21., 1., paper.ink, true) })
            .tooltip(paper.hint(t(if running { "ui.auto.pause" } else { "ui.auto" })))
            .on_click(cx.listener(|this, _, window, cx| this.play(window, cx)));
        let pace_group = div().flex().flex_none().items_center().child(play).map(|group| {
            if auto.is_some() {
                group
                    .child(self.step("slower", false, speed > SLOWEST, t("reader.auto.slower")).on_click(pace(false)))
                    .child(figure(22., 24., speed.to_string()).text_color(paper.title))
                    .child(self.step("faster", true, speed < FASTEST, t("reader.auto.faster")).on_click(pace(true)))
            } else {
                group.child(
                    say(600., 15., 18., t("settings.speed"))
                        .whitespace_nowrap()
                        .id("auto-label")
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, window, cx| this.play(window, cx))),
                )
            }
        });
        let type_group = div().relative().child(letters_button).children(letters);
        let settings = paper.round("reading-settings", SLIDERS, 40.).tooltip(paper.hint(t("settings.page"))).on_click(cx.listener(
            |this, _, window, cx| {
                this.close(window, cx);
                this.kit.clone().settings(Topic::Page, window, cx);
            },
        ));
        let contents =
            self.word_button("contents", (LIST, "reader.contents.key"), t("ui.contents"), is(Open::Contents) || is(Open::Pictures));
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
            .child(day)
            .child(self.opens(contents, if is(Open::Pictures) { Open::Pictures } else { Open::Contents }, cx))
            .child(self.opens(flags, Open::Marks, cx))
            .child(self.search_button(is(Open::Search), cx))
            .child(pace_group)
            .child(type_group)
            .child(settings)
            .children(lists)
            .opacity(self.calm.bar_seen());
        at((room().w - WIDE) / 2., room().bottom(TOP) + self.calm.bar_down).w(px(WIDE)).h(px(HIGH)).child(bar)
    }

    /// The quiet footer stays inside the existing bottom margin. The chapter arc takes over when the menu appears.
    pub fn footer(&self, cx: &App) -> Option<Div> {
        let opacity = 1. - self.calm.arc_seen();
        if opacity <= 0. {
            return None;
        }
        let fixed = self.kit.model.read(cx).shelf().books.get(self.book?)?.fixed_pages();
        let progress = self.kit.reader.read(cx).footer(fixed)?;
        let (paper, settings) = (self.paper.at, &prefs(cx).reading);
        // Even at maximum side margins leave enough room for both translated time labels.
        let left = self.shape().stand.left.min((room().w - WIDE) / 2.);
        let width = room().w - left * 2.;
        let pages = if progress.first == progress.last {
            progress.first.to_string()
        } else {
            format!("{}\u{2013}{}", progress.first, progress.last)
        };
        let label = t(if fixed { "ui.pages" } else { "reader.chapter.pages" });
        let value = |text: SharedString| say(600., 15., 20., text).whitespace_nowrap().text_color(paper.soft);
        let caption = |text: SharedString| say(500., 15., 20., text).whitespace_nowrap().text_color(paper.quiet);
        let group = || div().flex().gap(px(7.)).items_center();
        let time =
            |minutes, key| (settings.time_left && minutes > 0).then(|| group().child(value(numbers::span(minutes))).child(caption(t(key))));
        let chapter = time(progress.chapter_minutes, "ui.to.chapter");
        let book = time(progress.book_minutes, "ui.to.book");
        let middle = group().child(caption(label)).child(value(format!("{pages} / {}", progress.total).into()));
        let percent = value(numbers::percent(progress.share * 100.));
        let row = div()
            .relative()
            .flex()
            .items_center()
            .justify_between()
            .w_full()
            .h(px(22.))
            .child(div().flex_1().children(chapter))
            .child(middle)
            .child(group().flex_1().justify_end().gap(px(24.)).children(book).child(percent));
        let track = settings.book_line.then(|| {
            let mut line = Drawing::new();
            let span = ((progress.to - progress.from) * width).clamp(10., width);
            let x = (((progress.from + progress.to) * width - span) / 2.).clamp(0., width - span);
            let dot = (progress.share * width).clamp(3., width - 3.);
            line.line(&format!("M0 5H{width}"), 1.5, paper.quiet.opacity(0.32));
            line.round(&format!("M{x} 5H{}", x + span), 3., paper.soft.opacity(0.72));
            line.dot((dot, 5.), 5., paper.sky[1]).dot((dot, 5.), 3.5, paper.lamp);
            at(0., 28.).w_full().h(px(10.)).child(Rc::new(line).show())
        });
        Some(at(left, room().h - FOOTER).w(px(width)).h(px(40.)).opacity(opacity).child(row).children(track))
    }

    /// Time to the end of the chapter and of the book, from `held` while the hand pulls the lamp. At the end nothing is left to say.
    pub fn corners_below(&self, held: Option<f32>, cx: &App) -> Vec<Div> {
        let (reader, paper, seen) = (self.kit.reader.read(cx), self.paper.at, self.calm.bar_seen());
        if seen <= 0. || !prefs(cx).reading.time_left {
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

    /// The upper horizon is a clock. Only hours with reading have a coloured stroke.
    pub fn top(&self, window: &Window, cx: &App) -> Div {
        let (paper, seen, w) = (self.paper.at, self.calm.top_seen(), room().w);
        let bar = top_bar(&self.passage, &paper, Vec::new(), seen, window, cx);
        let top = at(0., -self.calm.top_up).w_full().h(px(BAR));
        if self.book.is_none() || seen <= 0. {
            return top.child(bar);
        }
        let now = model::clock::now();
        let day = self.kit.model.read(cx).report(model::Span::Day, now.date, None);
        let mut sky = Drawing::new();
        let edge = format!("M0 60Q{} 96 {w} 60", w / 2.);
        sky.fill(&format!("{edge}V0H0Z"), down(paper.land[1], paper.land[0])).line(&edge, 1., paper.line.opacity(0.35));
        let y = |x: f32| 78. - 18. * (2. * x / w - 1.).powi(2);
        let step = (w - 2. * horizon::SIDE) / 24.;
        let mut labels = Vec::new();
        for i in 0..=24 {
            let x = horizon::SIDE + i as f32 * step;
            if i % 3 == 0 {
                sky.line(&format!("M{x} {}V{}", y(x), y(x) + 5.), 1., paper.quiet);
                labels.push(at(x - 18., y(x) - 23.).w(px(36.)).text_center().text_color(paper.soft).child(say(
                    600.,
                    14.,
                    18.,
                    i.to_string(),
                )));
            }
            if i < 24 && day.hours.get(i).is_some_and(|seconds| *seconds > 0.) {
                sky.line(&format!("M{x} {}L{} {}", y(x), x + step, y(x + step)), 4., paper.read[1]);
            }
        }
        let x = horizon::SIDE + now.hours() * step;
        let lamp = (x, y(x) + 3.);
        sky.dot(lamp, 10., paper.lamp.opacity(0.22)).dot(lamp, 5.5, paper.lamp);
        let glow = halo(lamp, 24., 130., paper.glow.opacity(0.65));
        let speed = prefs(cx).reading.today_speed.then(|| {
            let rate = day.words_per_minute;
            let number = if rate == 0 { "\u{2014}".to_owned() } else { rate.to_string() };
            let text = fill("ui.today.speed", &[("n", &number)]);
            at(w / 2. - 144., 13.).w(px(288.)).text_center().child(say(700., 16., 22., text).text_color(paper.title))
        });
        top.child(div().absolute().size_full().opacity(seen).child(glow).child(Rc::new(sky).show()).children(labels).children(speed))
            .child(bar)
    }
}
