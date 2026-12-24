//! The right side on the screen: the bar of the window, the period in figures and columns, the pile, devices.
use super::{stage::Seen, *};

/// Width of the ruler beside the pile of all books.
const RULER: f32 = 66.;

/// Heading of a part of the screen.
pub(super) fn heading(text: impl Into<SharedString>, c: &Night) -> Div {
    // The letters of the sketch stand one unit higher in a line without air.
    figure(26., 26., text).relative().top(px(-1.)).text_color(c.text)
}

/// The small words under a large figure, and sentences. In a line as high as this one the letters stand as in the sketch.
pub(super) fn label(text: impl Into<SharedString>) -> Div {
    words(Face::Sans, 600., 15., 20., text)
}

/// A quiet remark on the right of a heading.
pub(super) fn remark(text: impl Into<SharedString>, c: &Night) -> Div {
    say(500., 14., 18., text).relative().top(px(-1.)).text_color(c.quiet).whitespace_nowrap()
}

/// A piece of the horizon between two edges, on which something stands: the ground that goes over into the night, and its line.
/// It is highest in the middle, `rise` over both ends.
fn ground((from, to): (f32, f32), y: f32, rise: f32, c: &Night) -> [Div; 2] {
    const DEEP: f32 = 26.;
    let bow = Bow::new(from, to, y + rise, rise).piece(from, to);
    let (mut land, mut line) = (Drawing::new(), Drawing::new());
    land.fill(&format!("{bow}V{}H{from}Z", y + DEEP), down(c.land[0].opacity(0.9), c.land[0].opacity(0.)));
    line.line(&bow, 1.2, c.line.opacity(0.5));
    [land, line].map(|part| div().absolute().inset_0().child(Rc::new(part).show()))
}

impl Stats {
    /// An element that is a thing by itself: it tells when the mouse comes and goes.
    pub(super) fn pointing(&self, element: Stateful<Div>, what: Under, cx: &mut Context<Self>) -> Stateful<Div> {
        element.on_hover(cx.listener(move |this, over: &bool, _, cx| {
            if *over {
                this.area = "";
            }
            if *over || this.under == Some(what) {
                this.point(over.then_some(what), cx);
            }
        }))
    }

    // ----------------------------------------------------------------------------------------------- the bar of the window

    /// Earlier and later, the periods, the sign of Dropbox.
    pub(super) fn bar(&mut self, c: &Night, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let (today, report) = (self.today, self.report());
        let arrow = |id: &'static str, d: &'static str, by: i32, on: bool| {
            let button = round_button(id, d, 30., c);
            if !on {
                return button.opacity(0.3).cursor_default();
            }
            let button = button.on_click(cx.listener(move |this, _, _, cx| this.turn(by, cx)));
            button.tooltip(hint(self.period.moved(by).title(today), c))
        };
        let arrows = (self.period.span != Span::All).then(|| {
            div().flex().mr(px(8.)).child(arrow("before", BEFORE, -1, report.has_earlier)).child(arrow("after", AFTER, 1, report.has_later))
        });
        let spans = Period::SPANS.into_iter().enumerate().map(|(i, span)| {
            let on = span == self.period.span;
            // The tab of the day says "today" and means it.
            let name = if on && span == Span::Day && self.period.date != today { t("ui.span.this.day") } else { span_name(span) };
            tab(("span", i), name, on, c).h(px(30.)).px(px(12.)).occlude().on_click(cx.listener(move |this, _, _, cx| {
                this.outer.clear();
                this.go(Period::new(span, today), cx);
            }))
        });
        let spans: Vec<_> = spans.collect();
        let row = div().flex().items_center().children(arrows).children(spans);
        vec![row.mr(px(4.)).into_any_element(), SyncSign::lit(&self.sync, c, cx).into_any_element()]
    }

    // ------------------------------------------------------------------------------------------------------ the period

    pub(super) fn head(&self, places: &Places, c: &Night, cx: &mut Context<Self>) -> Div {
        // Over a large ring the same number stands in its middle: here it goes before it comes there.
        let there = places::early(places.grown);
        let (head, share) = self.head.seen();
        let figures = numbers::figures(head.minutes);
        // Hundreds of hours are as wide as minutes; what is wider still gets smaller letters.
        let room = places.wide - places.narrow - 20.;
        const UNIT: f32 = 0.46;
        let wide = |(number, unit): &(SharedString, SharedString)| {
            let width = |text: &str| Face::Narrow.width(900., text, cx);
            width(number) + 0.07 + UNIT * width(unit) + 0.17
        };
        let all: f32 = figures.iter().map(wide).sum();
        let size = [148., 128., 108.].into_iter().find(|size| all * size <= room).unwrap_or(92.);
        let ink = if head.warm { c.title } else { c.name };
        let big = div().flex().gap(px(size * 0.17)).children(figures.into_iter().map(|(number, unit)| {
            // The unit stands on the same foot as its number.
            let unit = figure(size * UNIT, 104., unit).text_color(ink.mix(c.room, 0.42)).top(px(size * (1. - UNIT) * 0.3));
            div().flex().gap(px(size * 0.07)).child(figure(size, 104., number).text_color(ink)).child(unit)
        }));
        let outer = self.outer.last().map(|&outer| {
            let words = words::whole(outer, self.today);
            let (well, text) = (c.well, c.text);
            div()
                .id("out")
                .flex()
                .items_center()
                .h(px(28.))
                .pl(px(6.))
                .pr(px(13.))
                .gap(px(2.))
                .rounded(px(14.))
                .bg(c.shelf)
                .text_color(c.quiet)
                .cursor_pointer()
                .hover(move |s| s.bg(well).text_color(text))
                .child(sign_on(24., BEFORE, 20., 2.2))
                .child(say(600., 15., 18., words).whitespace_nowrap())
                .on_click(cx.listener(|this, _, _, cx| _ = this.leave(cx)))
        });
        // The comparison is said where there is room for it.
        let whole = format!("{}{}", head.words, head.more);
        let room = places.chart - if self.outer.is_empty() { 0. } else { 170. };
        let fits = Face::Sans.width(600., &whole, cx) * 15. <= room;
        let words = if fits { whole.into() } else { head.words.clone() };
        let words = label(words).text_color(if head.warm { c.soft } else { c.quiet });
        let fact = |number: SharedString, words: SharedString| {
            div().child(figure(46., 42., number).text_color(c.text)).child(label(words).text_color(c.quiet).whitespace_nowrap())
        };
        // Thousands take the form of many.
        let said = plural("stats.words", if head.count < 1000 { head.count } else { 5 });
        let read = self.pointing(div().id("words"), Under::Words, cx).child(fact(numbers::amount_short(head.count), said));
        let last = if self.period.span == Span::Day || head.known < 2 {
            // One day is no row of days: how fast it went. The same for hours that have no days.
            let speed = plural("ui.words", u64::from(head.speed));
            (head.speed > 0).then(|| div().child(fact(speed, t("stats.speed"))).into_any_element())
        } else {
            let each = numbers::span(head.dated / head.active.max(1));
            let of = fill("stats.days.of", &[("all", &numbers::grouped(u64::from(head.known))), ("span", &each)]);
            let days = fact(plural("ui.days", head.active as u64), of);
            (head.active > 0).then(|| self.pointing(div().id("active"), Under::Active, cx).child(days).into_any_element())
        };
        let facts = at(places.right - places.left, 62.).w(px(places.narrow)).flex().justify_between().opacity(share);
        // Nobody has read nothing while his books are on their way.
        let hidden = there <= 0. || self.kit.model.read(cx).moving_in().is_some();
        at(places.left, places::TOP)
            .w(px(places.wide))
            .when(hidden, |head| head.invisible())
            .opacity(there)
            .child(at(-5., 0.).opacity(share).child(big))
            .child(
                at(0., 104.)
                    .w(px(places.chart))
                    .h(px(20.))
                    .flex()
                    .items_center()
                    .child(words.flex_1().min_w_0().truncate().opacity(share))
                    .children(outer.map(|outer| outer.flex_none().ml(px(12.)))),
            )
            // Words of less than a minute are the page that was open when somebody looked into a book.
            .when(head.count > 0 && head.minutes > 0, |all| all.child(facts.child(read).children(last)))
    }

    pub(super) fn chart(&self, places: &Places, c: &Night, cx: &mut Context<Self>) -> Div {
        if places.chart_at > room().h {
            return div();
        }
        let goal = self.goal.unwrap_or(self.daily) as f32;
        let held = self.goal.is_some() || self.under == Some(Under::Goal);
        let view = chart::View {
            c: *c,
            tones: self.tones(),
            foot: (self.foot.now, self.foot.before, self.foot.share()),
            lit: self.lit.0.clone(),
            power: self.lit.1.at,
            coming: self.coming.at,
            goal: (goal > 0.).then_some((goal, held)),
            plan: self.plan(cx),
            most: (self.period, self.most.at),
            ribbon: (1. - 1.6 * places.grown).max(0.),
        };
        let (wide, high, seen) = (places.chart, places.high, self.stage.seen());
        // Columns and ring change their places: on the way they do not stand in each other's light.
        let on_the_way = |share: f32| (share * std::f32::consts::PI).sin().max(0.).powf(0.6);
        let there = 1. - 0.92 * on_the_way(places.grown).max(on_the_way(places.piled));
        let paint = painted(move |brush| {
            for Seen { scene, edges, alpha } in &seen {
                scene.paint(brush, &view, (edges.0 * wide, edges.1 * wide), high, *alpha * there);
            }
        });
        let ribbon = !self.is_large();
        let below = high + if ribbon { chart::RIBBON + chart::RIBBON_HIGH } else { 26. };
        let area = self.area(
            "chart",
            move |this, x, y, cx| {
                let scene = this.stage.scene();
                let i = scene.column_at(x, wide).filter(|_| (0. ..=below).contains(&y))?;
                if y <= high && scene.ahead().is_some_and(|ahead| ahead.contains(&i)) {
                    return this.plan(cx).map(|_| Under::Plan);
                }
                if ribbon && y > high + 32. {
                    return scene.strips.iter().position(|strip| strip.columns.contains(&i) && !strip.parts.is_empty()).map(Under::Strip);
                }
                (scene.columns[i].when != When::Ahead).then_some(Under::Column(i))
            },
            cx,
        );
        let line = (goal > 0. && scene::has_goal(self.period.span) && !self.stage.is_zooming() && !self.grown.moving())
            .then(|| goal * 60. * self.stage.scene().scale(high, self.most.at));
        // Under a large ring the columns are the months of it, under the pile those in which it grew: they have a heading of their own.
        let piled = places.piled > places.grown;
        let named = places::late(places.grown).max(places::late(places.piled));
        let head = (named > 0.).then(|| {
            let by = if self.stage.scene().is_by_weeks() { "stats.by.weeks" } else { "stats.by.months" };
            let (days, sum) = (self.known_days(), &self.whole);
            let each = numbers::span(words::minutes((sum.seconds / f64::from(sum.active().max(1))) as f32));
            let active = plural("ui.days", sum.active() as u64);
            let words = fill("stats.read.days", &[("days", &active), ("all", &numbers::grouped(u64::from(days))), ("span", &each)]);
            let words = remark(words, c).when(self.under == Some(Under::Active), |words| words.text_color(c.text));
            // It stands where it will stay: the columns come to it.
            let stays = if piled { Places::now(room(), 0., 1., self.bare) } else { Places::now(room(), 1., 0., false) };
            at(0., stays.chart_at - places.chart_at - places::MONTHS)
                .w_full()
                .opacity(named)
                .flex()
                .items_end()
                .justify_between()
                .child(heading(t(by), c))
                // Over the pile the same stands beside the great figure.
                .children((sum.active() > 1 && !piled).then(|| self.pointing(div().id("active-days"), Under::Active, cx).child(words)))
        });
        // The columns stand on the ground too. It is a hair higher in the middle: their feet are behind its line.
        let [land, line_of_land] = ground((-14., wide + 14.), high - 1., 2., c).map(|part| part.opacity(there));
        at(places.left, places.chart_at)
            .w(px(wide))
            .h(px(below))
            .children(head)
            .child(land)
            .child(
                div()
                    .absolute()
                    .top(px(-60.))
                    .left_0()
                    .w_full()
                    .h(px(below + 60.))
                    .overflow_hidden()
                    .child(at(0., 60.).w_full().h(px(below)).child(paint)),
            )
            .child(line_of_land)
            .child(area)
            .children(line.map(|line| self.goal_words(goal as u32, high - line, wide, held, c, cx)))
    }

    /// Days of the period on which reading could have been counted.
    pub(super) fn known_days(&self) -> u32 {
        let report = self.report();
        let (from, to) = (report.from.max(self.around.begun), report.to.min(self.today));
        (numbers::between(from, to) + 1).max(1) as u32
    }

    /// The words at the end of the line of the goal: taken with the mouse they carry the line up and down.
    fn goal_words(&self, goal: u32, y: f32, wide: f32, held: bool, c: &Night, cx: &mut Context<Self>) -> Div {
        let words = fill("stats.goal", &[("span", &fill("ui.m", &[("m", &goal.to_string())]))]);
        let own = Face::Sans.width(600., &words, cx) * 14. + 10.;
        let (scene, high) = (self.stage.scene().clone(), self.rest().high);
        // Columns under the words would make them hard to read.
        let (step, _) = chart::slot(scene.columns.len(), wide);
        let over = scene.columns.iter().rev().take((own / step).ceil() as usize).any(|column| column.seconds > goal as f32 * 60.);
        let view = cx.entity();
        let minute = 60. * scene.scale(high, self.most.target());
        at(wide - own, y - 26.)
            .w(px(own))
            .h(px(22.))
            .flex()
            .items_center()
            .justify_end()
            .when(over, |words| words.bg(c.room.opacity(0.82)))
            .child(say(600., 14., 18., words).text_color(if held { c.text } else { c.quiet }).whitespace_nowrap())
            .child(
                scrub("goal", move |s, _, cx| {
                    view.update(cx, |this, cx| {
                        let model = this.kit.model.clone();
                        match s.phase {
                            Phase::Hover => {
                                this.area = "goal";
                                this.point(Some(Under::Goal), cx);
                            }
                            Phase::Leave if this.area == "goal" => this.point(None, cx),
                            Phase::Leave => {}
                            Phase::Down => this.goal = Some(goal),
                            Phase::Move => {
                                // The words hang four units over the line and are held by their middle.
                                let line = high - (y - 26. + s.y + 15.);
                                let wanted = (line / minute / 5.).round() * 5.;
                                this.goal = Some(wanted.clamp(5., 240.) as u32);
                                cx.notify();
                            }
                            Phase::Up => {
                                if let Some(goal) = this.goal.take() {
                                    model.update(cx, |model, cx| model.goal(goal, cx));
                                }
                            }
                        }
                    });
                })
                .reach(4.)
                .cursor(CursorStyle::ResizeUpDown),
            )
    }

    /// Minutes on the devices, for as many seconds: they add up to their whole, which is told already or is that of the seconds.
    pub(super) fn minutes_on(&self, seconds: [f32; 4], whole: Option<u32>) -> [u32; 4] {
        let whole = whole.unwrap_or_else(|| words::minutes(seconds.iter().sum()));
        let minutes = numbers::shared(whole, &seconds.map(f64::from), |_| false);
        std::array::from_fn(|device| minutes[device])
    }

    /// The same for the period, or for the chosen book in it: as many as stand in the largest letters.
    pub(super) fn minutes_on_devices(&self) -> [u32; 4] {
        let chosen = self.chosen().and_then(|book| self.books.iter().find(|share| share.book == book));
        self.minutes_on(self.devices, chosen.map(|share| share.minutes))
    }

    /// Seconds on every device: of what is told about, or of the period with the chosen book.
    pub(super) fn on_devices(&self, cx: &App) -> [f32; 4] {
        // A device on which somebody only looked into a book for some seconds has no piece.
        let read = |seconds: [f32; 4]| seconds.map(|seconds| if words::minutes(seconds) > 0 { seconds } else { 0. });
        if let Some(book) = self.told.as_ref().and_then(|(light, _)| light.book).filter(|_| self.is_piled()) {
            return read(devices_of(&self.kit.model.read(cx).report(Span::All, self.today, Some(book))));
        }
        let told = self.told.as_ref().filter(|(light, sum)| light.device.is_none() && sum.seconds >= 60.);
        read(match told.filter(|_| !matches!(self.lens, Some(Lens::Device(_)))) {
            Some((_, sum)) => sum.devices,
            None => self.devices,
        })
    }

    /// The devices as one bar, each as long as its part of the time.
    pub(super) fn devices(&self, places: &Places, c: &Night, cx: &mut Context<Self>) -> Div {
        const ALL: [Device; 4] = [Device::Phone, Device::Tablet, Device::Android, Device::Computer];
        let read = self.on_devices(cx);
        // Hours that are told about have the number that stands over them.
        let hours = self.told.as_ref().filter(|(light, _)| light.hours.is_some() && self.period.span == Span::Day && self.said.0 > 0);
        let minutes = match hours {
            None if read == self.devices => self.minutes_on_devices(),
            _ => self.minutes_on(read, hours.map(|_| self.said.0)),
        };
        let all = read.iter().sum::<f32>().max(1.);
        let mut order = ALL;
        order.sort_by(|a, b| read[*b as usize].total_cmp(&read[*a as usize]));
        let chosen = if let Some(Lens::Device(device)) = self.lens { Some(device) } else { None };
        let there: Vec<Device> = ALL.into_iter().filter(|device| self.lengths.of(*device) >= 1.).collect();
        let last = there.last().copied().filter(|_| there.len() > 1);
        let pieces = there.into_iter().map(|device| {
            let seconds = read[device as usize];
            // The most used one is the strongest.
            let rank = order.iter().position(|other| *other == device).unwrap_or(0);
            let (on, dark) = (chosen == Some(device), chosen.is_some_and(|chosen| chosen != device));
            let tone = c.room.mix(c.act, [1., 0.7, 0.45][rank.min(2)] * if dark { 0.5 } else { 1. });
            let tone = if on { c.bar[2] } else { tone };
            let lit = tone.mix(c.text, 0.12);
            let piece = div()
                .id(("device", device as usize))
                .h(px(40.))
                .pl(px(9.))
                .rounded(px(2.))
                .bg(tone)
                .hover(move |s| s.bg(lit))
                .cursor_pointer()
                .overflow_hidden()
                .child(figure(26., 38., numbers::share(seconds / all)).text_color(if dark { c.quiet } else { c.over(tone) }))
                .on_click(cx.listener(move |this, _, _, cx| this.choose(Some(Lens::Device(device)), cx)));
            let name = words(Face::Sans, 600., 14., 17., pick("stats.devices.names", device as usize));
            let time = numbers::span(minutes[device as usize]);
            let caption = name.child(div().child(time)).mt(px(5.)).text_color(c.quiet).whitespace_nowrap();
            div()
                .w(px(self.lengths.of(device)))
                .flex_none()
                .overflow_hidden()
                .child(self.pointing(piece, Under::Device(device), cx))
                .child(caption.when(last == Some(device), |caption| caption.text_right()))
        });
        let pieces: Vec<Div> = pieces.collect();
        at(places.right, places.devices_at)
            .w(px(places.narrow))
            .children((!pieces.is_empty()).then(|| heading(t("stats.devices"), c)))
            .child(div().mt(px(8.)).flex().gap(px(row::GAP)).children(pieces))
    }

    // -------------------------------------------------------------------------------------------------------- the pile

    pub(super) fn books(&self, places: &Places, c: &Night, window: &Window, cx: &mut Context<Self>) -> Div {
        let (shelf, today, lit) = (self.kit.model.read(cx).shelf(), self.today, self.lit_book(cx));
        let count = self.books.len();
        let is_finished = |share: &&BookShare| shelf.books.get(share.book).is_some_and(|book| book.state == State::Finished);
        let finished = self.books.iter().filter(is_finished).count();
        let tones = self.tones();
        let (scrolled, wide) = (self.pile.scroll.at(), places.pile_wide - RULER * places.piled);
        let books = self.pile.books().filter_map(|lying| {
            let (book, index) = (shelf.books.get(lying.book)?, lying.book);
            let art = self.kit.pictures.update(cx, |pictures, cx| pile::art(pictures, lying, wide, window, cx));
            let seen = pile::Seen {
                c,
                tone: tones[index],
                open: index == lit,
                wide,
                loose: pile::LOOSE.mix(44., places.piled),
                // The pile of all time stands on its ground, however high it is.
                scrolled: scrolled - (places.pile - self.pile.high(places.pile)) * places.piled,
                art,
            };
            let view = cx.entity();
            let element = lying.show(book, seen, cx);
            let element = self
                .pointing(element, Under::Book(index), cx)
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                        this.menu.open(index, Spot::At(event.position), window, cx);
                    }),
                )
                .on_click(move |_, _, cx| {
                    view.update(cx, |this, cx| {
                        if !this.pile.scroll.was_dragged() {
                            this.choose(Some(Lens::Book(index)), cx);
                        }
                    });
                });
            Some(element)
        });
        let books: Vec<_> = books.collect();
        let none = (count == 0).then(|| {
            // A time that goes on may still get its first book.
            let words = t(match () {
                _ if self.kit.model.read(cx).moving_in().is_some() => "stats.moving.pile",
                _ if self.report().to >= today => "stats.books.soon",
                _ => "stats.books.not",
            });
            at(0., 2.).w_full().child(say(500., 15., 21., words).text_color(c.quiet))
        });
        let head = div()
            .flex()
            .items_end()
            .gap(px(9.))
            .child(heading(words::books(self.period, today), c))
            .children((count > 1).then(|| figure(26., 26., count.to_string()).text_color(c.quiet)))
            .children((places.piled > 0. && finished > 0).then(|| {
                let words = fill("stats.finished.count", &[("n", &finished.to_string())]);
                div().pl(px(6.)).opacity(places.piled).child(remark(words, c))
            }));
        let ground = (places.piled > 0. && count > 0).then(|| {
            let ground = ground((-14., places.pile_wide + 4.), places::HEAD + places.pile + 3., 5., c);
            div().absolute().inset_0().opacity(places.piled).children(ground)
        });
        at(places.pile_x, places.pile_at)
            .w(px(places.pile_wide))
            .children(ground)
            .child(head)
            .child(
                strip("pile", &self.pile.scroll, Axis::Vertical, 60.)
                    .absolute()
                    .top(px(places::HEAD))
                    .left_0()
                    .w_full()
                    .h(px(places.pile))
                    .children(none)
                    .children(books)
                    .child(bar(&self.pile.scroll, Axis::Vertical, scroll_look(c))),
            )
            .children(self.ruler(places, c, cx))
    }

    /// Beside all books that were ever read: how high their pages would lie on each other, on a ruler that begins at the ground. The book
    /// that is chosen or under the mouse has its part of it.
    fn ruler(&self, places: &Places, c: &Night, cx: &mut Context<Self>) -> Option<Div> {
        let (share, high) = (places::late(places.piled), self.pile.high(places.pile));
        let (report, scrolled) = (self.report(), self.pile.scroll.at());
        let all = report.total.words;
        let height = words::paper(all)?.1;
        if share <= 0. || high < 60. {
            return None;
        }
        let meant = if let Some(Under::Book(book)) = self.under { Some(book) } else { self.chosen() };
        let part = meant.and_then(|book| {
            let read = report.books.iter().find(|share| share.book == book)?;
            let (from, to) = self.pile.place(book)?;
            let below = places.pile - high - scrolled;
            Some(((from + below).max(0.), (to + below).min(places.pile), words::paper(read.read.words)?.1))
        });
        let on = self.under == Some(Under::Paper);
        let ink = if on { c.text } else { c.quiet };
        let (left, top) = (RULER - 46., places.pile - high);
        // Centimetres, or every tenth one, whatever leaves room between two lines.
        let long = words::millimetres(all) / 10.;
        let step = [0.1, 1., 10., 100.].into_iter().find(|step| step / long * high >= 4.).unwrap_or(100.);
        let (mut small, mut large) = (String::new(), String::new());
        for n in 0..=(long / step) as u32 {
            let y = places.pile - n as f32 * step / long * high;
            let (line, wide) = if n % 10 == 0 { (&mut large, 15.) } else { (&mut small, if n % 5 == 0 { 10. } else { 6. }) };
            *line += &format!("M{left} {y}H{}", left + wide);
        }
        let mut line = Drawing::new();
        line.line(&small, 1., ink.opacity(0.55)).line(&large, 1.6, ink).line(
            &format!("M{left} {}V{top}", places.pile),
            1.6,
            ink.opacity(0.7),
        );
        line.line(&format!("M{} {top}H{}", left - 8., left + 22.), 2.2, if part.is_some() { ink } else { c.lamp });
        if let Some((from, to, _)) = &part {
            line.line(&format!("M{left} {from}V{to}"), 3.4, c.lamp);
        }
        let names = (1..=(long / step / 10.) as u32).map(|n| (n, places.pile - n as f32 * 10. * step / long * high));
        // The height of a book stands in the place of the numbers beside it.
        let free = |y: f32| y - top > 24. && part.as_ref().is_none_or(|(from, to, _)| ((from + to) / 2. - y).abs() > 20.);
        // In the unit of the height that stands over it: centimetres, of a pile as high as a person metres.
        let unit = if words::is_in_metres(all) { 100. } else { 1. };
        let names = names.filter(|(_, y)| free(*y)).map(|(n, y)| {
            let number = numbers::decimal(n as f32 * 10. * step / unit);
            at(left + 20., y - 9.).child(say(600., 13., 18., number).whitespace_nowrap().text_color(ink))
        });
        let words = at(left - 14., top - 30.).child(figure(24., 26., height).text_color(if on { c.title } else { c.text }));
        let part = part
            .as_ref()
            .map(|(from, to, height)| at(left + 11., (from + to) / 2. - 10.).child(figure(19., 20., height.clone()).text_color(c.lamp)));
        let ruler = div().id("paper").size_full().child(Rc::new(line).show()).children(names).children(part).child(words);
        Some(at(places.pile_wide - RULER, places::HEAD).w(px(RULER)).h(px(places.pile)).opacity(share).child(self.pointing(
            ruler,
            Under::Paper,
            cx,
        )))
    }

    /// What can be done with a book of the pile.
    pub(super) fn menu(&mut self, c: &Night, window: &mut Window, cx: &mut Context<Self>) -> Option<Div> {
        let (index, frame) = self.menu.show(window, cx)?;
        let shelf = self.kit.model.read(cx).shelf();
        let (view, own) = (cx.entity(), cx.entity());
        let only = t(if self.lens == Some(Lens::Book(index)) { "ui.books.all" } else { "stats.menu.only" });
        let only = Item::new(only, move |window, cx| {
            own.update(cx, |this, cx| {
                this.menu.close(window, cx);
                this.choose(Some(Lens::Book(index)), cx);
            });
        });
        let items = book_items(shelf.books.get(index)?, vec![only], move |doing, window, cx| {
            view.update(cx, |this, cx| {
                this.menu.close(window, cx);
                let kit = this.kit.clone();
                match doing {
                    // The layer under the sign of Dropbox says how it goes.
                    Doing::Read => {
                        let from = kit.model.read(cx).shelf().books.get(index).and_then(again);
                        if !kit.read(index, from, window, cx) {
                            kit.fetch(index, cx);
                        }
                    }
                    Doing::Contents => _ = kit.read_contents(index, window, cx),
                    Doing::About => this.about.update(cx, |about, cx| about.open(index, window, cx)),
                    Doing::Favorite => toggle_favorite(&kit, index, cx),
                }
            });
        });
        let close = cx.listener(|this, _: &Close, window, cx| this.menu.close(window, cx));
        Some(at(0., 0.).child(popover(frame, close).light().child(book_menu(&self.kit, index, items, c, cx))))
    }
}
