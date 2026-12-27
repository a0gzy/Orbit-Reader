//! The horizon as it is seen: the glow of the lamp, the ground, the chapters with their numbers and flags, the lamp itself, and the words
//! around it.
use super::{
    arc::{Aim, BACK, What},
    elsewhere::on_device,
    horizon::{Horizon, ROLL, STANDS, room_for, soft},
    *,
};

const LAMP: f32 = 6.5;
/// The percent under the lamp: its size, and the middle of its line under the horizon.
const PERCENT: f32 = 23.;
const UNDER: f32 = 17.;

/// The lamp on a chapter that it stands on.
pub fn standing(share: f32, at: (f32, f32)) -> Lamp {
    Lamp { share: Some(share), at, r: LAMP, air: [(12.5, 0.24), (20., 0.)], told: None }
}

impl Reading {
    /// The light in the air around the lamp, behind the ground: like a moon that comes up there.
    pub fn arc_glow(&self, scene: &Scene) -> Div {
        let (x, y) = scene.at(scene.s, scene.high + 5.);
        halo((x, y), 34., 170., self.paper.at.glow.opacity(0.8 * self.calm.arc_seen() * self.passage.landed()))
    }

    /// The ground with the line of the horizon.
    pub fn arc_ground(&self, line: Horizon, cx: &App) -> Drawing {
        // On the way from another screen it is the land of that one, which becomes this one.
        let line = if self.passage.is_moving() { line.on(self.passage.ground()) } else { line };
        let mut land = Drawing::new();
        land.fill(&line.ground(room().h + 4.), down(self.paper.at.land[0], self.paper.at.land[1]));
        if !self.passage.has(Along::Skyline, cx) {
            self.edge().draw(&line.bow(), &mut land);
        }
        land
    }

    /// The line of the horizon.
    pub fn edge(&self) -> Skyline {
        Skyline::even(self.paper.at.line.opacity(0.32 * self.calm.arc_seen()))
    }

    /// The chapters with their colours: the parts of a book take turns, or its tens.
    pub fn band(&self, scene: &Scene) -> Band {
        let book = &scene.book;
        let parts = book.rows.last().is_some_and(|row| row.part > 0);
        let ten = |n: usize| book.rows[n].heading.number.map_or(n, |number| number as usize) / 10;
        let tone = |n: usize| if parts { book.rows[n].part + 1 } else { ten(n) } % 2;
        let tones = (0..book.rows.len()).map(tone).collect();
        Band { line: scene.line, book: scene.book.clone(), tones, share: scene.share, paper: self.paper.at }
    }

    /// The chapters.
    pub fn arc_blocks(&self, scene: &Scene, band: &Band) -> impl IntoElement + use<> {
        let (paper, book, power) = (self.paper.at, &scene.book, self.arc.power.at);
        let (chapter, _) = book.spot(scene.share);
        let under = scene.aim.and_then(|aim| if let What::Chapter(n) = aim.what { Some(n) } else { None });
        let lit = under.map(|n| {
            let tone = band.tones.get(n).copied().unwrap_or(0);
            let (ground, light) = if n < chapter { (paper.read[1], paper.under[0]) } else { (paper.rest[tone], paper.under[1]) };
            (n, ground.mix(light, power))
        });
        band.show(scene.bend, (paper.lamp, paper.line), lit, self.calm.arc_seen() * self.passage.rides())
    }

    /// The lamp with its number, as this screen has them.
    pub fn own_lamp(&self, scene: &Scene) -> Lamp {
        let (at, under) = (scene.at(scene.s, scene.high + OVER), scene.at(scene.s, 0.));
        let beside = (under.0 - at.0, under.1 + UNDER - at.1);
        let told = Told { beside, size: PERCENT };
        Lamp { told: Some(told), ..standing(scene.share, at) }
    }

    /// What stands on the chapters: the flags, the ring and the lamp.
    pub fn arc_drawing(&self, scene: &Scene, cx: &App) -> Drawing {
        let (paper, reader, book, seen) = (self.paper.at, self.kit.reader.read(cx), &scene.book, self.calm.arc_seen());
        let mut arc = Drawing::new();
        let meant = self.arc.meant(scene).map(|mark| mark.place);
        for flag in &self.arc.flags {
            let ((s, high), aimed) = (flag.stand(book), meant == Some(flag.place));
            let (x, y) = scene.at(s, high + 14. * (1. - flag.grown.at) + if aimed { 2. } else { 0. });
            let colour = if aimed { paper.lamp } else { paper.hush }.opacity(flag.grown.at * seen);
            arc.fill(&format!("M{} {}H{}V{}L{x} {}L{} {}Z", x - 3.6, y - 12., x + 3.6, y - 0.5, y - 4., x - 3.6, y - 0.5), colour);
        }
        // The place he came from stays as a ring, while the lamp is pulled and after a jump: a lamp that is out.
        let left = self.arc.is_held().then(|| reader.left().share).or(reader.back().map(|back| back.share));
        if let Some(s) = left.map(|share| book.s(share)) {
            let (x, y) = scene.at(s, book.high_at(s, ROLL) + 4.6);
            arc.dot((x, y), 4.6, paper.sky[1].opacity(seen)).line(&circle(x, y, 4.6), 1.6, paper.text.opacity(seen));
        }
        // Another device is there: a small light that waits for an answer.
        if let Some(there) = self.news.there() {
            let (s, seen) = (book.s(there.share), seen * self.news.seen.at);
            let place = scene.at(s, book.high_at(s, ROLL) + 4.6);
            let air = if matches!(scene.aim, Some(Aim { what: What::There, .. })) { 11. } else { 8.5 };
            arc.dot(place, air, paper.lamp.opacity(0.26 * seen)).dot(place, 3.8, paper.title.opacity(seen));
        }
        // On its way from another screen it is drawn over both of them.
        if self.passage.has(Along::Lamp, cx) {
            return arc;
        }
        // It answers the mouse before it is taken.
        let near = matches!(scene.aim, Some(Aim { what: What::Here, .. }));
        let (air, light) = if self.arc.is_held() {
            (16., 0.3)
        } else if near {
            (15., 0.34)
        } else {
            (12.5, 0.24)
        };
        let place = scene.at(scene.s, scene.high + OVER);
        arc.dot(place, air, paper.lamp.opacity(light * seen)).dot(place, LAMP, paper.lamp.opacity(seen));
        arc
    }

    /// Found words glow over the chapters; many beside each other are one spark. There may be hundreds, so they are small quads: each
    /// path would cost as much as a line of text.
    pub fn sparks(&self, scene: &Scene, cx: &App) -> Option<impl IntoElement + use<>> {
        const SPARK: f32 = 3.4;
        let (found, seen) = (self.kit.reader.read(cx).found(), self.calm.arc_seen());
        if found.is_empty() || seen <= 0. {
            return None;
        }
        let mut last = f32::NEG_INFINITY;
        let place = |hit: &Hit| {
            let s = scene.book.s(hit.share);
            (s - last >= 6.).then(|| {
                last = s;
                scene.at(s, scene.book.highs[scene.book.spot(hit.share).0] + 5.)
            })
        };
        let places: Vec<(f32, f32)> = found.iter().filter_map(place).collect();
        let colour = self.paper.at.title.opacity(seen);
        let paint = move |bounds: Bounds<Pixels>, _: (), window: &mut Window, _: &mut App| {
            // Whole pixels, or some would come out larger than others.
            let side = window.pixel_snap(px(SPARK));
            for (x, y) in places {
                let corner = window.pixel_snap_point(bounds.origin + point(px(x) - side / 2., px(y) - side / 2.));
                let spark = gpui::fill(Bounds::new(corner, size(side, side)), colour);
                window.paint_quad(spark.corner_radii(side / 2.));
            }
        };
        Some(canvas(|_, _, _| (), paint).absolute().top_0().left_0().size_full())
    }

    /// Numbers in the chapters that are high and wide enough for them; under the line the round ones, as on a ruler.
    fn numbers(&self, scene: &Scene, window: &Window) -> Vec<Div> {
        let (paper, book) = (self.paper.at, &scene.book);
        let (seen, (chapter, _)) = (self.calm.arc_seen(), book.spot(scene.share));
        // On whole pixels, or they would tremble while their chapters move.
        let whole = |v: f32| design(window.pixel_snap(px(v)));
        let mut out = Vec::new();
        for (n, row) in book.rows.iter().enumerate() {
            let ((from, to), high, stands) = (book.piece(n), book.highs[n], self.arc.now.weight(n));
            let Some(number) = row.heading.number.filter(|_| high > 14.) else { continue };
            let sizes: &[f32] = if stands > 0.5 { &[27., 24., 20., 17., 14.] } else { &[18., 16., 14.5, 13.] };
            let Some(size) = sizes.iter().copied().find(|&size| room_for(number, size) <= to - from) else { continue };
            let share = soft(high, size * 0.7 + 2., size * 0.7 + 7.) * seen;
            if share <= 0.02 {
                continue;
            }
            let pointed = scene.aim.is_some_and(|aim| aim.what == What::Chapter(n)) && n < chapter;
            let colour = paper.numbers[if n <= chapter { 0 } else { 1 }];
            let colour = if pointed { colour.mix(paper.numbers[2], self.arc.power.at) } else { colour };
            let (x, y) = scene.at((from + to) / 2., high / 2.);
            let place = at(whole(x - 30.), whole(y - size / 2.)).w(px(60.)).flex().justify_center().opacity(share);
            out.push(place.text_color(colour).child(figure(size, size, number.to_string())));
        }
        let step = [10, 50, 100, 500].into_iter().find(|&step| scene.line.w / book.rows.len() as f32 * step as f32 >= 90.).unwrap_or(1000);
        for (n, row) in book.rows.iter().enumerate() {
            let Some(number) = row.heading.number.filter(|number| number.is_multiple_of(step)) else { continue };
            let (from, to) = book.piece(n);
            let s = (from + to) / 2.;
            // The percent and the way back have their places already.
            let free = |place: f32, far: f32| soft((place - s).abs(), far, far + 14.);
            let share = free(scene.s, 34.) * scene.back.map_or(1., |back| free(back, BACK - 40.));
            let (x, y) = scene.at(s, 0.);
            let share = share * self.news.leaves(x);
            let words = say(600., 12., 14., number.to_string()).text_color(paper.quiet);
            out.push(at(whole(x - 20.), whole(y + 5.)).w(px(40.)).text_center().opacity(0.8 * share * seen).child(words));
        }
        out
    }

    /// Percent under the lamp, numbers of the chapters, the way back, and what lies under the mouse.
    pub fn arc_words(&self, scene: &Scene, window: &Window, cx: &App) -> Vec<AnyElement> {
        let (paper, w, seen) = (self.paper.at, room().w, self.calm.arc_seen());
        if seen <= 0. {
            return Vec::new();
        }
        let (x, y) = scene.at(scene.s, 0.);
        let whole = |v: f32| design(window.pixel_snap(px(v)));
        let words = figure(PERCENT, 24., numbers::percent(scene.share * 100.)).text_color(paper.lamp);
        let words = (!self.passage.has(Along::Told, cx)).then_some(words);
        let words =
            words.map(|words| at(whole(x - 50.), whole(y + UNDER - 12.)).w(px(100.)).flex().justify_center().opacity(seen).child(words));
        let mut out: Vec<AnyElement> = words.into_iter().map(IntoElement::into_any_element).collect();
        out.extend(self.numbers(scene, window).into_iter().map(IntoElement::into_any_element));
        out.extend(self.way_back(scene, cx).map(IntoElement::into_any_element));
        if let Some(aim) = self.arc.said.filter(|_| self.arc.label.at > 0.) {
            const WIDE: f32 = 460.;
            // Over the numbers of the pages, not through them.
            let y = scene.at(aim.s, 0.).1 - STANDS - 34.;
            let left = (self.arc.tag.at - WIDE / 2.).clamp(24., w - WIDE - 24.);
            let label = at(whole(left), whole(y - 100. + 5. * (1. - self.arc.label.at))).w(px(WIDE)).h(px(100.));
            let label = label.flex().items_end().justify_center().child(self.label(aim, cx));
            out.push(label.opacity(self.arc.label.at * seen).into_any_element());
        }
        out
    }

    /// Number, name and place of what is meant.
    fn label(&self, aim: Aim, cx: &App) -> Div {
        let (paper, reader) = (self.paper.at, self.kit.reader.read(cx));
        let mark = if let What::Mark(n) = aim.what { self.arc.marks.get(n) } else { None };
        let rows = reader.sections();
        let row = if let What::Chapter(n) = aim.what { rows.get(n) } else { None };
        let peek = match aim.what {
            What::Chapter(_) => row.map_or_else(|| reader.peek(aim.share), |row| reader.at(row.place)),
            What::Here => reader.at(reader.left().place),
            What::There => self.news.there().map_or_else(|| reader.peek(aim.share), |there| reader.at(there.place)),
            _ => mark.map_or_else(|| reader.peek(aim.share), |mark| reader.at(mark.place)),
        };
        let first = match aim.what {
            What::Here => t("reader.here"),
            What::Back => t("reader.was.here"),
            What::There => self.news.there().map(|there| on_device(there.from)).unwrap_or_default(),
            What::Chapter(_) if prefs(cx).reading.time_left => row.filter(|row| row.words > 0).map(|row| numbers::span(row.minutes)).unwrap_or_default(),
            _ => SharedString::default(),
        };
        let place = listed(&fill("ui.page", &[("n", &numbers::grouped(peek.page as u64))]), &numbers::percent(peek.share * 100.));
        let place = if first.is_empty() { place } else { listed(&first, &place) };
        let name = mark.map_or(peek.heading.name.clone(), |mark| mark.words.clone());
        let number = peek.heading.number.map(|number| figure(38., 40., number.to_string()).flex_none().text_color(paper.name2));
        let words = div()
            .min_w_0()
            .when(!name.is_empty(), |words| words.child(title(18., 23., name).truncate().text_color(paper.title)))
            .child(say(500., 14., 18., sentence(&place)).truncate().text_color(paper.quiet));
        // A small shadow: the lamp and the numbers right below keep their light.
        sheet(&paper)
            .shadow(vec![shadow(3., 14., 0.3)])
            .max_w_full()
            .px(px(16.))
            .py(px(9.))
            .flex()
            .items_center()
            .gap(px(13.))
            .children(number)
            .child(words)
    }

    /// The way back after a jump stands under the ring at the old place. It goes by itself when somebody reads on.
    fn way_back(&self, scene: &Scene, cx: &App) -> Option<Div> {
        // The line about another device has the same place, and its own way back.
        let (s, back) = scene.back.zip(self.kit.reader.read(cx).back()).filter(|_| !self.news.is_open())?;
        const WIDE: f32 = 230.;
        let paper = self.paper.at;
        let (x, y) = scene.at(s, 0.);
        let x = x.clamp(WIDE / 2. + 24., room().w - WIDE / 2. - 24.);
        // An open list would cut its words.
        if self.is_under_list(x, WIDE / 2.) {
            return None;
        }
        let go = self.kit.reader.clone();
        // From one page to another of the same percent the number of the page says more.
        let (percent, now) = (numbers::percent(back.share * 100.), numbers::percent(self.arc.lamp.target() * 100.));
        let words = if percent == now {
            fill("reader.return.page", &[("n", &back.page.to_string())])
        } else {
            fill("ui.return", &[("percent", &percent)])
        };
        let button = paper
            .press("back")
            .h(px(26.))
            .px(px(11.))
            .gap(px(6.))
            .rounded(px(13.))
            .occlude()
            .text_color(paper.text)
            .child(glyph(RETURN, 17.))
            .child(say(600., 14., 18., words).whitespace_nowrap())
            .on_click(move |_, _, cx| go.update(cx, |reader, cx| reader.go_back(cx)));
        Some(at(x - WIDE / 2., y + 4.).w(px(WIDE)).flex().justify_center().opacity(self.calm.arc_seen()).child(button))
    }
}
