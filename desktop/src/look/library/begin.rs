//! The beginning. On an empty shelf the orbit asks for the first book, and on the outer one stand the two other ways: a cloud, and a
//! shelf to look at. Whoever had the old program sees its library come over; the first book of it takes the place in the sky.
use super::*;
use crate::{prefs::prefs, start};
use planets::rest;

/// The other two ways: what is pressed, its sign, its words.
#[derive(Clone, Copy, PartialEq)]
enum Way {
    Cloud,
    Example,
}

/// Outlines of books that are not there yet: width and height.
const OUTLINES: [(f32, f32); 7] = [(58., 214.), (72., 236.), (54., 222.), (66., 250.), (80., 230.), (58., 244.), (70., 212.)];

/// What the way to the clouds is called, and what it leads to. `root`: the folder in Dropbox.
fn to_clouds(signed_in: &[Kind], offered: &[Kind], root: &str) -> (SharedString, SharedString) {
    let is_in = |cloud: Kind| names::fill_of(cloud, "cloud.journal.in", &[]);
    match (signed_in, offered) {
        ([], [only]) => (names::fill_of(*only, "sync.connect", &[]), t("library.begin.dropbox.how")),
        ([], _) => (t("library.begin.cloud"), t("library.begin.cloud.how")),
        // Nobody has a book there yet: this says where they come from.
        ([Kind::Dropbox], _) => {
            let folder = root.trim_matches('/').replace('/', " \u{203a} ");
            (is_in(Kind::Dropbox), fill("library.begin.dropbox.in.how", &[("folder", &folder)]))
        }
        ([Kind::Drive], _) => (is_in(Kind::Drive), t("library.begin.drive.in.how")),
        _ => (t("library.begin.both.in"), t("library.begin.both.in.how")),
    }
}

impl Library {
    pub(super) fn beginning(&self, sky: &Sky, c: &Night, cx: &mut Context<Self>) -> Div {
        let model = self.kit.model.read(cx);
        let (moving, adding, trouble) = (model.moving_in(), model.adding() > 0, model.trouble());
        let making = model.makes_example();
        let folder = model.folder().to_owned();
        let (name, about) = match &trouble {
            _ if moving.is_some() => ("library.moving", t("library.moving.how")),
            // The books are there, but nobody could read the list of them.
            Some(why) => ("library.broken", why.clone()),
            None if making => ("library.example.comes", t("library.example.comes.how")),
            None if adding => ("library.first.comes", t("library.first.comes.how")),
            None => ("library.first", t("library.first.how")),
        };
        let width = Self::hero_width();
        let steps = [(64., 66., 3), (54., 57., 4), (46., 49., 4)];
        let words = at(MARGIN, BAR)
            .w(px(width))
            .h(px(410. + drop() - BAR))
            .flex()
            .flex_col()
            .justify_center()
            .child(Face::Serif.fit(300., &t(name), width, &steps, cx).show(Face::Serif, 300.).text_color(c.title))
            .child(say(500., 17., 25., about).mt(px(22.)).text_color(c.quiet))
            .children(trouble.is_some().then(|| {
                let show = pill("folder", t("library.broken.folder"), c).on_click(move |_, _, cx| start::open_folder(&folder, cx));
                div().mt(px(18.)).flex().child(show)
            }));
        let all = div().absolute().size_full().child(words);
        if let Some((done, of)) = moving {
            // The arc grows with every book that has come over.
            let (home, dot) = (self.home.at / 100., self.dot.at / 100.);
            // Until they are counted nobody knows how many there are.
            let count = (of > 0).then(|| fill("library.moving.count", &[("done", &done.to_string()), ("all", &of.to_string())]));
            let words = count.is_some().then(|| say(600., 16., 22., t("library.moving.books")).mt(px(4.)).text_color(c.soft));
            return all.child(Rc::new(orbit::trail(sky, home, dot, 0., true, c)).show()).child(
                at(sky.x - sky.r, sky.y - 50.)
                    .w(px(2. * sky.r))
                    .flex()
                    .flex_col()
                    .items_center()
                    .children(count.map(|count| figure(84., 76., count).text_color(c.title)))
                    .children(words),
            );
        }
        if trouble.is_some() {
            return all;
        }
        let kit = self.kit.clone();
        let plus = lamp_button("first", 96., c)
            .w(px(96.))
            .child(sign_on(24., PLUS, 42., 2.))
            .when(adding, |plus| plus.opacity(0.45))
            .on_click(move |_, window, cx| kit.add(window, cx));
        all.child(at(sky.x - 48., sky.y - 48.).child(plus)).child(self.way(Way::Cloud, 0, sky, c, cx)).child(self.way(
            Way::Example,
            1,
            sky,
            c,
            cx,
        ))
    }

    /// One of the two on the outer orbit: a small disc with its sign, and words beside it.
    fn way(&self, way: Way, slot: usize, sky: &Sky, c: &Night, cx: &mut Context<Self>) -> Stateful<Div> {
        const R: f32 = 44.;
        let (id, sign, (name, about)) = match way {
            Way::Cloud => {
                let clouds = self.kit.cloud.read(cx);
                let signed_in: Vec<Kind> = clouds.offered().into_iter().filter(|cloud| clouds.account(*cloud) == Account::In).collect();
                let sign = if signed_in.is_empty() { CLOUD } else { SYNC };
                ("cloud-way", sign, to_clouds(&signed_in, &clouds.offered(), &prefs(cx).cloud.root))
            }
            Way::Example => ("example", SHELF, (t("library.begin.example"), t("library.begin.example.how"))),
        };
        let (x, y) = rest(slot, 2, sky);
        let (well, line, lit) = (c.well, c.line.opacity(0.45), c.title.opacity(0.8));
        let disc = div()
            .size(px(2. * R))
            .flex_none()
            .rounded(px(R))
            .bg(down(c.moon[0].mix(well, 0.35), c.moon[1]))
            .border_1()
            .border_color(line)
            .group_hover(id, move |s| s.border_color(lit))
            .flex()
            .items_center()
            .justify_center()
            .text_color(c.title)
            .child(sign_on(24., sign, 34., 1.6));
        let left = x - R;
        let words = div()
            .flex_1()
            .min_w_0()
            .child(title(20., 24., name).text_color(c.text))
            .child(say(600., 14., 18., about).mt(px(3.)).text_color(c.quiet));
        at(left, y - R)
            .id(id)
            .group(id)
            .w(px(room().w - MARGIN - left))
            // Not higher when there are more words: the disc stays on its orbit.
            .h(px(2. * R))
            .flex()
            .items_center()
            .gap(px(16.))
            .cursor_pointer()
            .child(disc)
            .child(words)
            .on_click(cx.listener(move |this, _, window, cx| match way {
                Way::Cloud => this.sync.update(cx, |sync, cx| sync.open(window, cx)),
                Way::Example => this.kit.clone().show_shelf(true, window, cx),
            }))
    }

    /// Where books will stand: outlines on the ground, and a word about files.
    pub(super) fn outlines(&self, c: &Night, cx: &App) -> Div {
        let wide = OUTLINES.iter().map(|(w, _)| w + 10.).sum::<f32>() - 10.;
        let (mut x, zone) = ((room().w - wide) / 2., self.zone());
        let mut lines = Drawing::new();
        for (w, h) in OUTLINES {
            let h = (h * self.form.high * 1.3).min(zone - 60.);
            lines.dashed(&format!("M{x} {zone}V{}H{}V{zone}Z", zone - h, x + w), 1.2, 5., c.line.opacity(0.35));
            x += w + 10.;
        }
        let model = self.kit.model.read(cx);
        let words = (model.moving_in().is_none() && model.trouble().is_none())
            .then(|| at(0., zone + 20.).w_full().text_center().child(say(500., 15., 20., t("library.begin.drop")).text_color(c.quiet)));
        at(0., floor() - zone).w_full().h(px(zone + 54.)).opacity(self.dawned(0.3, 1.)).child(Rc::new(lines).show()).children(words)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::prelude::v1::test;

    #[test]
    fn the_empty_shelf_says_which_cloud_the_books_come_from() {
        let (dropbox, drive) = (Kind::Dropbox, Kind::Drive);
        let said = |signed_in: &[Kind], offered: &[Kind]| {
            let (name, about) = to_clouds(signed_in, offered, "/Apps/My Books");
            assert!(!name.contains('{') && !about.contains('{'), "{name}: {about}");
            (name, about)
        };
        // A program that knows only Dropbox has no word of a choice.
        let (name, about) = said(&[], &[dropbox]);
        assert!(name.contains("Dropbox") && !about.contains("Google"), "{name}: {about}");
        let (name, about) = said(&[], &Kind::ALL);
        assert!(!name.contains("Dropbox") && about.contains("Dropbox") && about.contains("Google"), "{name}: {about}");
        // Only Dropbox has a folder that a person fills himself.
        let (name, about) = said(&[dropbox], &Kind::ALL);
        assert!(name.contains("Dropbox") && about.contains("Apps \u{203a} My Books"), "{name}: {about}");
        let (name, about) = said(&[drive], &Kind::ALL);
        assert!(name.contains(names::name(drive).as_ref()) && !about.contains("Apps"), "{name}: {about}");
        let (name, _) = said(&Kind::ALL, &Kind::ALL);
        assert!(!name.contains("Dropbox") && !name.contains("Google"), "{name}");
    }
}
