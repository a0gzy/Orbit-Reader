//! Words about the open book and what can be done with it. The buttons always stand at the same place, everything else grows upwards
//! from there, so nothing jumps from book to book.
use super::*;

/// End of the words and top of the buttons.
const WORDS: f32 = 374.;
const BUTTONS: f32 = 398.;
/// Between two facts in a row.
const BESIDE: f32 = 22.;
/// The title in the largest type that has room: size, distance of the lines, how many of them.
const STEPS: [(f32, f32, usize); 8] =
    [(82., 80., 2), (68., 68., 2), (54., 56., 3), (46., 48., 3), (38., 42., 4), (32., 36., 5), (26., 30., 6), (22., 26., 7)];

/// The words of one book give way to those of the next: first the old ones go, then the new ones come.
pub struct Hero {
    pub book: usize,
    pub before: Option<usize>,
    pub turn: Ease,
    /// Width of the button: its words differ.
    pub button: Ease,
}

impl Hero {
    pub fn new(book: usize) -> Self {
        Self { book, before: None, turn: Ease::new(1.), button: Ease::new(0.).time(Duration::from_millis(200)) }
    }

    /// `gone`: how much of the old words is gone already, 0 to 1. `time`: until the new ones are there.
    pub fn show(&mut self, book: usize, gone: f32, time: Duration) {
        if book != self.book {
            self.before = (self.turn.at > 0.4).then_some(self.book).or(self.before);
            self.book = book;
            self.turn = Ease::new(gone / 3.).time(time).curve(curve::even);
            self.turn.to(1.);
        }
    }

    /// Whether the book that is chosen now stands after the last one in the row: the covers come from that side.
    pub fn goes_on(&self, row: &[usize], chosen: usize) -> bool {
        let place = |book: usize| row.iter().position(|&other| other == book).unwrap_or(0);
        place(chosen) >= place(self.book)
    }

    /// How much is seen of the words that go and of those that come.
    pub fn lights(&self) -> (f32, f32) {
        let t = self.turn.at;
        ((1. - t * 3.).max(0.), curve::out(((t - 0.3) / 0.7).max(0.)))
    }
}

impl Library {
    pub(super) fn hero_width() -> f32 {
        Self::width_of_words(room())
    }

    /// Between the margin and the percent at the left side of the orbit.
    pub(super) fn width_of_words(room: Room) -> f32 {
        let sky = Sky::of(room);
        sky.x - sky.r - 90. - MARGIN
    }

    /// Title, author, the chapter under the dot, what is left from there.
    pub(super) fn words(&self, index: usize, light: f32, c: &Night, cx: &App) -> Option<Div> {
        let book = self.books.books.get(index)?;
        let width = Self::hero_width();
        let away = self.away.filter(|_| index == self.shelf.chosen());
        let place = away.map(|away| away.place(&book.measure));
        // A strong number with its quiet words, two of them in a row.
        // Moved up from the lower edge of the box until both stand on one line.
        let small = |about: SharedString| say(600., 15., 20., about).mb(px(3.5)).whitespace_nowrap().text_color(c.soft);
        let fact = |number: SharedString, about: SharedString| {
            let number = figure(29., 32., number).text_color(c.title);
            div().flex().flex_none().items_end().gap(px(7.)).child(number).child(small(about))
        };
        let whole = || {
            if book.fixed_pages() {
                return vec![fact(plural("ui.page.count", book.chapters.len() as u64), book.format.clone())];
            }
            let chapters = fact(book.chapter_count().to_string().into(), plural("library.chapters", book.chapter_count() as u64));
            // The hours that were read are known, those to come are a guess.
            let hours = match hours_read(book) {
                Some(hours) => fact(hours, t("library.hours.read")),
                None => {
                    let guess = fact(numbers::rough_span(book.minutes), t("library.hours"));
                    div().flex().flex_none().items_end().gap(px(7.)).child(small(t("library.about"))).child(guess)
                }
            };
            vec![chapters, hours]
        };
        let (line, facts) = match (place, book.state) {
            (None, State::Unread) => (t(if is_volume(book) { "library.state.unread.volume" } else { "library.state.unread" }), whole()),
            (None, State::Finished) => (sentence(&state_words(book)), whole()),
            // It goes from the shelf: only its name is seen until it is gone.
            (None, State::Gone) => (SharedString::default(), Vec::new()),
            (None, State::Cloud) => {
                let (folder, volume) = (in_folder(book), is_volume(book));
                let opens = self.wish.is_some_and(|wish| wish.opens(index));
                let lies = book.away.unwrap_or_default();
                let (line, about) = match self.coming.comes(index) {
                    true if folder => (t("library.comes.folder"), None),
                    // Of several clouds the first that has it gives it.
                    true => (lies.only().map_or_else(|| t("library.comes.clouds"), |cloud| names::fill_of(cloud, "library.comes.cloud", &[])), None),
                    false if folder => (t("library.state.folder"), Some(t("library.state.folder.how"))),
                    false => (fill("library.state.cloud", &[("in", &names::within(lies))]), Some(sentence(&not_here(book)))),
                };
                let about = about.unwrap_or_else(|| {
                    t(match opens {
                        true if volume => "library.comes.opens.volume",
                        true => "library.comes.opens",
                        false => "library.comes.how",
                    })
                });
                (line, vec![say(600., 16., 22., about).text_color(c.soft)])
            }
            _ if book.fixed_pages() => {
                let page = place.unwrap_or(book.place).chapter + 1;
                (sentence(&fill("ui.page", &[("n", &page.to_string())])), whole())
            }
            _ => {
                let chapter = book.line(place.unwrap_or(book.place_now())).map(|line| line.heading.title()).unwrap_or_default();
                let (to_chapter, to_book) = match place {
                    Some(place) => {
                        let (chapter, all) = book.words_left(place);
                        (minutes(chapter, book.words_per_minute), minutes(all, book.words_per_minute))
                    }
                    None => (book.chapter_minutes_left, book.minutes_left),
                };
                let [short, long] = [(to_chapter, "ui.to.chapter"), (to_book, "ui.to.book")].map(|(time, key)| (numbers::span(time), t(key)));
                let wide = |(number, about): &(SharedString, SharedString)| {
                    Face::Narrow.width(900., number, cx) * 29. + 7. + Face::Sans.width(600., about, cx) * 15.
                };
                // In the last chapter both would be the same. Where there is no room for both the book is what somebody wants to know.
                let both = to_chapter < to_book && wide(&short) + BESIDE + wide(&long) <= width;
                (chapter, both.then_some(short).into_iter().chain([long]).map(|(number, about)| fact(number, about)).collect())
            }
        };
        // Small words that stand in the light of the beam. Many files name neither an author nor a series.
        let from = origin(book);
        let from = (!from.is_empty()).then(|| say(600., 16., 22., from).mt(px(18.)).text_color(c.soft).truncate());
        let words = at(MARGIN, 8. * (1. - light))
            .w(px(width))
            .h(px(WORDS + drop()))
            .flex()
            .flex_col()
            .justify_end()
            .child(Face::Serif.fit(300., &book.short, width, &STEPS, cx).flush(Face::Serif, 300., cx).text_color(c.title))
            .children(from)
            .child(title(22., 30., line).mt(px(22.)).text_color(c.text).truncate())
            .child(div().mt(px(6.)).flex().gap(px(BESIDE)).children(facts));
        Some(if light < 1. { words.opacity(light) } else { words })
    }

    pub(super) fn button_words(&self) -> SharedString {
        let index = self.shelf.chosen();
        let (state, folder) = self.books.books.get(index).map_or((State::Unread, false), |book| (book.state, in_folder(book)));
        t(match state {
            _ if self.coming.comes(index) => "library.stop",
            State::Cloud if folder => "ui.read",
            State::Cloud | State::Gone => "library.fetch.read",
            _ if self.away.is_some() => "library.from.here",
            State::Unread => "ui.begin",
            State::Finished => "ui.again",
            State::Reading => "ui.go.on",
        })
    }

    /// Tells the button how wide its words are now.
    pub(super) fn fit_button(&mut self, cx: &App) {
        let width = (Face::Sans.width(800., &self.button_words(), cx) * 18.).ceil() + 88.;
        if self.hero.button.at == 0. { self.hero.button.set(width) } else { self.hero.button.to(width) }
    }

    pub(super) fn buttons(&self, c: &Night, cx: &mut Context<Self>) -> Div {
        let index = self.shelf.chosen();
        let (comes, at_hand) =
            (self.coming.comes(index), self.books.books.get(index).is_some_and(|book| book.here() || in_folder(book)));
        let sign = match () {
            _ if comes => CROSS,
            _ if at_hand => ARROW,
            _ => FETCH,
        };
        let quiet = |id: &'static str, words: SharedString| {
            let ground = c.quiet;
            div()
                .id(id)
                .h(px(44.))
                .px(px(16.))
                .rounded(px(22.))
                .flex()
                .items_center()
                .cursor_pointer()
                .hover(move |s| s.bg(ground.opacity(0.14)))
                .active(move |s| s.bg(ground.opacity(0.22)))
                .child(say(600., 16., 20., words).whitespace_nowrap())
        };
        let second = if self.away.is_some() {
            let words = fill("library.home", &[("percent", &numbers::percent(self.home.target))]);
            quiet("home", words).on_click(cx.listener(|this, _, _, cx| _ = this.go_home(cx)))
        } else {
            quiet("about", t("ui.about")).on_click(cx.listener(move |this, _, window, cx| this.tell(index, window, cx)))
        };
        at(MARGIN, BUTTONS + drop())
            .flex()
            .items_center()
            .gap(px(8.))
            // A press beside the orbit lets the dot go home, but not one that uses it.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                lamp_button("go", 52., c)
                    .w(px(self.hero.button.at))
                    .overflow_hidden()
                    .gap(px(11.))
                    .child(say(800., 18., 22., self.button_words()))
                    .child(sign_on(24., sign, 21., 2.6))
                    .on_click(cx.listener(
                        move |this, _, window, cx| {
                            if this.coming.comes(index) { this.stop(index, cx) } else { this.read_from_dot(window, cx) }
                        },
                    )),
            )
            .child(second)
    }
}
