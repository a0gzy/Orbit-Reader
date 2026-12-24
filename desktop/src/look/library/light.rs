//! The light of the open book: in the air around it, as a wide beam over the sky to its own name, as another one that falls into the
//! place it left on the shelf, on the ground under it; and how all of it comes up at the first moment.
use super::*;

impl Library {
    /// The light that falls from the open book into the place it left: the middle of that place in the window, and how strong it is.
    pub(super) fn beam(&self) -> (f32, f32) {
        let open = self.row.slots.iter().find(|slot| slot.key.0 == self.shelf.chosen() && slot.at.is_some());
        let place = open.map(|slot| MARGIN + self.row.now(slot).x - self.scroll.at() + EMPTY / 2.);
        let place = place.unwrap_or(self.beam_from).clamp(-200., room().w + 200.);
        (self.beam_from.mix(place, self.beam_way.at), self.beam_light.at * self.dawned(0.5, 1.))
    }

    /// The book that a hand brings to the lamp, from the shelf or along the orbit, and how near it is.
    pub(super) fn brought(&self) -> Option<(usize, f32)> {
        if let Some(carried) = &self.carried {
            return Some((carried.key.0, self.in_hand(carried).1 * 0.8));
        }
        let to = self.planets.coming().filter(|_| self.planets.is_held() || self.planets.is_back())?;
        Some((to, self.planets.share()))
    }

    /// How far the first moment is for something that comes between these shares of it, 0 to 1.
    pub(super) fn dawned(&self, from: f32, to: f32) -> f32 {
        curve::both(((self.dawn.at - from) / (to - from)).clamp(0., 1.))
    }

    /// The same for what stands at a place of the ground: from under the lamp the books come up one after the other to both sides.
    pub(super) fn risen(&self, x: f32) -> f32 {
        let far = ((x - Sky::of(room()).x) / room().w).abs().min(0.6);
        curve::out(((self.dawn.at - 0.2 - 0.55 * far) / 0.45).clamp(0., 1.))
    }

    /// The lamp catches: when a book takes its place in the sky its light swells and comes to rest. 0 to 1 and back.
    pub(super) fn flare(&self) -> f32 {
        (std::f32::consts::PI * ((self.beam_way.at - 0.6) / 0.4).clamp(0., 1.)).sin().max(self.passage.flare())
    }

    /// The light of the open book in the air around it, and the beam that falls to its place on the ground. While the books change
    /// places the light is weaker: the lamp is in the air.
    pub(super) fn shine(&self, sky: &Sky, c: &Night) -> [Div; 2] {
        let strength = self.strength();
        let far = halo((sky.x, sky.y), sky.r, 900., c.glow.opacity(0.7 * strength));
        let near = halo((sky.x, sky.y), sky.r, 170., c.glow.opacity(0.5 * strength));
        [far, near]
    }

    fn strength(&self) -> f32 {
        let air = if self.flights.is_empty() { 0. } else { (std::f32::consts::PI * self.beam_way.at).sin() };
        (1. - 0.4 * air + 0.55 * self.flare()) * self.dawned(0., 0.6)
    }

    /// The light on the ground under the lamp, where the land begins.
    pub(super) fn ground_light(&self, sky: &Sky, horizon: &Horizon, c: &Night) -> Div {
        let (y, light) = (horizon.y(sky.x), c.glow.opacity(0.42 * self.strength()));
        halo((sky.x, y + 4.), 40., 420., light)
    }

    /// The beam over the sky: from the lamp to the name of the book and out of the window. It opens with the first light, and narrows for a
    /// moment while the books change places.
    pub(super) fn beam_of_name(&self, sky: &Sky, c: &Night) -> Rc<Drawing> {
        let open = (0.35 + 0.65 * self.dawned(0.1, 0.8)) * (1. - 0.25 * (1. - self.strength()).clamp(0., 1.));
        self.kept.name.get((*sky, open, self.strength(), *c), over_the_sky)
    }

    /// A book in the hand carries its own light: while the lamp of the window goes down it shines around the cover, also on the dark disc,
    /// and it goes over into the disc when the book is there. Between the disc and the covers.
    pub(super) fn lantern(&self, sky: &Sky) -> Option<Div> {
        let (book, share) = self.brought()?;
        let strength = curve::both((share / 0.5).min(1.)) * (1. - ((share - 0.62) / 0.38).clamp(0., 1.));
        let place = match &self.carried {
            Some(carried) => Some(self.in_hand(carried).0).map(|seat| (seat.x, seat.y, seat.h)),
            None => self.planets.shown(sky).into_iter().find(|shown| shown.book == book).map(|shown| (shown.x, shown.y, 170.)),
        };
        let (x, y, h) = place.filter(|_| strength > 0.01)?;
        let own = night(book);
        let light = own.glow.mix(own.rim, 0.5 * (1. - own.day));
        let shine = |r: f32, far: f32, share: f32| halo((x, y), h * r, far, light.opacity(share * strength));
        Some(div().child(shine(0.75, 520., 0.75)).child(shine(0.62, 170., 0.7)))
    }

    /// The beam between two heights of the window, in the sky or on the ground (`part`). Under the horizon it begins where the ground does.
    pub(super) fn ray(&self, part: usize, sky: &Sky, heights: (f32, f32), edge: Option<Horizon>, c: &Night) -> Rc<Drawing> {
        self.kept.rays[part].get((*sky, self.beam(), heights, edge, *c), ray)
    }
}

/// Two planes of light to the left edge of the window, the narrow one brighter. Their edges meet in the lamp, and far from it they fade.
fn over_the_sky((sky, open, strength, c): &(Sky, f32, f32, Night)) -> Drawing {
    // Over and under the line through the lamp, at the edge of the window, the light at the lamp and there.
    let planes = [(262., 216., c.beam, (0.8, 0.3)), (176., 88., c.core, (0.5, 0.2))];
    let mut out = Drawing::new();
    if *strength <= 0. {
        return out;
    }
    let scale = sky.x / 774. * open;
    for (above, below, colour, (near, far)) in planes {
        let path = format!("M{} {}L0 {}V{}Z", sky.x, sky.y, sky.y - above * scale, sky.y + below * scale);
        let light = |light: f32| colour.opacity((light * strength).min(1.));
        out.fill(&path, linear_gradient(90., linear_color_stop(light(far), 0.), linear_color_stop(light(near), 1.)));
    }
    out
}

/// A wide plane of light and a brighter one in it, whose edges meet in the lamp. They fade towards the ground.
fn ray((sky, (middle, strength), (top, low), edge, c): &Ray) -> Drawing {
    const HALVES: [(f32, f32); 2] = [(130., 0.36), (62., 0.3)];
    let ends = floor() - sky.y;
    let mut out = Drawing::new();
    if *strength <= 0. {
        return out;
    }
    for (half, light) in HALVES {
        let at = |side: f32, y: f32| sky.x + (middle + side * half - sky.x) * (y - sky.y) / ends;
        let alpha = |y: f32| light * (1. - ((y - sky.y) / ends).clamp(0., 1.)) * strength;
        let meets = |side: f32| edge.map_or(*top, |horizon| (0..4).fold(*top, |y, _| horizon.y(at(side, y))));
        let (a, b) = (meets(-1.), meets(1.));
        let path = format!("M{} {a}L{} {b}L{} {low}H{}Z", at(-1., a), at(1., b), at(1., *low), at(-1., *low));
        out.fill(&path, down(c.glow.opacity(alpha(a.min(b))), c.glow.opacity(alpha(*low))));
    }
    out
}
