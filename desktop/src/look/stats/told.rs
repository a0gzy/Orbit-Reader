//! What the plate says about the thing under the mouse, and where that thing is.
use super::*;

/// Books that a plate names.
const ROWS: usize = 6;

/// A time, or that nothing was read.
fn time(minutes: u32) -> SharedString {
    if minutes == 0 { t("ui.not.read") } else { numbers::span(minutes) }
}

impl Stats {
    /// Every book of what is told about with its colour, the most read first.
    fn rows(&self, sum: &Sum, cx: &App) -> Vec<(Hsla, SharedString, SharedString)> {
        let shelf = self.kit.model.read(cx).shelf();
        let row = |&(book, _): &(usize, f32)| {
            let tone = *self.around.inks.get(book)?;
            let minutes = self.said.1.iter().find(|part| part.0 == book).map_or(0, |part| part.1);
            let time = if minutes == 0 { t("ui.less.than.minute") } else { numbers::span(minutes) };
            Some((tone, shelf.books.get(book)?.short.clone(), time))
        };
        sum.books.iter().filter(|part| part.1 >= scene::GLANCE).filter_map(row).take(ROWS).collect()
    }

    pub(super) fn told(&self, under: Under, cx: &App) -> Option<(Told, Thing)> {
        let (places, scene, today) = (self.rest(), self.stage.scene(), self.today);
        // The middle of a large ring says everything about a time: no plate says it a second time.
        let in_the_middle = self.is_large() && self.told.is_some();
        if in_the_middle && !matches!(under, Under::Device(_)) {
            return None;
        }
        let (step, own) = chart::slot(scene.columns.len(), places.chart);
        let (left, foot) = (places.left, places.chart_at + places.high);
        let tall = |seconds: f32| (seconds * scene.scale(places.high, self.most.target())).min(places.high);
        // The words under the big figure stay free.
        let over = |x: f32, y: f32, w: f32| Thing::Under { at: [x, y, w, 0.], ceiling: places.chart_at - 8. };
        let of_sum = |title: &str| {
            let (_, sum) = self.told.as_ref()?;
            Some(Told {
                title: sentence(title),
                amount: time(self.said.0),
                // The pile of all time says beside every book what it had of this.
                rows: if self.is_piled() { Vec::new() } else { self.rows(sum, cx) },
                ..Told::default()
            })
        };
        match under {
            Under::Column(i) => {
                let column = scene.columns.get(i).filter(|column| column.when != When::Ahead)?;
                let words = if column.value.is_some() { chart::VALUE } else { 0. };
                Some((of_sum(&column.title)?, over(left + i as f32 * step, foot - tall(column.seconds) - words, own)))
            }
            Under::Strip(i) => {
                let strip = scene.strips.get(i).filter(|strip| strip.seconds >= 60.)?;
                let wide = (strip.columns.len() - 1) as f32 * step + own;
                let at = [left + strip.columns.start as f32 * step, foot + chart::RIBBON, wide, chart::RIBBON_HIGH];
                // Under the ribbon: its columns over it are what one wants to see.
                Some((of_sum(&strip.title)?, Thing::Over(at)))
            }
            Under::Day(day) => {
                let told = of_sum(&numbers::full_day(day))?;
                let thing = match self.area {
                    "near" => self.small_column(day),
                    "week" if self.shows(day) => return None,
                    "week" => {
                        let step = places.narrow / 7.;
                        let x = places.right + numbers::weekday(day) as f32 * step;
                        over(x, places.week_at + 34., step)
                    }
                    // The middle says it, columns and pile answer. Only of another month nothing else on the page knows.
                    "ring" if self.shows(day) || self.said.0 == 0 => return None,
                    "ring" => {
                        // Over the whole ring: the days beside this one stay free.
                        let [x, _, w, _] = self.cell_of(&places, day)?;
                        Thing::Under { at: [x, places.ring_y - places.reach + 14., w, 0.], ceiling: 0. }
                    }
                    // The days on the left say themselves what they are.
                    _ => return None,
                };
                Some((told, thing))
            }
            // In the ring its middle says it. Under all time the hours stand in a row of their own.
            Under::Hours(hour, 1) if self.is_piled() => {
                let step = places.narrow / 24.;
                let [_, y, _, _] = notes::hours_at(&places);
                let told = of_sum(&words::hours(hour, hour + 1))?;
                Some((told, Thing::Under { at: [places.right + hour as f32 * step, y, step, 0.], ceiling: 0. }))
            }
            Under::Paper => {
                let (pages, high) = words::paper(self.report().total.words)?;
                let amount = plural("stats.pages", pages);
                let title = sentence(&fill("stats.paper", &[("high", &high)]));
                let told = Told { title, amount, note: t("stats.paper.page"), ..Told::default() };
                let at = [places.pile_x + places.pile_wide - 40., places.pile_at + places.pile * 0.4, 0., 0.];
                Some((told, Thing::Under { at, ceiling: places.pile_at }))
            }
            Under::Device(device) => {
                let read = self.read(cx);
                let share = read.devices.iter().find(|share| share.device == device)?;
                let title = sentence(&pick("stats.devices.names", device as usize));
                let amount = time(self.minutes_on_devices()[device as usize]);
                let told = Told { title, amount, note: words::words(share.read.words), ..Told::default() };
                let (x, wide) = self.lengths.place(device);
                let ceiling = if self.is_piled() { 0. } else { places.chart_at - 8. };
                let at = [places.right + x, places.devices_at + 34., wide, 0.];
                (!self.is_large()).then_some((told, Thing::Under { at, ceiling }))
            }
            Under::Words => {
                let read = self.read(cx);
                let speed = plural("ui.speed", read.words_per_minute as u64);
                let told = Told { title: words::words(read.total.words), note: speed, ..Told::default() };
                (read.total.words >= 1000).then_some((told, Thing::Over([places.right, 126., 134., 62.])))
            }
            Under::Plan => {
                let (book, days) = self.on_the_left(cx)?;
                let (forecast, ahead) = (self.forecast(&book, &days, cx)?, scene.ahead()?);
                let count = scene::days_left(book.minutes_left, forecast.pace as f32).clamp(1, ahead.len() as i32) as f32;
                let told = Told {
                    title: fill("stats.plan", &[("pace", &words::pace(forecast.pace))]),
                    note: fill("stats.plan.end", &[("title", &book.short), ("day", &words::until(forecast.day, today))]),
                    ..Told::default()
                };
                let wide = count * step - (step - own);
                Some((told, over(left + ahead.start as f32 * step, foot - tall(forecast.pace as f32 * 60.), wide)))
            }
            _ => None,
        }
    }

    /// A column of the days around the one that is shown.
    fn small_column(&self, day: u32) -> Thing {
        let places = self.rest();
        let (step, own) = chart::slot(self.row.len(), places.beside_wide);
        let i = (day % 100 - 1) as usize;
        let y = places.beside_y + near::AROUND_AT + near::around_high(&places) * (1. - self.row.top(i));
        Thing::Under { at: [places.beside_x + i as f32 * step, y, own, 0.], ceiling: places.chart_at }
    }

    /// The first and the last of the days in a row.
    pub(super) fn row_of_days(&self, cx: &App) -> Option<(u32, u32)> {
        let streak = self.kit.model.read(cx).streak();
        // While nothing is read today the row ends yesterday.
        let last = numbers::shift(self.today, if streak.today.seconds < 60. { -1 } else { 0 });
        (streak.current > 0).then(|| (numbers::shift(last, 1 - streak.current as i32), last))
    }
}
