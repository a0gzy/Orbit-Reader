//! The days in a row and the goal of the day: seven circles for the days of this week, as on the tablet. A full circle is a day
//! that reached its goal, an arc is as long as its part of it.
use super::*;

/// Radius of a day, and of today.
const R: f32 = 13.;
const NOW: f32 = 16.;

/// Everything that the seven circles depend on.
#[derive(Clone, PartialEq)]
pub struct Circles {
    /// The days with their minutes, today, the day under the mouse.
    days: Vec<(u32, u32)>,
    today: u32,
    under: Option<u32>,
    goal: u32,
    /// From one day to the next.
    step: f32,
    c: Night,
}

/// The middle of a day.
fn middle(n: usize, step: f32) -> f32 {
    (n as f32 + 0.5) * step
}

fn circles(from: &Circles) -> Drawing {
    let Circles { days, today, under, goal, step, c } = from;
    let mut picture = Drawing::new();
    // Days with a book that follow each other hang on one thread.
    for n in (1..days.len()).filter(|&n| days[n - 1].1 > 0 && days[n].1 > 0) {
        picture.line(&format!("M{} {NOW}H{}", middle(n - 1, *step), middle(n, *step)), 3., c.lamp.opacity(0.32));
    }
    for (n, &(date, read)) in days.iter().enumerate() {
        let (x, r) = (middle(n, *step), if date == *today { NOW } else { R });
        if read >= *goal {
            picture.dot((x, NOW), r, c.lamp);
            let k = r / 13.;
            let tick = format!("M{} {}L{} {}L{} {}", x - 5. * k, NOW + 0.4 * k, x - 1.4 * k, NOW + 4. * k, x + 5.4 * k, NOW - 3.8 * k);
            picture.round(&tick, 2.4, c.ink);
        } else {
            picture.dot((x, NOW), r, c.shelf.mix(c.room, 0.3));
            picture.line(&circle(x, NOW, r - 1.), 1.6, c.well);
            if read > 0 {
                picture.round(&arc(x, NOW, r - 1., 0., 359.9 * read as f32 / *goal as f32), 2.6, c.lamp);
            }
        }
        if *under == Some(date) {
            picture.line(&circle(x, NOW, r + 3.), 1.6, c.text);
        }
    }
    picture
}

impl Stats {
    pub(super) fn week(&self, places: &Places, c: &Night, cx: &mut Context<Self>) -> Option<Div> {
        let share = places::early(places.grown) * places::early(places.piled);
        if share <= 0. {
            return None;
        }
        let rest = Places::now(room(), 0., 0., false);
        let streak = self.kit.model.read(cx).streak();
        let (today, goal) = (self.today, self.goal.unwrap_or(self.daily).max(1));
        let monday = numbers::shift(today, -(numbers::weekday(today) as i32));
        let minutes = |date: u32| words::minutes(self.this_week.on(date));
        let days: Vec<(u32, u32)> = (0..7).map(|n| numbers::shift(monday, n)).map(|date| (date, minutes(date))).collect();
        let step = rest.narrow / 7.;
        let under = if let Some(Under::Day(day)) = self.under { Some(day) } else { None };
        let picture = self.circles.get(Circles { days: days.clone(), today, under, goal, step, c: *c }, circles);
        let names = days.iter().enumerate().map(|(n, &(date, _))| {
            let colour = if date == today || under == Some(date) { c.text } else { c.quiet };
            let weight = if date == today { 700. } else { 600. };
            at(middle(n, step) - 20., 2. * NOW + 5.)
                .w(px(40.))
                .text_center()
                .child(say(weight, 14., 18., pick("ui.weekdays.short", n)).text_color(colour))
        });
        let dates: Vec<u32> = days.iter().map(|day| day.0).filter(|date| *date <= today).collect();
        let find = move |_: &Self, x: f32, _: f32, _: &App| dates.get((x / step).max(0.) as usize).copied().map(Under::Day);
        // The sentence is about today, or about the day under the mouse when it is one of these.
        let day = under.filter(|day| (monday..=today).contains(day)).unwrap_or(today);
        let name = if day == today { sentence(&t("ui.today")) } else { sentence(&pick("ui.weekdays", numbers::weekday(day))) };
        let read = minutes(day);
        let said = match read {
            0 if day == today => fill("stats.today.none", &[("goal", &numbers::span(goal))]),
            0 => format!("{name}, {}", t("ui.not.read")).into(),
            _ if read >= goal => fill("stats.day.done", &[("day", &name), ("span", &numbers::span(read))]),
            _ => fill("stats.day.left", &[("day", &name), ("span", &numbers::span(read)), ("left", &numbers::span(goal - read))]),
        };
        // While the row is broken the best one is said; a reader who has just begun has none, and one day is no row.
        let title = match (streak.current, streak.best) {
            (1, 1) if minutes(today) > 0 => t("stats.row.first"),
            (0, _) | (1, 1) => t("stats.row.none"),
            (now, _) => plural("stats.row", now as u64),
        };
        let best = match (streak.current, streak.best) {
            (_, 0) => SharedString::default(),
            (1, 1) if minutes(today) > 0 => SharedString::default(),
            (1, 1) => t("stats.row.yesterday"),
            (now, best) if now >= best => t("stats.row.best"),
            (_, best) => fill("stats.row.record", &[("days", &plural("ui.days", best as u64))]),
        };
        let head = div()
            .flex()
            .items_end()
            .justify_between()
            .child(self.pointing(div().id("streak"), Under::Row, cx).child(heading(title, c)))
            .child(remark(best, c));
        Some(
            at(rest.right, rest.week_at)
                .w(px(rest.narrow))
                .opacity(share)
                .child(head)
                .child(at(0., 37.).w_full().h(px(2. * NOW + 24.)).child(picture.show()).children(names).child(self.area("week", find, cx)))
                .child(at(0., 37. + 2. * NOW + 31.).child(label(said).text_color(c.quiet).whitespace_nowrap())),
        )
    }
}
