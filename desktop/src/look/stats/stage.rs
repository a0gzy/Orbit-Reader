//! The way from one period to the next. A shorter one lies in a column of a longer one, so the eye goes in or out; neighbours
//! stand beside each other, so it goes sideways.
use super::scene::{self, Scene};
use crate::ui::prelude::*;
use std::{rc::Rc, time::Duration};

/// Between the chart of a period and that of its neighbour while they go by, as a share of the width.
const BETWEEN: f32 = 0.06;
/// How far it gives where nothing lies.
const KNOCK: f32 = 0.025;

/// The charts that can be seen now.
pub struct Stage {
    /// Neighbours in time with their places, the one that stays among them, and where the eye is.
    row: Vec<(i32, Rc<Scene>)>,
    now: i32,
    eye: Glide,
    zoom: Option<Zoom>,
}

struct Zoom {
    outer: Rc<Scene>,
    inner: Rc<Scene>,
    /// The part of the outer one that the inner one takes.
    place: (f32, f32),
    /// 0 outside, 1 inside.
    share: Ease,
}

/// A chart in one frame: its left and its right edge as shares of the width, and how much of it is seen.
pub struct Seen {
    pub scene: Rc<Scene>,
    pub edges: (f32, f32),
    pub alpha: f32,
}

impl Stage {
    pub fn new(scene: Scene) -> Self {
        Self { row: vec![(0, Rc::new(scene))], now: 0, eye: Glide::new(0., 13.).grain(0.0008), zoom: None }
    }

    /// The chart that stays.
    pub fn scene(&self) -> &Rc<Scene> {
        // `row` always holds it.
        self.row.iter().find(|(place, _)| *place == self.now).map_or(&self.row[0].1, |(_, scene)| scene)
    }

    /// Goes to another period, or shows the same one with new numbers.
    pub fn show(&mut self, scene: Scene) {
        let (before, scene) = (self.scene().clone(), Rc::new(scene));
        let (old, new) = (before.period, scene.period);
        if old == new {
            let now = self.now;
            self.row.iter_mut().filter(|(place, _)| *place == now).for_each(|(_, kept)| *kept = scene.clone());
            if let Some(zoom) = &mut self.zoom {
                let side = if zoom.outer.period == new { &mut zoom.outer } else { &mut zoom.inner };
                *side = scene;
            }
            return;
        }
        if old.span == new.span {
            self.zoom = None;
            self.now += if new.date > old.date { 1 } else { -1 };
            self.row.retain(|(place, _)| *place != self.now);
            self.row.push((self.now, scene));
            self.eye.to(self.now as f32);
            return;
        }
        let inward = (new.span as u8) < old.span as u8;
        let (outer, inner) = if inward { (before, scene.clone()) } else { (scene.clone(), before) };
        // The way back while the way there still goes on: it turns round where it is.
        let turned = self.zoom.take().filter(|zoom| zoom.outer.period == outer.period && zoom.inner.period == inner.period);
        let mut share = turned
            .map_or_else(|| Ease::new(if inward { 0. } else { 1. }).time(Duration::from_millis(280)).curve(curve::both), |zoom| zoom.share);
        share.to(if inward { 1. } else { 0. });
        // A period far away has no place in this chart: then it comes out of the middle.
        let place = outer.place_of(&inner).filter(|place| place.0 > -0.3 && place.1 < 1.3).unwrap_or((0.3, 0.7));
        self.zoom = Some(Zoom { outer, inner, place, share });
        self.row = vec![(0, scene)];
        self.now = 0;
        self.eye.set(0.);
    }

    /// Nothing lies on that side: it gives a little and comes back.
    pub fn knock(&mut self, by: i32) {
        let now = self.now as f32;
        if self.zoom.is_none() && self.row.len() == 1 {
            self.eye.set(now + by as f32 * KNOCK);
            self.eye.to(now);
        }
    }

    /// Whether the eye is on its way in or out: a second click of the same hand means nothing then.
    pub fn is_zooming(&self) -> bool {
        self.zoom.is_some()
    }

    pub fn seen(&self) -> Vec<Seen> {
        if let Some(Zoom { outer, inner, place, share }) = &self.zoom {
            let (left, right) = scene::camera(*place, share.at);
            let at = |x: f32| (x - left) / (right - left);
            return vec![
                Seen { scene: outer.clone(), edges: (at(0.), at(1.)), alpha: 1. - share.at },
                Seen { scene: inner.clone(), edges: (at(place.0), at(place.1)), alpha: share.at },
            ];
        }
        let side = |(place, scene): &(i32, Rc<Scene>)| {
            let left = (*place as f32 - self.eye.at) * (1. + BETWEEN);
            (left.abs() < 1.).then(|| Seen { scene: scene.clone(), edges: (left, left + 1.), alpha: 1. })
        };
        self.row.iter().filter_map(side).collect()
    }
}

impl Moves for Stage {
    fn step(&mut self) -> bool {
        let zooms = self.zoom.as_mut().is_some_and(|zoom| zoom.share.step());
        if !zooms {
            self.zoom = None;
        }
        let glides = self.eye.step();
        if !glides && self.row.len() > 1 {
            let now = self.now;
            self.row.retain(|(place, _)| *place == now);
        }
        zooms || glides
    }
}
