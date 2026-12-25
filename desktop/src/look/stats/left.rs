//! The left field on the screen: the cover that leads to the text, the forecast under the hand, the last days.
use super::*;

/// Upper edge of the days in the sketch, and height of their columns.
const DAYS_AT: f32 = 584.;
const DAYS_HIGH: f32 = 222.;

impl Stats {
    /// The book whose words stand on the left in this frame, and its days.
    pub(super) fn on_the_left(&self, cx: &App) -> Option<(Book, Rc<BookDays>)> {
        let (index, _) = self.side.words();
        let model = self.kit.model.read(cx);
        Some((model.shelf().books.get(index)?.clone(), model.book_days(index)))
    }

    pub(super) fn forecast(&self, book: &Book, days: &BookDays, cx: &App) -> Option<Forecast> {
        // The line of the goal pulls the day with it as long as nothing else is known.
        let reader = (self.kit.model.read(cx).pace(), self.goal.unwrap_or(self.daily));
        Forecast::of(book, days, self.side.wanted, reader, self.today)
    }

    /// The days that belong to the reading of the book on the left, and the day on which it was finished as far as that is known.
    fn read_days<'a>(&self, days: &'a BookDays, cx: &App) -> (&'a [Day], Option<u32>) {
        let (model, book) = (self.kit.model.read(cx), self.side.words().0);
        (model.days_of(book, days), model.ended(book))
    }

    /// The day on which the book on the left will end.
    pub(super) fn finish(&self, cx: &App) -> Option<u32> {
        let (book, days) = self.on_the_left(cx)?;
        self.forecast(&book, &days, cx).map(|forecast| forecast.day)
    }

    /// What the forecast means in the chart: minutes a day, and those that are left.
    pub(super) fn plan(&self, cx: &App) -> Option<Plan> {
        let (book, days) = self.on_the_left(cx)?;
        let forecast = self.forecast(&book, &days, cx)?;
        Some(Plan { pace: forecast.pace as f32, left: book.minutes_left as f32 })
    }

    /// The light under everything: that of the cover on the day when the book ends. Without a book it is dark.
    pub(super) fn ground(&self, places: &Places, c: &Night, cx: &App) -> AnyElement {
        let ground = at(0., 0.).w(px(places.side + 12.)).h_full().overflow_hidden();
        let Some((book, days)) = self.on_the_left(cx) else { return ground.into_any_element() };
        // More minutes a day: a nearer day and a stronger light.
        let power = self.forecast(&book, &days, cx).map_or(0.75, |forecast| {
            let usual = forecast.usual.max(5) as f32;
            (forecast.pace as f32 / usual).sqrt().clamp(0.6, 1.5)
        });
        // The air around the cover is lit too, as soon as the cover is there.
        let (x, y) = (side::LEFT + 102., 250.);
        let landed = self.passage.landed();
        ground
            .when(landed < 1., |ground| ground.opacity(landed))
            .child(halo((x, y), 90., 330., c.glow.opacity(0.32 * power.min(1.2))))
            .child(self.light.get((power, *c), |(power, c)| side::light(*power, c)).show())
            .into_any_element()
    }

    pub(super) fn left(&self, places: &Places, c: &Night, window: &Window, cx: &mut Context<Self>) -> Div {
        let Some((book, days)) = self.on_the_left(cx) else { return self.nobody(places, c, cx) };
        let (shelf, share) = (self.kit.model.read(cx).shelf(), self.side.words().1);
        let forecast = self.forecast(&book, &days, cx);
        let (read, ended) = self.read_days(&days, cx);
        let ending = Ending::of(&book, read, ended, forecast, self.today);
        let field = at(0., 0.).w(px(places.side)).h_full();
        field
            .child(self.side.covers(&self.kit, self.passage.has(Along::Cover, cx), c, window, cx).child(self.door(&book, c, cx)))
            .child(self.side.facts(&shelf, &days, ending.about, places.side, c, cx))
            .child(self.ending(ending, forecast, places, c, cx).opacity(share))
            .child(self.last_days(&book, read, forecast, places, c, cx))
    }

    /// The left field while the shelf is empty: the place of a book, and the way to one. While the books of the old program come over it says
    /// how many are here.
    fn nobody(&self, places: &Places, c: &Night, cx: &App) -> Div {
        let kit = self.kit.clone();
        let frame = div().w(px(204.)).h(px(306.)).border_2().border_dashed().border_color(c.well);
        let field = at(side::LEFT, places::TOP).w(px(side::inner(places.side))).child(frame);
        let words = |words: SharedString| say(500., 17., 24., words).mt(px(28.)).text_color(c.quiet);
        if let Some((done, all)) = kit.model.read(cx).moving_in() {
            let count = fill("stats.moving.count", &[("n", &done.to_string()), ("all", &all.to_string())]);
            let count = (all > 0).then(|| figure(34., 32., count).mt(px(10.)).text_color(c.title));
            return field.child(words(t("stats.moving"))).children(count);
        }
        let add = tab("add", t("ui.add"), true, c).child(sign_on(24., PLUS, 18., 2.2)).flex_row_reverse();
        let add = add.on_click(move |_, window, cx| kit.add(window, cx));
        field.child(words(t("stats.no.book"))).child(div().flex().mt(px(18.)).child(add))
    }

    /// The cover leads to the text, or gets it here first; a pill says so as soon as the mouse is on it, and how much of it has come.
    fn door(&self, book: &Book, c: &Night, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (kit, index) = (self.kit.clone(), self.side.book());
        let (coming, away) = (kit.cloud.read(cx).fetching(index), book.state == State::Cloud);
        let leads = book.here() || away;
        let words = match coming {
            Some(share) => numbers::percent(share * 100.),
            None => t(match book.state {
                State::Finished => "ui.again",
                State::Cloud => "ui.download",
                State::Gone => "stats.open.not",
                _ => "ui.read",
            }),
        };
        let pill = tab("read", words, true, c)
            .bg(if leads { c.lamp } else { c.well })
            .text_color(if leads { c.ink } else { c.text })
            .when(coming.is_none(), |pill| pill.opacity(0.).group_hover("cover", |s| s.opacity(1.)));
        // While the mouse is on it the days with this book shine everywhere.
        self.pointing(div().id("door"), Under::Book(index), cx)
            .group("cover")
            .absolute()
            .size_full()
            .when(leads, |door| door.cursor_pointer())
            .flex()
            .items_center()
            .justify_center()
            .hover(|s| s.bg(black().opacity(0.35)))
            .child(pill)
            .on_click(move |_, window, cx| {
                let from = kit.model.read(cx).shelf().books.get(index).and_then(again);
                if !kit.read(index, from, window, cx) && away {
                    kit.fetch(index, cx);
                }
            })
    }

    /// The day in the light. It can be pulled: to the left it comes sooner, with more minutes a day.
    fn ending(&self, ending: Ending, forecast: Option<Forecast>, places: &Places, c: &Night, cx: &mut Context<Self>) -> Stateful<Div> {
        let inner = side::inner(places.side);
        // One line, whatever it says: a second one would lie on the words below.
        let steps = [100., 88., 76., 64., 54., 46.].map(|size| (size, 84., 1));
        let size = Face::Narrow.fit(900., &ending.large, inner + 2., &steps, cx).size;
        let day = figure(size, 84., ending.large).text_color(c.title);
        let below = match (forecast, ending.below) {
            (Some(forecast), _) => self.minutes(forecast, c, cx),
            (None, below) => div().children(below.map(label)),
        };
        let pull = forecast.map(|forecast| self.pull("day", forecast.pace, -1., cx));
        at(side::LEFT, 410.)
            .id("ending")
            .w(px(inner))
            .h(px(146.))
            .on_scroll(cx.listener(|this, event, _, cx| this.roll_pace(event, cx)))
            .text_color(c.soft)
            .child(say(700., 17., 22., ending.above).truncate())
            .child(at(-2., 28.).child(day).children(pull))
            .child(at(0., 120.).whitespace_nowrap().child(below))
    }

    /// "If you read 30 minutes a day, as now": the minutes are a handle too, to the right for more.
    fn minutes(&self, forecast: Forecast, c: &Night, cx: &mut Context<Self>) -> Div {
        let on = self.under == Some(Under::Plan) || self.side.grabbed.is_some();
        let handle = div()
            .relative()
            .mx(px(4.))
            .child(label(words::pace(forecast.pace)).text_color(if on { c.lamp } else { c.title }))
            .child(at(0., 20.).w_full().border_b_1().border_dashed().border_color(if on { c.lamp } else { c.rim }))
            .child(self.pull("minutes", forecast.pace, 1., cx).reach(6.));
        let (rest, back) = match forecast.from {
            Usual::Own => ("stats.pace.now", "stats.pace.back"),
            Usual::Reader => ("stats.pace.usual", "stats.pace.back.usual"),
            Usual::Goal => ("stats.pace.goal", "stats.pace.back.goal"),
        };
        let rest = if forecast.is_usual() { rest } else { "stats.pace.day" };
        let back = (!forecast.is_usual()).then(|| {
            let text = c.text;
            div()
                .id("as-now")
                .ml(px(10.))
                .cursor_pointer()
                .text_color(c.quiet)
                .hover(move |s| s.text_color(text))
                .child(label(fill(back, &[("span", &numbers::span(forecast.usual))])))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.side.wanted = None;
                    this.fit_plan(cx);
                    cx.notify();
                }))
        });
        div().flex().child(label(t("stats.pace.if"))).child(handle).child(label(t(rest))).children(back)
    }

    /// Something that changes the minutes of the forecast while it is pulled sideways; `way`: 1 when more lies on the right.
    fn pull(&self, id: &'static str, now: u32, way: f32, cx: &mut Context<Self>) -> ScrubArea {
        let view = cx.entity();
        let on = move |s: Scrub, _: &mut Window, cx: &mut App| {
            view.update(cx, |this, cx| {
                match s.phase {
                    Phase::Hover => {
                        this.area = id;
                        this.point(Some(Under::Plan), cx);
                    }
                    Phase::Leave if this.area == id => this.point(None, cx),
                    Phase::Leave => {}
                    Phase::Down => this.side.grabbed = Some((now as f32, s.x)),
                    Phase::Move => {
                        if let Some((start, x)) = this.side.grabbed {
                            this.side.wanted = Some(side::dragged(start, (s.x - x) * way));
                            this.fit_plan(cx);
                        }
                    }
                    Phase::Up => this.side.grabbed = None,
                }
                this.tell(cx);
            });
        };
        scrub(id, on).cursor(CursorStyle::ResizeLeftRight)
    }

    /// The last days with the book as columns, and a sentence about them or about the one under the mouse.
    fn last_days(&self, book: &Book, read: &[Day], forecast: Option<Forecast>, places: &Places, c: &Night, cx: &mut Context<Self>) -> Div {
        let (today, share) = (self.today, self.side.words().1);
        let pace = forecast.map(|forecast| (book.minutes_left as f32, forecast.pace as f32));
        let mut all = side::columns(read, book.state == State::Reading, pace, today);
        // The day that is open has the minutes that its pile and its hours say.
        let open = (self.period.span == Span::Day).then_some(self.period.date);
        for column in all.iter_mut().filter(|column| Some(column.date) == open && !column.ahead) {
            column.minutes = self.of_day.of(Some(self.side.words().0), (0, 24));
        }
        let all: Rc<[side::Column]> = all.into();
        let (wide, high) = (side::inner(places.side), DAYS_HIGH + (room().high() * 0.9).min(270.));
        // They are counted only when they are all days of this book: hours without dates had some too.
        let count = read.iter().filter(|day| day.read.seconds >= 59.95).count() as u32;
        let dated = read.iter().map(|day| day.read.seconds).sum::<f64>() / 60. + 1.;
        let heading = heading(
            match () {
                _ if count == 0 && book.spent == 0 => t("stats.days.first"),
                _ if count == 0 => t("stats.days.next"),
                _ if dated < f64::from(book.spent) * 0.95 => t("stats.days.with"),
                _ => words::days(count),
            },
            c,
        );
        let field = at(side::LEFT, DAYS_AT).w(px(wide));
        let Some((first, last)) = all.first().zip(all.last()) else { return self.series(field, (wide, high), share, c, cx) };
        let field = field.child(heading.opacity(share));
        let said = match self.side.day.and_then(|day| all.get(day)) {
            Some(day) => sentence(&fill("stats.day.said", &[("day", &numbers::full_day(day.date)), ("said", &day.say())])),
            None => fill("stats.days.minutes", &[("days", &words::from_to(first.date, last.date))]),
        };
        // The days that are over lead into themselves.
        let dates: Vec<Option<u32>> = all.iter().map(|day| (!day.ahead).then_some(day.date)).collect();
        let leads = self.side.day.and_then(|day| dates.get(day).copied().flatten()).is_some();
        let view = cx.entity();
        let hand = scrub("days", move |s, _, cx| {
            let day = Side::day_at(s.x, wide, dates.len()).filter(|_| s.phase != Phase::Leave && (0. ..=high).contains(&s.y));
            view.update(cx, |this, cx| {
                if s.phase == Phase::Leave && this.area != "days" {
                    return;
                }
                this.area = "days";
                this.point(day.and_then(|day| dates[day]).map(Under::Day), cx);
                if s.phase == Phase::Up
                    && let Some(date) = day.and_then(|day| dates[day])
                {
                    this.enter(Period::new(Span::Day, date), cx);
                }
                if std::mem::replace(&mut this.side.day, day) != day {
                    cx.notify();
                }
            });
        });
        let hand = hand.cursor(if leads { CursorStyle::PointingHand } else { CursorStyle::Arrow });
        // Days that are told about anywhere on the page are lit here too.
        let told = self.told.as_ref().map(|(light, _)| light).filter(|light| light.book.is_none_or(|own| own == self.side.book()));
        let lit: Option<Rc<[bool]>> = told.map(|light| all.iter().map(|day| !day.ahead && light.has_day(day.date)).collect());
        let lit = lit.filter(|lit| lit.contains(&true));
        let columns = at(0., 34.).w_full().h(px(high)).child(self.side.days(all.clone(), lit, today, (wide, high), c)).child(hand);
        field.child(columns).child(at(0., high + 41.).child(remark(said, c).opacity(share)))
    }
}
