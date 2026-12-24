//! The ring on the screen: which days it shows and in which colours, the hours inside of it, the arc of the period, the lamp on
//! the orbit, and the hand on all of them.
use super::{
    light::{self, Light, Sum},
    ring::{self, Glass, Place, Shown},
    *,
};

/// The colours of the 24 hours.
#[derive(Clone, Copy, PartialEq)]
struct Hues([Hsla; 24]);

impl Mix for Hues {
    fn mix(self, to: Self, share: f32) -> Self {
        Self(std::array::from_fn(|hour| self.0[hour].mix(to.0[hour], share)))
    }
}

/// How much of the colour of its book a day of each shade has; the last one is lighter than the colour itself.
const STRENGTH: [f32; 4] = [0., 0.48, 0.76, 1.];

/// Everything about the ring that is remembered between two frames.
pub struct Around {
    pub year: Year,
    /// The first day with reading: before it nothing is known.
    pub begun: u32,
    /// Minutes that divide the shades.
    pub bounds: [u32; 3],
    /// Colours of the books, by their index, as long as nothing makes them dark.
    pub inks: Vec<Hsla>,
    /// All reading of the year, and the seconds of a long day of it.
    all: Sum,
    pub long: f32,
    cells: Turning,
    /// Only the days that are told about, how far they are there, and how far all others have stepped back into the night.
    lit: Turning,
    there: Ease,
    dark: Ease,
    /// The arc of the period and the pale one over what is pointed at, in weeks.
    arc: Ease<(f32, f32)>,
    ghost: Ease<(f32, f32)>,
    ghost_seen: Ease,
    /// The place of the lamp, in weeks.
    lamp: Glide,
    /// The magnifying glass: its place follows the hand, or glides to a day that is told about elsewhere.
    focus: Glide,
    open: Ease,
    hours: Ease<[f32; 24]>,
    hues: Ease<Hues>,
    /// The hand pulls the arc along the rim.
    pub pulled: bool,
}

/// Days that give way to the same days in other colours.
struct Turning {
    now: Rc<Cells>,
    before: Option<Rc<Cells>>,
    fade: Ease,
}

impl Turning {
    fn new(year: Year) -> Self {
        let now = Rc::new(Cells::new(year, transparent_black(), std::iter::empty()));
        Self { now, before: None, fade: Ease::new(1.).time(Duration::from_millis(180)) }
    }

    fn show(&mut self, cells: Cells, at_once: bool) {
        if cells.is_like(&self.now) {
            return;
        }
        // Interrupted, the new colours come over those that are seen best.
        let last = std::mem::replace(&mut self.now, Rc::new(cells));
        if at_once {
            self.fade.set(1.);
            return;
        }
        if self.fade.at > 0.5 || self.before.is_none() {
            self.before = Some(last);
        }
        self.fade.set(0.);
        self.fade.to(1.);
    }

    /// What is painted in this frame: the old ones, the new ones, and how much of the new ones is there.
    fn seen(&self) -> (Option<Rc<Cells>>, Rc<Cells>, f32) {
        (self.before.clone().filter(|_| self.fade.at < 1.), self.now.clone(), self.fade.at)
    }
}

impl Around {
    pub fn new(year: Year) -> Self {
        let soft = |ms: u64| Ease::new(0.).time(Duration::from_millis(ms));
        Self {
            year,
            begun: 0,
            bounds: [15, 30, 60],
            inks: Vec::new(),
            all: Sum::default(),
            long: 1800.,
            cells: Turning::new(year),
            lit: Turning::new(year),
            there: soft(170),
            dark: soft(170),
            arc: Ease::new((0., 0.)).time(Duration::from_millis(380)).curve(curve::both),
            ghost: Ease::new((0., 0.)).time(Duration::from_millis(160)),
            ghost_seen: soft(140),
            lamp: Glide::new(0., 15.).grain(0.004),
            focus: Glide::new(0., 16.).grain(0.004),
            open: soft(200),
            hours: Ease::new([0.; 24]).time(Duration::from_millis(280)),
            hues: Ease::new(Hues([transparent_black(); 24])).time(Duration::from_millis(200)),
            pulled: false,
        }
    }

    pub fn moving(&mut self) -> [&mut dyn Moves; 12] {
        [
            &mut self.cells.fade,
            &mut self.lit.fade,
            &mut self.there,
            &mut self.dark,
            &mut self.arc,
            &mut self.ghost,
            &mut self.ghost_seen,
            &mut self.lamp,
            &mut self.focus,
            &mut self.open,
            &mut self.hours,
            &mut self.hues,
        ]
    }

    /// After a step: the days that have gone are not kept.
    pub fn settle(&mut self) {
        for days in [&mut self.cells, &mut self.lit] {
            if days.fade.at >= 1. {
                days.before = None;
            }
        }
    }

    /// Every day of the year with reading: its seconds and the book that was read longest.
    pub fn days(&self) -> &std::collections::BTreeMap<u32, (f32, usize)> {
        &self.all.days
    }

    /// How long the 24 hours are now, as shares of the longest one, and their colours.
    pub fn hours_shown(&self) -> ([f32; 24], [Hsla; 24]) {
        (self.hours.at, self.hues.at.0)
    }

    /// All days of the year that have this shade.
    pub fn days_of_shade(&self, shade: usize) -> Rc<[u32]> {
        let days = self.all.days.iter().filter(|(_, day)| light::shade(day.0, self.bounds) == shade);
        days.map(|(date, _)| *date).collect()
    }

    pub fn ring(&self, places: &Places) -> Ring {
        let glass = Glass { focus: self.focus.at, open: self.open.at };
        Ring::new((places.ring_x, places.ring_y), places.reach, self.year, glass)
    }

    /// The lamp as it stands on the orbit, for the way to another screen.
    pub fn own_lamp(&self, places: &Places) -> Lamp {
        let (ring, r) = (self.ring(places), lamp_of(places.grown));
        Lamp { share: None, at: ring.at(ring::ORBIT, ring.week(self.lamp.at)), r, air: [(2.2 * r, 0.22), (3. * r, 0.)], told: None }
    }
}

/// How large it is there.
fn lamp_of(grown: f32) -> f32 {
    3.6 + 1.6 * grown
}

/// The colour of a day of this shade. A day is small: it needs a little more light than a column to be of the same colour.
fn tinted(ground: Hsla, tone: Hsla, text: Hsla, shade: usize) -> Hsla {
    if shade >= STRENGTH.len() { tone.mix(text, 0.45) } else { ground.mix(tone.mix(text, 0.1), STRENGTH[shade]) }
}

impl Stats {
    /// Gives the ring its days, its hours, its arc and its lamp for what is shown and told now.
    pub(super) fn shine(&mut self, at_once: bool, cx: &App) {
        let model = self.kit.model.read(cx);
        let ever = model.report(Span::All, self.today, None);
        self.around.begun = if ever.total.seconds > 0. { ever.from } else { self.today };
        // All time has no ring; the last one stays until somebody comes back to a year.
        if !self.is_piled() {
            self.around.year = Year::of(self.period.date.min(self.today));
        }
        let year = self.around.year;
        let of_year = Light::days(year.first(), year.first() + 1130);
        self.around.all = Sum::of(&self.pieces, &[&of_year]);
        self.around.bounds = light::bounds(self.around.all.days.values().map(|day| day.0));
        // A long day, not the longest one.
        let mut read: Vec<f32> = self.around.all.days.values().map(|day| day.0).filter(|seconds| *seconds >= 60.).collect();
        read.sort_by(f32::total_cmp);
        self.around.long = read.get(read.len() * 9 / 10).copied().unwrap_or(1800.).max(600.);
        let (cells, lit) = self.colour_days(&of_year);
        self.around.cells.show(cells, at_once);
        self.around.there.to(lit.is_some() as u8 as f32);
        // Around a single day the year goes on: it does not get as dark as around a month or an hour.
        let depth = if self.told.as_ref().is_some_and(|(light, _)| light.is_one_day()) { 0.45 } else { 0.7 };
        self.around.dark.to(if lit.is_some() { depth } else { 0. });
        // The last ones keep their light while the others come back.
        if let Some(lit) = lit {
            self.around.lit.show(lit, self.around.there.at <= 0.);
        }
        self.turn_hours(at_once);

        // The arc over the period: as far as anything is known, and never beyond today.
        let report = self.report();
        let (from, to) = (report.from.max(self.around.begun), report.to);
        let to = if self.is_large() { to.min(self.today) } else { to };
        let weeks = |from: u32, to: u32| (year.nearest(from) as f32 / 7., (year.nearest(to) + 1) as f32 / 7.);
        let whole = |from: u32, to: u32| ((year.nearest(from) / 7) as f32, (year.nearest(to) / 7 + 1) as f32);
        let arc = if self.is_large() { weeks(from, to) } else { whole(report.from, report.to) };
        let own = (from, to);
        // Pulled by the hand it hurries after it, otherwise it travels.
        let (time, way): (_, fn(f32) -> f32) = if self.around.pulled { (180, curve::out) } else { (380, curve::both) };
        self.around.arc = self.around.arc.clone().time(Duration::from_millis(time)).curve(way);
        let told = self.told.as_ref().and_then(|(light, _)| light.days.filter(|_| light.is_of_days())).filter(|days| *days != own);
        let here = |date: u32| year.cell(date).is_some();
        let ghost = told.filter(|(from, to)| here(*from) || here(*to)).filter(|(from, to)| from != to).map(|(from, to)| weeks(from, to));
        let around = &mut self.around;
        if let Some(ghost) = ghost {
            if around.ghost_seen.at <= 0. { around.ghost.set(ghost) } else { around.ghost.to(ghost) }
        }
        around.ghost_seen.to(ghost.is_some() as u8 as f32);
        // The lamp stands on today, or at the end of what is shown; it runs to the day under the mouse.
        let day = told.filter(|(from, to)| from == to && here(*from)).map(|(day, _)| day);
        let place = |date: u32| (year.nearest(date) as f32 + 0.5) / 7.;
        let lamp = place(day.unwrap_or(to.min(self.today)));
        if at_once {
            around.arc.set(arc);
            around.lamp.set(lamp);
        } else {
            around.arc.to(arc);
            around.lamp.to(lamp);
        }
        // The glass opens over a single day. Under the hand it is there at once, see `touch`.
        around.open.to(day.is_some() as u8 as f32);
        if let Some(day) = day.filter(|_| self.area != "ring") {
            let week = (year.nearest(day) / 7) as f32 + 0.5;
            if around.open.at <= 0. { around.focus.set(week) } else { around.focus.to(week) }
        }
    }

    /// All days of the year, and those among them that are told about, when something is.
    fn colour_days(&self, of_year: &Light) -> (Cells, Option<Cells>) {
        let c = night(self.side.book());
        let around = &self.around;
        let year = around.year;
        // A book or a device under the mouse takes the place of the one that was chosen.
        let own = match &self.told {
            Some((light, _)) if light.book.is_some() || light.device.is_some() => {
                Light { book: light.book, device: light.device, ..Light::default() }
            }
            _ => self.light_of_lens(),
        };
        let all = Sum::of(&self.pieces, &[of_year, &own]);
        // Hours of the day light every day in which something was read at that time.
        let part = self.told.as_ref().filter(|(light, _)| light.hours.is_some() && self.period.span != Span::Day);
        let part = part.map(|(light, _)| Sum::of(&self.pieces, &[of_year, &own, light]));
        let days = self.told.as_ref().map(|(light, _)| light).filter(|light| light.is_of_days());
        let report = self.report();
        // Beside a month the other days of the year step back.
        let shown = |date: u32| self.is_large() || own != Light::default() || (report.from..=report.to).contains(&date);
        // A day without a book has no colour at all: it must not look like a dark one of some book.
        let (ground, empty) = (c.room, c.room.mix(c.text, 0.085));
        let known = around.begun..=self.today;
        let colour = |date: u32| {
            let shade = light::shade(all.on(date), around.bounds);
            let tone = match (own.device, all.days.get(&date)) {
                (Some(_), _) => c.bar[2],
                (_, Some((_, book))) => around.inks.get(*book).copied().unwrap_or(c.act),
                _ => c.act,
            };
            if shade == 0 { empty } else { tinted(ground, tone, c.text, shade) }
        };
        let whole = |cell: usize| match year.date(cell) {
            Some(date) if known.contains(&date) => Shown::Shade(colour(date).mix(ground, if shown(date) { 0. } else { 0.42 })),
            Some(date) if date > self.today && date / 100 == self.today / 100 => Shown::Edge,
            _ => Shown::Star,
        };
        // A day has its week with it: that is what the glass opens and what stands in the middle as columns.
        let monday = |date: u32| numbers::shift(date, -(numbers::weekday(date) as i32));
        let week = days.filter(|light| light.is_one_day()).and_then(|light| light.days).map(|(day, _)| monday(day));
        let meant = |date: &u32| match (&part, days) {
            (Some(part), _) => part.on(*date) >= 59.95,
            (_, Some(days)) => days.has_day(*date) || week.is_some_and(|week| monday(*date) == week),
            _ => false,
        };
        let lit = |cell: usize| {
            let date = year.date(cell).filter(|date| known.contains(date)).filter(meant)?;
            Some((cell, Shown::Shade(colour(date))))
        };
        let lit = (part.is_some() || days.is_some()).then(|| Cells::new(year, c.line, year.cells().filter_map(lit)));
        (Cells::new(year, c.line, year.cells().map(|cell| (cell, whole(cell)))), lit)
    }

    /// Seconds of every hour as they are drawn, of what is told about or of the period: nothing for an hour that has no minute in words, see
    /// `words::drawn`. Those of the open day have the minutes that stand in the chart.
    pub(super) fn hours_drawn(&self, told: Option<&(Light, Rc<Sum>)>) -> [f32; 24] {
        let lens = self.light_of_lens();
        let (light, sum) = told.map_or((&lens, &self.whole), |(light, sum)| (light, sum));
        let is_open = self.period.span == Span::Day && light.device.is_none() && light.has_day(self.period.date);
        let book = light.book.or(self.chosen());
        let own = |hour: usize| if self.of_day.of(book, (hour as u32, 1)) > 0 { sum.hours[hour] } else { 0. };
        std::array::from_fn(|hour| if is_open { own(hour) } else { words::drawn(sum.hours[hour]) })
    }

    /// The hours in the ring: those of what is told about, or of the period with its three strongest ones lit.
    fn turn_hours(&mut self, at_once: bool) {
        let c = night(self.side.book());
        // An hour under the mouse is one of the hours of the period.
        let told = self.told.as_ref().filter(|(light, _)| light.hours.is_none() || self.period.span == Span::Day);
        let sum = told.map_or(&self.whole, |(_, sum)| sum);
        let one_day = told.map_or(self.period.span == Span::Day, |(light, _)| light.is_one_day());
        // A few minutes of a day do not fill the ring.
        let hours = self.hours_drawn(told);
        let most = hours.iter().copied().fold(if one_day { 1800. } else { 60. }, f32::max);
        let lengths = hours.map(|seconds| seconds / most);
        let own = told.and_then(|(light, _)| light.book).or(self.chosen());
        let peak = sum.best_hours().filter(|_| !one_day && own.is_none()).map(|(from, count, _)| (from, count));
        let lit = self.told.as_ref().and_then(|(light, _)| light.hours);
        let within = |hours: Option<(u32, u32)>, hour: usize| hours.is_some_and(|(from, count)| (hour as u32 + 24 - from) % 24 < count);
        let quiet = c.act.mix(c.room, 0.12);
        let hues = std::array::from_fn(|hour| {
            let book = if one_day { sum.in_hours[hour] } else { own };
            let tone = book.and_then(|book| self.around.inks.get(book).copied()).unwrap_or(quiet);
            let tone = if within(peak, hour) { c.peak() } else { tone };
            match lit {
                Some(_) if within(lit, hour) => c.peak().mix(c.text, 0.4),
                Some(_) => tone.mix(c.room, 0.6),
                None => tone,
            }
        });
        if at_once {
            self.around.hours.set(lengths);
            self.around.hues.set(Hues(hues));
        } else {
            self.around.hours.to(lengths);
            self.around.hues.to(Hues(hues));
        }
    }

    /// The hand on the ring.
    fn touch(&mut self, ring: Ring, s: Scrub, cx: &mut Context<Self>) {
        if s.phase == Phase::Leave && self.area != "ring" {
            return;
        }
        self.area = "ring";
        let reach = ring.reach();
        let (x, y) = (s.x + ring.x - reach, s.y + ring.y - reach);
        let place = if s.phase == Phase::Leave { None } else { ring.place(x, y) };
        if s.phase == Phase::Down {
            self.around.pulled = !self.is_large() && self.period.span != Span::Day && matches!(place, Some(Place::Rim(_)));
        }
        if self.around.pulled && s.held() {
            // Pressed on the rim the arc comes there, and pulled it follows, wherever the mouse is.
            let day = ring.year.date(ring.day_along(x, y)).unwrap_or(self.today).clamp(self.around.begun, self.today);
            self.outer.clear();
            self.pressed = None;
            if !self.shows(day) {
                self.go(Period::new(self.period.span, day), cx);
            }
            return;
        }
        self.around.pulled = false;
        let known = self.around.begun..=self.today;
        let found = match place {
            Some(Place::Day(cell)) => ring.year.date(cell).filter(|day| known.contains(day)).map(Under::Day),
            Some(Place::Rim(cell)) => {
                let month = ring.year.date(cell).unwrap_or(self.today) / 100;
                (known.start() / 100..=known.end() / 100).contains(&month).then_some(Under::Month(month))
            }
            Some(Place::Hour(hour)) => (self.hours_drawn(None)[hour as usize] > 0.).then_some(Under::Hours(hour, 1)),
            Some(Place::Hub) => Some(Under::Hub),
            None => None,
        };
        if let Some(Place::Day(_)) = place {
            // The glass stands where the hand is, or the hand would be over another week than the one that is seen there.
            self.around.focus.set(ring.along(x, y));
        }
        self.pointed(s.phase, found, cx);
        cx.notify();
    }

    pub(super) fn ring(&self, places: &Places, c: &Night, cx: &mut Context<Self>) -> Div {
        // The pile comes into its place.
        let share = places::early(places.piled);
        if share <= 0. {
            return div();
        }
        let around = &self.around;
        let ring = around.ring(places);
        let year = ring.year;
        let grown = places.grown;
        let ((before, cells, fade), (lit_before, lit, lit_fade)) = (around.cells.seen(), around.lit.seen());
        let (there, dark) = (around.there.at, around.dark.at);
        let (hours, hues) = (around.hours.at, around.hues.at);
        let (arc, ghost, ghost_seen, lamp) = (around.arc.at, around.ghost.at, around.ghost_seen.at, around.lamp.at);
        // On its way between two screens the lamp is drawn over both of them.
        let stands = !self.passage.has(Along::Lamp, cx);
        // The day that is meant: today, or the one that is open.
        let open = (self.period.span == Span::Day).then_some(self.period.date);
        let chosen = year.cell(open.unwrap_or(self.today));
        let present = year.cell(self.today).filter(|cell| chosen != Some(*cell));
        let day = self.told.as_ref().and_then(|(light, _)| light.days.filter(|(from, to)| from == to && light.is_of_days()));
        let under = day.and_then(|(day, _)| year.cell(day));
        let streak = self.row_of_days(cx).filter(|(from, to)| year.cell(*from).is_some() || year.cell(*to).is_some());
        let row = streak.map(|(from, to)| (year.nearest(from) as f32 / 7., (year.nearest(to) + 1) as f32 / 7.));
        let row_lit = self.under == Some(Under::Row);
        // The day on which the book on the left will end, as long as the hand moves it.
        let finish = self.finish(cx).filter(|_| self.under == Some(Under::Plan)).and_then(|day| year.cell(day));
        let hub = self.under == Some(Under::Hub) && self.larger().is_some();
        let grip = !self.is_large() && matches!(self.under, Some(Under::Month(month)) if self.shows(month * 100 + 1));
        // The part of the goal that an open day reached runs round the middle.
        let goal = self.daily.max(1) as f32 * 60.;
        let done = open.map_or(0., |_| (self.whole.seconds as f32 / goal).min(1.)) * (1. - grown);
        let months: Vec<(SharedString, Hsla)> = (1..=12)
            .map(|month| {
                let date = year.year * 100 + month as u32;
                let there = (around.begun / 100..=self.today / 100).contains(&date);
                let on = self.under == Some(Under::Month(date)) || day.is_some_and(|(day, _)| day / 100 == date);
                let on = on || (self.told.is_none() && !self.is_large() && self.period.date / 100 == date);
                let colour = if on { c.text } else { c.quiet.opacity(if there { 1. } else { 0.4 }) };
                (pick("ui.months.short", month - 1), colour)
            })
            .collect();
        let hour = if let Some(Under::Hours(hour, 1)) = self.under { Some(hour as usize) } else { None };
        let weekday = day.map(|(day, _)| numbers::weekday(day));
        let c = *c;
        let drawn = painted(move |brush| {
            ring.ground(&c, if hub { c.lamp } else { c.line.opacity(0.35) }, brush);
            // What is not told about steps back into the night; what is lies over it in its full light.
            if let Some(before) = before {
                before.paint(ring, 1. - dark, brush);
            }
            cells.paint(ring, fade * (1. - dark), brush);
            if let Some(before) = lit_before {
                before.paint(ring, there * (1. - lit_fade), brush);
            }
            lit.paint(ring, there * lit_fade, brush);
            for (hour, (length, hue)) in hours.into_iter().zip(hues.0).enumerate() {
                ring.hour(hour, (0., length), hue, brush);
            }
            let pen = 2.2 + 0.8 * grown;
            if done > 0.003 {
                ring.bow(ring::HUB, (0., 359.9 * done), pen, c.lamp, brush);
            }
            if let Some(row) = row {
                ring.arc(ring::ROW, row, if row_lit { 3. } else { 1.8 }, c.text.opacity(if row_lit { 1. } else { 0.55 }), brush);
            }
            ring.arc(ring::ORBIT, ghost, pen, c.text.opacity(0.6 * ghost_seen), brush);
            ring.arc(ring::ORBIT, arc, if grip { pen + 1.6 } else { pen }, c.lamp.opacity(0.9), brush);
            if let Some(cell) = present {
                ring.outline(cell, 0.4, 1.4, c.text.opacity(0.7), brush);
            }
            if let Some(cell) = chosen {
                ring.outline(cell, -0.4, 1.6 + 0.6 * grown, c.lamp, brush);
            }
            if let Some(cell) = under {
                ring.outline(cell, -0.8, 2.2, c.text, brush);
            }
            if let Some(cell) = finish {
                ring.lamp(ring::ORBIT, (cell as f32 + 0.5) / 7., 4., &c, brush);
            }
            if stands {
                ring.lamp(ring::ORBIT, lamp, lamp_of(grown), &c, brush);
            }

            // Words: names of the months outside, hours inside, the weekdays in the gap of a large ring.
            let size = 13.5 + 1.5 * grown.round();
            let letters = brush::small(600., size, 18.);
            for (month, (name, colour)) in months.into_iter().enumerate() {
                let (x, y) = ring.name_of(month + 1);
                brush.words(&name, x, y - 9., TextAlign::Center, letters, colour);
            }
            for n in (0..24).step_by(if grown > 0.5 { 3 } else { 6 }) {
                let (x, y) = ring.number_of(n);
                let colour = if hour == Some(n) { c.text } else { c.quiet };
                brush.words(&n.to_string().into(), x, y - 8., TextAlign::Center, brush::small(600., size - 1., 16.), colour);
            }
            if grown > 0.6 {
                let near = |n: usize| weekday.is_none_or(|on| n == on || n.abs_diff(on) > 1);
                for n in (0..7).filter(|&n| (n % 2 == 0 && near(n)) || weekday == Some(n)) {
                    let (x, y) = ring.name_of_weekday(n);
                    let colour = if weekday == Some(n) { c.text } else { c.quiet }.opacity((grown - 0.6) / 0.4);
                    brush.words(&pick("ui.weekdays.short", n), x, y - 8., TextAlign::Center, brush::small(600., 13., 16.), colour);
                }
            }
        });
        let reach = ring.reach();
        let view = cx.entity();
        let cursor = if grip { CursorStyle::OpenHand } else { self.cursor() };
        let within = move |x: f32, y: f32| polar(reach, reach, x, y).0 <= reach;
        let hand = scrub("ring", move |s, _, cx| view.update(cx, |this, cx| this.touch(ring, s, cx))).within(within).cursor(cursor);
        div()
            .absolute()
            .inset_0()
            .opacity(share)
            .child(drawn)
            .child(self.heart(ring, grown, &c, cx))
            .child(at(ring.x - reach, ring.y - reach).size(px(2. * reach)).child(hand))
    }

    /// Where a day of the ring is seen, for the plate that tells about it.
    pub(super) fn cell_of(&self, places: &Places, day: u32) -> Option<brush::Rect> {
        let ring = self.around.ring(places);
        let (x, y) = ring.middle(ring.year.cell(day)?);
        Some([x - 8., y - 8., 16., 16.])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn more_reading_is_a_stronger_colour() {
        let (ground, tone, text) = (rgb(0x000000).into(), rgb(0x3366cc).into(), rgb(0xffffff).into());
        let light: Vec<f32> = (0..5).map(|shade| tinted(ground, tone, text, shade).l).collect();
        assert!(light.windows(2).all(|pair| pair[0] < pair[1]), "{light:?}");
    }
}
