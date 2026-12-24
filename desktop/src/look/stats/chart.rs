//! The paint of a chart: columns made of books, the line of the goal, the days that come, the ribbon.
use super::{
    brush::{Brush, figures, small},
    scene::{self, Scene, When},
};
use crate::{
    look::Night,
    model::{Period, Span},
    ui::{numbers, prelude::*},
};
use std::{ops::Range, rc::Rc};

/// Under the columns: their names, the times of the ribbon and the ribbon itself, from the lower edge of the chart.
const NAMES: f32 = 5.;
const LABELS: f32 = 35.;
pub const RIBBON: f32 = 56.;
pub const RIBBON_HIGH: f32 = 22.;
/// The shortest piece of a ribbon.
const HAIR: f32 = 3.;
/// Height of the words over a column.
pub const VALUE: f32 = 24.;
/// How far everything goes dark that is not told about.
const DIM: f32 = 0.45;

/// Minutes a day of a forecast, and those that are left to read.
#[derive(Clone, Copy, PartialEq)]
pub struct Plan {
    pub pace: f32,
    pub left: f32,
}

/// The light on the columns of one period: what is under the mouse, or a device that was chosen.
#[derive(Clone)]
pub struct Lit {
    pub period: Period,
    /// Columns that keep their whole light.
    pub bright: Rc<[bool]>,
    /// Seconds of every column that belong to the light where it means only a part of it; `hue` is their colour.
    pub parts: Rc<[f32]>,
    pub hue: Hsla,
}

/// How a chart is seen in this frame.
pub struct View {
    pub c: Night,
    /// Colours of the books, by their index.
    pub tones: Rc<[Hsla]>,
    /// The book that stands at the foot of every column, the one that stood there before, and how far the change is.
    pub foot: (Option<usize>, Option<usize>, f32),
    pub lit: Option<Lit>,
    /// How strong that light is, and the one on the days that come, 0 to 1.
    pub power: f32,
    pub coming: f32,
    /// Minutes of the goal, and whether the mouse has it.
    pub goal: Option<(f32, bool)>,
    pub plan: Option<Plan>,
    /// Seconds that reach the upper edge in the chart of this period, on their way to those of its scene.
    pub most: (Period, f32),
    /// How much of the ribbon is seen: beside a large ring there is none.
    pub ribbon: f32,
}

impl View {
    /// Whether some columns keep their light; None while nothing is told about.
    fn lights(&self, period: Period, columns: &Range<usize>) -> Option<bool> {
        let lit = self.lit.as_ref().filter(|lit| lit.period == period)?;
        lit.bright.get(columns.clone()).map(|bright| bright.iter().all(|bright| *bright))
    }

    /// Words are bright only when they are pointed at; a colour goes dark when something else is.
    fn ink(&self, period: Period, columns: &Range<usize>) -> Hsla {
        if self.lights(period, columns) == Some(true) { self.c.quiet.mix(self.c.text, self.power) } else { self.c.quiet }
    }

    fn dim(&self, colour: Hsla, period: Period, columns: &Range<usize>) -> Hsla {
        let dark = DIM * if self.lights(period, columns) == Some(false) { self.power } else { 0. };
        colour.mix(self.c.room, dark.max(DIM * self.coming))
    }
}

/// The columns of a chart of this width: how far one is from the next, how wide it is.
pub fn slot(columns: usize, wide: f32) -> (f32, f32) {
    let gap = match columns {
        24.. => 3.,
        12.. => 6.,
        _ => 10.,
    };
    let step = (wide + gap) / columns.max(1) as f32;
    (step, step - gap)
}

/// Where the columns of a chart stand in this frame.
struct Grid {
    left: f32,
    step: f32,
    /// Width of a column.
    own: f32,
    high: f32,
    /// Units for a second.
    scale: f32,
    /// How much of the chart is seen.
    alpha: f32,
}

impl Grid {
    fn x(&self, column: usize) -> f32 {
        self.left + column as f32 * self.step
    }

    fn wide(&self, columns: &Range<usize>) -> f32 {
        (columns.len() - 1) as f32 * self.step + self.own
    }
}

/// Lower edges of the books of a column, in seconds, when one of them stands at the foot.
fn stacked(parts: &[(usize, f32)], foot: Option<usize>) -> impl Iterator<Item = f32> {
    let mut below = parts.iter().find(|part| Some(part.0) == foot).map_or(0., |part| part.1);
    parts.iter().map(move |&(book, seconds)| {
        if Some(book) == foot {
            return 0.;
        }
        below += seconds;
        below - seconds
    })
}

impl Scene {
    /// Units for a second when so many seconds reach the upper edge of a chart of this height.
    pub fn scale(&self, high: f32, most: f32) -> f32 {
        // Words over the columns need their room.
        let head = if self.period.span == Span::Month { 5. } else { VALUE + 2. };
        (high - head) / most
    }

    /// The column at a place of a chart of this width.
    pub fn column_at(&self, x: f32, wide: f32) -> Option<usize> {
        let i = (x / slot(self.columns.len(), wide).0).floor();
        (i >= 0. && (i as usize) < self.columns.len()).then_some(i as usize)
    }

    /// Paints the chart between two edges, `high` for its columns.
    pub fn paint(&self, brush: &mut Brush, view: &View, (left, right): (f32, f32), high: f32, alpha: f32) {
        let (step, own) = slot(self.columns.len(), right - left);
        let most = if view.most.0 == self.period { view.most.1 } else { self.most };
        let grid = Grid { left, step, own, high, scale: self.scale(high, most), alpha };
        self.goal(brush, view, &grid);
        let every = self.every(&grid, brush.app());
        for i in 0..self.columns.len() {
            // What is out of the picture while the eye moves costs nothing.
            if grid.x(i) + own > -60. && grid.x(i) < brush.wide() + 60. {
                self.column(brush, view, &grid, i);
                if self.has_name(i, every) {
                    self.name(brush, view, &grid, i);
                }
            }
        }
        if let Some((count, words)) = &self.before
            && Face::Sans.width(500., words, brush.app()) * 15. < *count as f32 * step
        {
            brush.words(words, left, high - 34., TextAlign::Left, small(500., 15., 20.), view.c.quiet.opacity(0.8 * alpha));
        }
        self.plan(brush, view, &grid);
        for strip in &self.strips {
            self.strip(brush, view, &grid, strip);
        }
    }

    /// The line of the goal; it makes room for the words over the columns.
    fn goal(&self, brush: &mut Brush, view: &View, grid: &Grid) {
        let Some((minutes, held)) = view.goal.filter(|_| scene::has_goal(self.period.span)) else { return };
        let y = grid.high - minutes * 60. * grid.scale;
        let colour = if held { view.c.quiet } else { view.c.well }.opacity(grid.alpha);
        let mut left = grid.left;
        for (i, column) in self.columns.iter().enumerate() {
            let top = grid.high - column.seconds * grid.scale;
            if column.value.is_some() && (top - VALUE - 2. ..=top).contains(&y) {
                brush.rect([left, y - 2., grid.x(i) - left, 2.], colour);
                left = grid.x(i) + grid.own;
            }
        }
        brush.rect([left, y - 2., grid.x(self.columns.len()) - left, 2.], colour);
    }

    fn column(&self, brush: &mut Brush, view: &View, grid: &Grid, i: usize) {
        let (c, column, this) = (&view.c, &self.columns[i], &(i..i + 1));
        let Grid { own, high, scale, alpha, .. } = *grid;
        let x = grid.x(i);
        if column.parts.is_empty() {
            let ground = if column.when == When::Ahead { c.empty() } else { c.well };
            brush.rect([x, high - 4., own, 4.], ground.opacity(alpha));
        }
        let (now, before, share) = view.foot;
        let places = stacked(&column.parts, before).zip(stacked(&column.parts, now)).map(|(a, b)| a + (b - a) * share);
        for (&(book, seconds), below) in column.parts.iter().zip(places) {
            // Two units between the books let the room through.
            let cut = if below > 1. { 2. } else { 0. };
            let (bottom, top) = (high - below * scale - cut, high - (below + seconds) * scale);
            let colour = view.dim(view.tones[book], self.period, this).opacity(alpha);
            brush.rect([x, top.min(bottom - 1.), own, (bottom - top).max(1.)], colour);
        }
        if let Some((seconds, hue)) = self.part(view, this) {
            brush.rect([x, high - seconds * scale, own, seconds * scale], hue.opacity(alpha * view.power));
        }
        if let Some(value) = column.value.as_ref().filter(|_| own > 15.) {
            let letters = if self.columns.len() > 12 { figures(16., 20.) } else { figures(20., VALUE) };
            let y = high - column.seconds * scale - letters.3 - 1.;
            brush.words(value, x + own / 2., y, TextAlign::Center, letters, view.ink(self.period, this).opacity(alpha));
        }
    }

    /// Seconds of some columns that belong to the light, and their colour.
    fn part(&self, view: &View, columns: &Range<usize>) -> Option<(f32, Hsla)> {
        let lit = view.lit.as_ref().filter(|lit| lit.period == self.period)?;
        Some((lit.parts.get(columns.clone())?.iter().sum(), lit.hue)).filter(|part| part.0 > 0.)
    }

    /// Whether the columns are the months of all time.
    fn is_by_months(&self) -> bool {
        self.period.span == Span::All && !self.is_by_weeks()
    }

    /// Of very many columns only some have room for their names: one of so many.
    fn every(&self, grid: &Grid, cx: &App) -> usize {
        let widest = match self.period.span {
            Span::Month => 14.,
            Span::All => self.columns.iter().map(|column| Face::Narrow.width(900., &column.name, cx) * 16. + 6.).fold(24., f32::max),
            _ => 24.,
        };
        apart(widest / grid.step, self.is_by_months())
    }

    /// Of the months it is January that is always named: it says the year.
    fn has_name(&self, i: usize, every: usize) -> bool {
        let (year, month, _) = numbers::parts(self.columns[i].days.0);
        let place = if self.is_by_months() { year as usize * 12 + month - 1 } else { i };
        place.is_multiple_of(every)
    }

    fn name(&self, brush: &mut Brush, view: &View, grid: &Grid, i: usize) {
        let column = &self.columns[i];
        let now = column.when == When::Now;
        let colour = match self.end_of(view.plan) {
            Some(end) if end == i => view.c.lamp,
            _ if now => view.c.text,
            _ => view.ink(self.period, &(i..i + 1)),
        };
        // Today is larger, unless its name is as long as the column is wide.
        let size = if grid.own > 30. { 18. } else { 16. };
        let size = if now && column.name.chars().count() <= 3 { size + 4. } else { size };
        // The first and the last one end with the chart when they are wider than their columns.
        let half = Face::Narrow.width(900., &column.name, brush.app()) * size / 2.;
        let (first, last) = (grid.left + half, grid.x(self.columns.len() - 1) + grid.own - half);
        let middle = (grid.x(i) + grid.own / 2.).min(last).max(first);
        brush.words(&column.name, middle, grid.high + NAMES, TextAlign::Center, figures(size, 20.), colour.opacity(grid.alpha));
    }

    /// The day on which a book ends, when it is one of this chart.
    fn end_of(&self, plan: Option<Plan>) -> Option<usize> {
        let (plan, days) = (plan?, self.ahead()?);
        let count = scene::days_left(plan.left as u32, plan.pace) as usize;
        (1..=days.len()).contains(&count).then(|| days.start + count - 1)
    }

    /// The days that come, as high as somebody means to read, until the book ends.
    fn plan(&self, brush: &mut Brush, view: &View, grid: &Grid) {
        let Some((plan, ahead)) = view.plan.zip(self.ahead()) else { return };
        let (c, power) = (&view.c, view.coming);
        // Quieter than what was read, until the mouse is on it.
        // It steps back like everything else while something is told about.
        let told = if view.lit.is_some() { 0.45 * view.power } else { 0. };
        let rest = c.beam.mix(c.room, 0.3 + 0.7 * told);
        for (day, minutes) in scene::ahead(plan.left, plan.pace, ahead.len()).into_iter().enumerate() {
            let (x, tall) = (grid.x(ahead.start + day), (minutes * 60. * grid.scale).max(4.));
            brush.rect([x, grid.high - tall, grid.own, tall], rest.mix(c.core, 0.7 * power).opacity(grid.alpha));
            brush.rect([x, grid.high - tall, grid.own, 2.], c.core.mix(c.lamp, 0.2 + 0.8 * power).mix(c.room, told).opacity(grid.alpha));
        }
    }

    /// A piece of the ribbon: every book as long as its share of the time.
    fn strip(&self, brush: &mut Brush, view: &View, grid: &Grid, strip: &scene::Strip) {
        let (left, wide, alpha) = (grid.x(strip.columns.start), grid.wide(&strip.columns), grid.alpha * view.ribbon);
        if alpha <= 0. {
            return;
        }
        let label = shortened(&strip.label, wide + 2., brush.app());
        let ink = view.ink(self.period, &strip.columns).opacity(alpha);
        brush.words(&label, left, grid.high + LABELS, TextAlign::Left, small(600., 14., 18.), ink);
        let y = grid.high + RIBBON;
        // Those that would only be a hair are left out: many of them would look like the back of a parcel.
        let parts: Vec<&(usize, f32)> = strip.parts.iter().filter(|part| part.1 / strip.seconds * wide >= HAIR).collect();
        if parts.is_empty() {
            brush.rect([left, y, wide, RIBBON_HIGH], view.c.empty().opacity(alpha));
            return;
        }
        let weights: Vec<f32> = parts.iter().map(|part| part.1).collect();
        let lengths = scene::share_out(&weights, wide - 2. * (weights.len() - 1) as f32, 1., f32::MAX);
        let mut x = left;
        for (&(book, _), length) in parts.into_iter().zip(lengths) {
            brush.rect([x, y, length, RIBBON_HIGH], view.dim(view.tones[book], self.period, &strip.columns).opacity(alpha));
            x += length + 2.;
        }
        if let Some((seconds, hue)) = self.part(view, &strip.columns) {
            brush.rect([left, y, seconds / strip.seconds * wide, RIBBON_HIGH], hue.opacity(alpha * view.power));
        }
    }
}

/// How many columns one name needs that is as wide as so many of them. Of months so many as divide a year evenly, or whole years.
fn apart(widest: f32, months: bool) -> usize {
    let least = widest.ceil().max(1.) as usize;
    let even = |least: usize| [1, 2, 3, 6].into_iter().find(|every| *every >= least).unwrap_or(least.div_ceil(12) * 12);
    if months { even(least) } else { least }
}

/// Words over a piece of the ribbon: with dots when they are longer than it, and none when nothing of them would be left. Then
/// the plate under the mouse says them.
fn shortened(words: &SharedString, wide: f32, cx: &App) -> SharedString {
    let width = |text: &str| Face::Sans.width(600., text, cx) * 14.;
    if width(words) <= wide {
        return words.clone();
    }
    // A time without its end would be a wrong one.
    let is_time = words.chars().next().is_none_or(|c| c.is_ascii_digit());
    let mut kept: String = words.to_string();
    while !kept.is_empty() && width(&kept) + width("…") > wide {
        kept.pop();
    }
    let enough = kept.chars().count() >= 6;
    if is_time || !enough { SharedString::default() } else { format!("{}…", kept.trim_end()).into() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chosen_book_stands_at_the_foot() {
        let parts = [(4, 30.), (7, 20.), (1, 10.)];
        let all = |foot| stacked(&parts, foot).collect::<Vec<f32>>();
        assert_eq!(all(None), [0., 30., 50.]);
        assert_eq!(all(Some(4)), [0., 30., 50.]);
        assert_eq!(all(Some(1)), [10., 40., 0.]);
        // A book that was not read then changes nothing.
        assert_eq!(all(Some(9)), [0., 30., 50.]);
    }

    #[test]
    fn of_many_months_every_january_has_its_name() {
        assert_eq!([0.3, 1., 1.2, 2.1, 3.4, 6.5, 13.].map(|widest| apart(widest, true)), [1, 1, 2, 3, 6, 12, 24]);
        assert_eq!([0.3, 1.2, 4.5].map(|widest| apart(widest, false)), [1, 2, 5]);
    }

    #[test]
    fn columns_fill_the_width() {
        for count in [7, 12, 24, 31, 60] {
            let (step, own) = slot(count, 618.);
            assert!((step * (count - 1) as f32 + own - 618.).abs() < 0.01, "{count}");
        }
        assert!((slot(31, 618.).1 - 17.03).abs() < 0.01);
    }
}
