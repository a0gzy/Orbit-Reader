//! Two small charts in one hue, whose pieces move to their new sizes: the row of columns under the large chart, and the bar of
//! the devices.
use super::{
    brush::{Brush, small},
    chart, scene,
};
use crate::{look::Night, model::Device, ui::prelude::*};
use std::time::Duration;

const TIME: Duration = Duration::from_millis(260);

/// What a row is made of.
#[derive(Default)]
pub struct Content {
    /// Seconds of every column, and those of the chosen book in them.
    pub all: Vec<f64>,
    pub own: Option<Vec<f64>>,
    /// Names under some of the columns.
    pub names: Vec<Option<SharedString>>,
    /// The column that is stronger than the others: the hour with the most reading, the day that is shown.
    pub lit: Option<usize>,
    /// The columns after so many are still to come.
    pub passed: usize,
}

/// A row of columns: hours of a day, days of a month.
pub struct Row {
    /// Heights from 0 to 1: of all books, of the chosen one.
    columns: Vec<(Ease, Ease)>,
    /// How far the others have gone dark.
    alone: Ease,
    content: Content,
}

impl Row {
    pub fn new() -> Self {
        Self { columns: Vec::new(), alone: Ease::new(0.).time(TIME), content: Content::default() }
    }

    pub fn show(&mut self, content: Content, at_once: bool) {
        let most = content.all.iter().copied().fold(60., f64::max);
        let same = self.columns.len() == content.all.len() && !at_once;
        if !same {
            self.columns = content.all.iter().map(|_| (Ease::new(0.).time(TIME), Ease::new(0.).time(TIME))).collect();
        }
        for (i, (all, own)) in self.columns.iter_mut().enumerate() {
            let share = |list: &[f64]| (list.get(i).copied().unwrap_or(0.) / most) as f32;
            let (whole, part) = (share(&content.all), content.own.as_ref().map_or(0., |own| share(own)));
            // Hours do not become days: another row stands there at once.
            if same {
                all.to(whole)
            } else {
                all.set(whole)
            }
            if same { own.to(part) } else { own.set(part) }
        }
        self.alone.to(if content.own.is_some() { 1. } else { 0. });
        self.content = content;
    }

    pub fn moving(&mut self) -> impl Iterator<Item = &mut dyn Moves> {
        let columns = self.columns.iter_mut().flat_map(|(all, own)| [all as &mut dyn Moves, own as &mut dyn Moves]);
        columns.chain([&mut self.alone as &mut dyn Moves])
    }

    pub fn len(&self) -> usize {
        self.columns.len()
    }

    pub fn passed(&self) -> usize {
        self.content.passed
    }

    /// Where the upper edge of a column comes to rest, as a share of the height.
    pub fn top(&self, i: usize) -> f32 {
        self.columns.get(i).map_or(0., |column| column.0.target())
    }

    /// Everything a frame needs, to be painted later.
    pub fn picture(&self, c: Night, under: Option<usize>, wide: f32, high: f32) -> impl FnOnce(&mut Brush) + use<> {
        let columns: Vec<(f32, f32)> = self.columns.iter().map(|(all, own)| (all.at, own.at)).collect();
        let (alone, lit, passed) = (self.alone.at, self.content.lit, self.content.passed);
        let names = self.content.names.clone();
        move |brush| {
            let (step, own_wide) = chart::slot(columns.len(), wide);
            for (i, (all, own)) in columns.into_iter().enumerate() {
                let (x, strong) = (i as f32 * step, lit == Some(i));
                let ground = match strong {
                    _ if i >= passed => c.empty(),
                    true => c.bar[2],
                    false => c.act,
                };
                let ground = if i < passed { ground.mix(c.room, 0.6 * alone) } else { ground };
                let ground = if under == Some(i) { ground.mix(c.text, 0.35) } else { ground };
                let tall = (all * high).max(2.);
                brush.rect([x, high - tall, own_wide, tall], ground);
                brush.rect([x, high - own * high, own_wide, own * high], if under == Some(i) { c.lamp } else { c.open });
                if let Some(name) = names.get(i).and_then(Option::as_ref) {
                    brush.words(name, x, high + 4., TextAlign::Left, small(600., 14., 18.), if strong { c.text } else { c.quiet });
                }
            }
        }
    }
}

/// The bar of the devices: every one as long as its share of the time.
pub struct Lengths {
    wide: [Ease; 4],
}

/// Room between two pieces, and the least that a number and a name need.
pub const GAP: f32 = 2.;
const LEAST: f32 = 72.;

impl Lengths {
    pub fn new() -> Self {
        Self { wide: std::array::from_fn(|_| Ease::new(0.).time(TIME)) }
    }

    /// Shares the width out by the seconds on every device; what was not read on has no piece.
    pub fn show(&mut self, seconds: [f32; 4], wide: f32, at_once: bool) {
        let weights: Vec<f32> = seconds.into_iter().filter(|seconds| *seconds >= 1.).collect();
        let mut lengths = scene::share_out(&weights, wide - GAP * weights.len().saturating_sub(1) as f32, LEAST, f32::MAX).into_iter();
        for (seconds, ease) in seconds.into_iter().zip(&mut self.wide) {
            let length = if seconds >= 1. { lengths.next().unwrap_or(0.) } else { 0. };
            if at_once { ease.set(length) } else { ease.to(length) }
        }
    }

    pub fn moving(&mut self) -> impl Iterator<Item = &mut dyn Moves> {
        self.wide.iter_mut().map(|wide| wide as &mut dyn Moves)
    }

    pub fn of(&self, device: Device) -> f32 {
        self.wide[device as usize].at
    }

    /// Left edge and length of a piece where it comes to rest.
    pub fn place(&self, device: Device) -> (f32, f32) {
        let before = self.wide[..device as usize].iter().map(Ease::target).filter(|wide| *wide > 0.);
        (before.map(|wide| wide + GAP).sum(), self.wide[device as usize].target())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_moves_only_to_its_like() {
        let row = |all: &[f64], own: Option<&[f64]>| Content { all: all.into(), own: own.map(Into::into), passed: 3, ..Content::default() };
        let mut hours = Row::new();
        hours.show(row(&[60., 120., 240.], None), true);
        assert_eq!((hours.top(0), hours.top(2), hours.columns[2].0.at), (0.25, 1., 1.));
        hours.show(row(&[240., 120., 0.], Some(&[120., 0., 0.])), false);
        // On its way, with the part of the chosen book under it.
        assert_eq!((hours.top(0), hours.columns[0].0.at, hours.columns[0].1.target(), hours.alone.target()), (1., 0.25, 0.5, 1.));
        hours.show(row(&[600.; 4], None), false);
        assert_eq!((hours.len(), hours.columns[3].0.at, hours.alone.target()), (4, 1., 0.));
        // Nothing read at all: no division by nothing.
        hours.show(row(&[0.; 4], None), true);
        assert_eq!(hours.top(1), 0.);
    }

    #[test]
    fn devices_stand_beside_each_other() {
        let mut lengths = Lengths::new();
        lengths.show([600., 0., 0., 1200.], 302., false);
        assert_eq!((lengths.place(Device::Phone), lengths.place(Device::Computer)), ((0., 100.), (102., 200.)));
        assert_eq!((lengths.of(Device::Phone), lengths.place(Device::Tablet).1), (0., 0.));
        // One alone has everything, and without reading there is nothing.
        lengths.show([0., 60., 0., 0.], 302., true);
        assert_eq!((lengths.of(Device::Tablet), lengths.of(Device::Computer)), (302., 0.));
        lengths.show([0.; 4], 302., true);
        assert_eq!(lengths.of(Device::Tablet), 0.);
    }
}
