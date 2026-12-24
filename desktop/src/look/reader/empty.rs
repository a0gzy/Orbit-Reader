//! The reader without a book: the horizon with an empty orbit over it, where one will open. While the library of the old program comes over the
//! orbit fills with every book, as in the library.
use super::{horizon::Horizon, *};
use crate::look::library::orbit::{self, Sky};

/// The disc over the horizon.
const R: f32 = 208.;

impl Reading {
    pub fn no_book(&self, cx: &mut Context<Self>) -> Div {
        let (kit, c) = (self.kit.clone(), &self.paper.at);
        let model = kit.model.read(cx);
        let (moving, comes, has_books) = (model.moving_in(), model.adding() > 0, !model.shelf().books.is_empty());
        let sky = Sky { x: room().w / 2., y: 366. + room().high() * 0.45, r: R, outer: R, cover: (0., 0.) };
        let land = Rc::new(self.arc_ground(Horizon::new(room()), cx)).show();
        let mut drawn = Drawing::new();
        // The disc of the first start at half its light: nothing burns here yet.
        let ring = circle(sky.x, sky.y, sky.r);
        drawn.fill(&ring, down(c.moon[0].opacity(0.5), c.moon[1].opacity(0.5))).dashed(&ring, 1.2, 5., c.line.opacity(0.6));
        // The land comes along from another screen, everything else after the other one has gone.
        let (all, comes_in) = (div().absolute().top_0().left_0().size_full().text_color(c.text), self.passage.comes());
        let all = all.when(comes_in < 1., |all| all.opacity(comes_in));
        let whole = move |all: Div| div().absolute().top_0().left_0().size_full().child(land).child(all);
        let all = all.child(halo((sky.x, sky.y), sky.r, 760., c.glow.opacity(0.3))).child(Rc::new(drawn).show());
        let words = |size: f32, line: f32, words: SharedString| title(size, line, words).text_center().text_color(c.title);
        let about = |words: SharedString| say(500., 15., 21., words).max_w(px(300.)).text_center().text_color(c.quiet);
        let inside = at(sky.x - R, sky.y - R).size(px(2. * R)).flex().flex_col().items_center().justify_center();
        if let Some((done, of)) = moving {
            let share = done as f32 / of.max(1) as f32;
            let count = fill("library.moving.count", &[("done", &done.to_string()), ("all", &of.to_string())]);
            let inside = inside
                .child(words(28., 36., t("library.moving")).whitespace_nowrap())
                .children((of > 0).then(|| figure(72., 72., count).mt(px(16.)).text_color(c.title)))
                .child(about(t("reader.moving")).mt(px(12.)));
            return whole(all.child(Rc::new(orbit::trail(&sky, share, share, 0., true, c)).show()).child(inside));
        }
        if comes {
            let inside = inside.child(words(30., 38., t("library.first.comes"))).child(about(t("library.first.comes.how")).mt(px(12.)));
            return whole(all.child(inside));
        }
        let large = |words: SharedString, sign: &'static str| {
            let button = lamp_button("first", 48., c).px(px(24.)).gap(px(9.)).child(sign_on(24., sign, 20., 2.6));
            button.child(say(700., 17., 22., words))
        };
        let (add, library) = (kit.clone(), move |_: &ClickEvent, window: &mut Window, cx: &mut App| kit.go(Screen::Library, window, cx));
        let inside = inside.gap(px(20.));
        if has_books {
            // Every book of the shelf lies somewhere else: there it can be fetched.
            let button = large(t("ui.nav.library"), SHELF).on_click(library);
            return whole(all.child(inside.child(words(34., 42., t("reader.no.book"))).child(button)));
        }
        let button = large(t("ui.add"), PLUS).on_click(move |_, window, cx| add.add(window, cx));
        let quiet = pill("choose", t("ui.nav.library"), c).on_click(library);
        whole(all.child(inside.child(words(34., 42., t("reader.none")).max_w(px(320.))).child(button).child(quiet.mt(px(-6.)))))
    }
}
