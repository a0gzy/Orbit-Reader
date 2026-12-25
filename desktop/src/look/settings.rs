//! The settings. The groups hang on an orbit at the left edge of the window with the lamp beside the one that is shown; beside them stands
//! what belongs to it, over the same horizon as in the reader. Everything works at once, nothing has to be saved, and what is seen of a
//! setting changes in one movement.
//!
//! | file | |
//! |---|---|
//! | `themes` | light, day or night, black ground: every theme is a small window of the library; the language |
//! | `page`, `piece`, `faces` | how the text is set; the living piece of page; faces of this Windows |
//! | `reading` | the goal as a sun over the horizon, the speed of the light, when only the page stays |
//! | `clouds`, `books` | the accounts and the journal; folders, the progress as a file |
//! | `program` | version, new ones, whose work is inside |
//! | `parts` | words in a trough, switches, sliders |
//! | here | the groups, the ground, going from one group to another |
mod books;
mod clouds;
mod faces;
mod page;
mod parts;
mod piece;
mod program;
mod reading;
mod themes;

use super::{
    reader::paper::Paper,
    sync::{SignIn, SyncSign},
    *,
};
use crate::{
    app::Topic,
    cloud,
    model::Event,
    prefs::{self, Prefs, prefs},
    reader::Wheel,
    ui::{self, Moves},
};
use parts::{Glides, quiet};
use piece::Piece;
use reading::{Lit, Way};
use std::{ops::Range, rc::Rc, time::Duration};
use themes::Windows;

/// The groups: what they are called, and what is said about them under their title.
const GROUPS: [(Topic, &str, &str); 6] = [
    (Topic::Look, "settings.look", "settings.look.about"),
    (Topic::Page, "settings.page", "settings.page.about"),
    (Topic::Reading, "settings.reading", "settings.reading.about"),
    (Topic::Clouds, "settings.clouds", "settings.clouds.about"),
    (Topic::Books, "settings.books", "settings.books.about"),
    (Topic::About, "settings.about", "settings.about.about"),
];

/// The orbit of the groups: how large it is, how far its middle is from the edge of the window, the way from one group to the next.
const ORBIT: f32 = 900.;
const NEAREST: f32 = 92.;
const APART: f32 = 62.;
/// The size of the lamp there, and the light on the air around it.
const LAMP: (f32, [(f32, f32); 2]) = (6.5, [(14., 0.2), (20., 0.)]);
/// The name of the lamp there while the hand has it.
const ORBIT_HELD: &str = "orbit";
/// Left edge and width of what stands in a group, the top of its title and of its content.
const LEFT: f32 = 300.;
const WIDE: f32 = 376.;
const TITLE: f32 = 78.;
const TOP: f32 = 200.;
/// The horizon is that of the reader: the height of its ends, how far they are from the edges of the window, how much higher its middle is.
const HORIZON: (f32, f32, f32) = (794., 160., 30.);

/// What lies above the page.
#[derive(Clone, PartialEq)]
enum Open {
    /// The faces of this Windows.
    Faces,
    /// The licence of the letters, and the parts of the program with theirs.
    Letters,
    Parts,
}

pub struct Settings {
    kit: Kit,
    passage: Passage,
    light: Ease<Night>,
    sync: Entity<SyncSign>,
    sign_in: Entity<SignIn>,
    /// The group that is seen, how far it has come, and the lamp on its way to it, counted in groups.
    topic: Topic,
    comes: Ease,
    lamp: Ease,
    glides: Glides,
    /// The slider under the hand, and the place of the hand on it.
    held: Option<(&'static str, f32)>,
    layer: Layer<Open>,
    scroll: Scroll,
    windows: Windows,
    piece: Piece,
    /// Faces of this Windows, and the one under the mouse, which the page tries.
    faces: Rc<[SharedString]>,
    tried: Option<String>,
    lit: Lit,
    /// Strokes of the wheel over the page.
    wheel: Wheel,
    /// Folder and key at Dropbox. They count when they are written to the end.
    root: Entity<Field>,
    key: Entity<Field>,
    unfolded: bool,
    /// The lamp that goes round the devices while a round goes on.
    exchange: Ease,
    /// The lamp of the large sign goes round.
    round: Ease,
    note: Note,
    ring: Kept<(f32, bool, f32, Night)>,
    land: Kept<(Room, Bow, Option<Skyline>, Night)>,
    _watch: Vec<Subscription>,
}

pub fn view(kit: Kit, window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|cx| Settings::new(kit, window, cx)).into()
}

/// A folder at Dropbox as it wants to be called: with a slash before it. Without a name it is the usual one.
fn folder(words: &str) -> String {
    let name = words.trim_matches(['/', '\\', ' ']).replace('\\', "/");
    if name.is_empty() { prefs::CloudPrefs::default().root } else { format!("/{name}") }
}

/// Which place a group has on the orbit.
fn index(topic: Topic) -> usize {
    GROUPS.iter().position(|group| group.0 == topic).unwrap_or(0)
}

/// The horizon in this room.
fn horizon(room: Room) -> Bow {
    let (low, side, rise) = HORIZON;
    Bow::new(side, room.w - side, room.bottom(low), rise)
}

/// Where the orbit is at a height of the window, and the height of a place on it.
fn ring_x(y: f32, room: Room) -> f32 {
    let away = y - ring_y(2.5, room);
    NEAREST - ORBIT + (ORBIT * ORBIT - away * away).max(0.).sqrt()
}

/// The place of the orbit at a height of the window, a little beyond the first and the last group at most.
fn place_at(y: f32, room: Room) -> f32 {
    ((y - ring_y(0., room)) / APART).clamp(-0.4, 5.4)
}

fn ring_y(place: f32, room: Room) -> f32 {
    room.high() / 2. + 396. + (place - 2.5) * APART
}

impl Settings {
    fn new(kit: Kit, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (set, topic, c) = (prefs(cx).clone(), kit.topic.get(), night(kit.chosen.get()));
        let field = |text: &str, hint: SharedString, cx: &mut Context<Self>| {
            let field = cx.new(|cx| Field::new(hint, field_look(&c), cx));
            field.update(cx, |field, cx| field.set_text(text, cx));
            field
        };
        let (root, key) = (field(&set.cloud.root, t("settings.root.hint"), cx), field(&set.cloud.app_key, t("settings.key.hint"), cx));
        let watch = vec![
            cx.observe_global_in::<Prefs>(window, |this, window, cx| {
                let typing = [&this.root, &this.key].into_iter().any(|field| field.read(cx).is_focused(window));
                if !typing {
                    this.fill_fields(cx);
                }
                cx.notify();
            }),
            // Other colours are told through the model, see `palette::follow`.
            cx.observe(&kit.model, |_, _, cx| cx.notify()),
            cx.subscribe(&kit.model, |this, _, event: &Event, cx| {
                if let Event::Refused(why) = event
                    && this.kit.is_shown(cx)
                {
                    this.note.say(why.clone(), cx, |this| &mut this.note);
                }
            }),
            cx.observe(&kit.reader, |_, _, cx| cx.notify()),
            cx.observe(&kit.cloud, |_, _, cx| cx.notify()),
            cx.observe(&kit.updates, |_, _, cx| cx.notify()),
            cx.observe(&kit.app, |this, _, cx| {
                if this.passage.leaves(cx) {
                    this.take_fields(cx);
                    cx.notify();
                }
            }),
            cx.subscribe_in(&root, window, Self::on_field),
            cx.subscribe_in(&key, window, Self::on_field),
        ];
        let system = cx.text_system().clone();
        let faces = cx.background_spawn(async move { faces::of_this_windows(&system) });
        cx.spawn(async move |this, cx| {
            let faces = faces.await;
            let _ = this.update(cx, |this, _| this.faces = faces.into());
        })
        .detach();
        let soon = |ms: u64| Ease::new(1.).time(Duration::from_millis(ms));
        Self {
            passage: Passage::new(&kit),
            light: super::lamp(kit.chosen.get()),
            sync: SyncSign::new(&kit, window, cx),
            sign_in: SignIn::new(&kit, window, cx),
            topic,
            comes: soon(300),
            lamp: Ease::new(index(topic) as f32).time(Duration::from_millis(480)).curve(weighty),
            glides: Glides::default(),
            held: None,
            layer: Layer::new(cx),
            scroll: Scroll::new(),
            windows: Windows::default(),
            piece: Piece::new(set.page.paper.paper(kit.chosen.get())),
            faces: Rc::new([]),
            tried: None,
            lit: Lit::default(),
            wheel: Wheel::default(),
            root,
            key,
            unfolded: !set.cloud.app_key.is_empty() || !cloud::has_key(cloud::Kind::Dropbox, &set.cloud),
            exchange: soon(1500).curve(curve::both),
            round: soon(1400).curve(curve::both),
            note: Note::default(),
            ring: Kept::default(),
            land: Kept::default(),
            kit,
            _watch: watch,
        }
    }

    fn show(&mut self, topic: Topic, cx: &mut Context<Self>) {
        self.kit.topic.set(topic);
        cx.notify();
    }

    /// Folder and key are taken when somebody has finished with them, not letter by letter: a round would go to half a name.
    fn on_field(&mut self, field: &Entity<Field>, event: &FieldEvent, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(event, FieldEvent::Enter | FieldEvent::Left) {
            self.take_fields(cx);
        }
        if *event == FieldEvent::Enter {
            field.update(cx, |field, cx| field.leave(window, cx));
        }
    }

    /// What stands in the two fields counts from now on.
    fn take_fields(&mut self, cx: &mut Context<Self>) {
        let words = |field: &Entity<Field>| field.read(cx).text().trim().to_owned();
        let (root, app_key) = (folder(&words(&self.root)), words(&self.key));
        prefs::change(cx, |prefs| (prefs.cloud.root, prefs.cloud.app_key) = (root, app_key));
        self.fill_fields(cx);
    }

    /// The other way round: they say what counts, also when it was changed elsewhere.
    fn fill_fields(&self, cx: &mut Context<Self>) {
        let set = prefs(cx).cloud.clone();
        for (field, words) in [(&self.root, set.root), (&self.key, set.app_key)] {
            if field.read(cx).text() != words {
                field.update(cx, |field, cx| field.set_text(&words, cx));
            }
        }
    }

    /// Follows the group that is asked for, from here or from another screen.
    fn follow(&mut self, cx: &mut Context<Self>) {
        let (asked, new) = (self.kit.topic.get(), self.passage.is_new(cx));
        if new {
            // From the reader straight to its page: the right one stays where it is, and nothing moves.
            let stays = self.kit.app.read(cx).leaves() == Some(Screen::Reader) && asked == Topic::Page;
            self.piece.open(&self.kit.clone(), cx);
            self.piece.rise.set(if stays { 1. } else { 0. });
            self.comes.set(1.);
            self.lamp.set(index(asked) as f32);
            self.glides.forget();
            self.topic = asked;
            self.turn_to_cloud(cx);
        } else if asked != self.topic {
            self.take_fields(cx);
            self.topic = asked;
            self.turn_to_cloud(cx);
            if asked == Topic::Page {
                // Another book may have become the light meanwhile.
                self.piece.open(&self.kit.clone(), cx);
            }
            self.comes.set(0.);
            self.comes.to(1.);
            self.glides.forget();
            self.scroll.set(0.);
            self.tried = None;
        }
        if self.held.is_none_or(|held| held.0 != ORBIT_HELD) {
            self.lamp.to(index(asked) as f32);
        }
        self.piece.rise.to(if asked == Topic::Page { 1. } else { 0. });
    }

    /// The group of the clouds begins with the one that somebody has come for.
    fn turn_to_cloud(&mut self, cx: &mut Context<Self>) {
        let wanted = self.kit.wanted.take();
        self.sign_in.update(cx, |sign_in, cx| sign_in.begin(wanted, cx));
    }

    /// What a group is called. Where nobody can choose, that of the clouds has the name of the only one.
    fn name(&self, topic: Topic, cx: &App) -> SharedString {
        match self.kit.cloud.read(cx).offered()[..] {
            [only] if topic == Topic::Clouds => names::name(only),
            _ => t(GROUPS[index(topic)].1),
        }
    }

    /// Up and down go from group to group, left and right change what the group has as its picture: the light, the page, the goal, the cloud.
    /// Not while somebody types.
    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let typing = [&self.root, &self.key].into_iter().any(|field| field.read(cx).is_focused(window));
        if typing || self.sign_in.read(cx).is_typing(window, cx) || self.layer.is_open() {
            return;
        }
        let (now, key) = (index(self.topic), event.keystroke.key.as_str());
        if let "left" | "right" = key {
            let forward = key == "right";
            match self.topic {
                Topic::Look => self.next_light(forward, cx),
                Topic::Page => self.turn_page(forward, cx),
                Topic::Reading => self.step_goal(if forward { 1. } else { -1. }, cx),
                Topic::Clouds => self.sign_in.update(cx, |sign_in, cx| sign_in.next(forward, cx)),
                _ => return,
            }
            return cx.stop_propagation();
        }
        let next = match key {
            "up" => now.checked_sub(1),
            "down" => Some(now + 1).filter(|next| *next < GROUPS.len()),
            "home" => Some(0),
            "end" => Some(GROUPS.len() - 1),
            _ => None,
        };
        if let Some(next) = next {
            self.show(GROUPS[next].0, cx);
            cx.stop_propagation();
        }
    }

    /// The names of the groups on their orbit, and the light that the lamp throws from there.
    fn groups(&self, c: &Night, cx: &mut Context<Self>) -> Div {
        let room = room();
        let lamp = ring_y(self.lamp.at, room);
        // On its way from another screen or to one the lamp is drawn over both of them.
        let stands = !self.passage.has(Along::Lamp, cx);
        let drawn = self.ring.get((lamp, stands, room.h, *c), |(lamp, stands, high, c)| {
            let point = |y: f32| (ring_x(y, room), y);
            let ((x0, y0), (x1, y1)) = (point(BAR - 10.), point(high.min(horizon(room).at(40.)) + 60.));
            let mut out = Drawing::new();
            out.line(&format!("M{x0} {y0}A{ORBIT} {ORBIT} 0 0 1 {x1} {y1}"), 1.2, c.line.opacity(0.38));
            for place in 0..GROUPS.len() {
                out.dot(point(ring_y(place as f32, room)), 2.6, c.line.opacity(0.8));
            }
            // The orbit is bright beside the lamp.
            for side in [-1., 1.] {
                let ((x, y), (u, v)) = (point(*lamp), point(lamp + side * 34.));
                let (above, below) = if side < 0. { (c.lamp.opacity(0.), c.lamp) } else { (c.lamp, c.lamp.opacity(0.)) };
                let sweep = (side > 0.) as u8;
                out.line(&format!("M{x} {y}A{ORBIT} {ORBIT} 0 0 {sweep} {u} {v}"), 2.6, down(above, below));
            }
            if *stands {
                let (r, [(air, strong), _]) = LAMP;
                out.dot(point(*lamp), air, c.lamp.opacity(strong)).dot(point(*lamp), r, c.lamp);
            }
            out
        });
        let name = |(n, (topic, name, _)): (usize, (Topic, &'static str, &'static str))| {
            let (y, on, text) = (ring_y(n as f32, room), topic == self.topic, c.text);
            let words = say(if on { 700. } else { 600. }, 18., 24., self.name(topic, cx)).whitespace_nowrap();
            at(ring_x(y, room) - 18., y - 22.).child(awake(
                div()
                    .id(name)
                    .h(px(44.))
                    .pl(px(46.))
                    .pr(px(16.))
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    .text_color(if on { text } else { c.quiet })
                    .hover(move |s| s.text_color(text))
                    .child(words)
                    .on_click(cx.listener(move |this, _, _, cx| this.show(topic, cx))),
            ))
        };
        let light = |r: f32, far: f32, share: f32| halo((ring_x(lamp, room), lamp), r, far, c.glow.opacity(share));
        div()
            .absolute()
            .inset_0()
            .child(light(60., 700., 0.34))
            .child(light(10., 200., 0.4))
            .child(drawn.show())
            .children(GROUPS.into_iter().enumerate().map(name).collect::<Vec<_>>())
            .child(self.pull(cx))
    }

    /// The lamp can be pulled along the orbit, as in the library: the group that is nearest to it is shown, and it goes there when it is
    /// let go.
    fn pull(&self, cx: &mut Context<Self>) -> ScrubArea {
        let (view, room) = (cx.entity(), room());
        scrub("orbit", move |s, _, cx| {
            view.update(cx, |this, cx| {
                if s.held() {
                    let place = place_at(s.y, room);
                    this.held = Some((ORBIT_HELD, place));
                    this.lamp.set(place);
                    this.show(GROUPS[place.round() as usize].0, cx);
                } else if s.phase == Phase::Up {
                    this.held = None;
                    cx.notify();
                }
            });
        })
        .within(move |x, y| (x - ring_x(y, room)).abs() < 15. && (ring_y(-0.4, room)..ring_y(5.4, room)).contains(&y))
    }

    fn edge(c: &Night) -> Skyline {
        Skyline::even(c.line.opacity(0.42))
    }

    /// The ground with its edge, before everything that stands behind it.
    fn ground(&self, c: &Night, cx: &App) -> Div {
        let edge = (!self.passage.has(Along::Skyline, cx)).then(|| Self::edge(c));
        let drawn = self.land.get((room(), self.passage.ground(), edge, *c), |(room, bow, edge, c)| {
            let mut out = Drawing::new();
            out.fill(&format!("{}V{}H-4Z", bow.piece(-4., room.w + 4.), room.h), down(c.land[0], c.land[1]));
            edge.iter().for_each(|edge| edge.draw(bow, &mut out));
            out
        });
        div().absolute().inset_0().child(drawn.show())
    }
}

impl Moves for Settings {
    fn step(&mut self) -> bool {
        let all: [&mut dyn Moves; 11] = [
            &mut self.passage,
            &mut self.light,
            &mut self.comes,
            &mut self.lamp,
            &mut self.glides,
            &mut self.windows,
            &mut self.piece,
            &mut self.lit,
            &mut self.round,
            &mut self.exchange,
            &mut self.note,
        ];
        all.into_iter().fold(false, |more, one| one.step() | more)
    }
}

impl Render for Settings {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The light is that of the book one comes from; the theme may have its own.
        self.light.to(night(self.kit.chosen.get()));
        self.follow(cx);
        self.passage.follow(Shared { seat: None, ground: horizon(room()), band: None }, cx);
        let c = &self.light.at.clone();
        for field in [&self.root, &self.key] {
            field.update(cx, |field, cx| field.set_look(field_look(c), cx));
        }
        let mut set = prefs(cx).page.clone();
        if let Some(face) = &self.tried {
            set.face = face.clone();
        }
        let room = room();
        let sheet = (self.piece.rise.at > 0. || self.topic == Topic::Page).then(|| {
            self.piece.follow(&set, self.kit.chosen.get(), cx);
            self.piece.sheet(&set, window, cx)
        });
        let (name, (.., about)) = (self.name(self.topic, cx), GROUPS[index(self.topic)]);
        // The right half of the window, where the pictures of the groups stand.
        let right = room.w / 2. + 40.;
        let middle = (right + room.w - MARGIN) / 2.;
        // As large as there is room for it with the hours around it.
        let way = Way { x: middle, y: horizon(room).at(middle), r: ((room.w - MARGIN - right) / 2. - 44.).min(340.) };
        let column = |wide: f32, content: Div| at(LEFT, TOP).w(px(wide)).child(content);
        let (left, beside, below): (Div, Option<Div>, Option<Div>) = match self.topic {
            Topic::Look => {
                let wide = room.w - MARGIN - LEFT;
                let languages = at(LEFT, room.bottom(832.)).w(px(wide)).child(self.languages(wide, c, cx));
                (column(wide, self.look(c, window, cx)), None, Some(languages))
            }
            Topic::Page => {
                let papers = at(LEFT, room.bottom(832.)).w(px(room.w - MARGIN - LEFT)).child(self.papers(c, cx));
                (column(WIDE, self.page_choices(c, window, cx)), None, Some(papers))
            }
            Topic::Reading => (column(400., self.reading(c, cx)), Some(self.goal(way, c, cx)), None),
            Topic::Clouds => {
                let wide = room.w - MARGIN - right;
                let beside = at(right, TOP).w(px(wide)).child(self.around(wide, room.bottom(740.) - TOP, c, cx));
                (column(400., self.clouds(c, cx)), Some(beside), None)
            }
            Topic::Books => (column(860., self.books(c, cx)), None, None),
            Topic::About => {
                let thanks = at(right + 60., TOP).w(px(room.w - MARGIN - right - 60.)).child(self.thanks(c, window, cx));
                (column(420., self.program(c, cx)), Some(thanks), None)
            }
        };
        let below =
            below.unwrap_or_else(|| at(LEFT, room.bottom(842.)).child(say(600., 15., 20., t("settings.at.once")).text_color(c.quiet)));
        let head = at(LEFT, TITLE)
            .child(ui::words(Face::Serif, 300., 52., 60., name).whitespace_nowrap().text_color(c.title))
            .child(quiet(t(about), c).mt(px(6.)).whitespace_nowrap());
        let note = self.note.get().map(|(words, seen)| told(words, seen, 154., c));
        // A group comes up a little while it appears. Everything here comes when the last screen has gone.
        let seen = self.passage.comes();
        let comes = self.comes.at * seen;
        let shift = ((1. - comes) * 14.).round();
        // What stands at the right side waits until the sheet that goes down there has left it.
        let free = if self.topic == Topic::Page { 1. } else { (1. - 1.7 * self.piece.rise.at).clamp(0., 1.) };
        let beside = beside.map(|beside| beside.opacity(free));
        let content = at(0., shift).size_full().opacity(comes).child(head).child(left).children(beside);
        let below = div().absolute().inset_0().opacity(comes * self.passage.landed()).child(below);
        let sun = (self.topic == Topic::Reading).then(|| self.sun(way, c, cx).opacity(comes * free));
        let covers = self.covers(c, window, cx);
        let under = div().absolute().inset_0().child(self.groups(c, cx)).children(sun).children(covers).opacity(seen);
        let hand = (self.topic == Topic::Page).then(|| self.hand_on_page(cx));
        let under = div()
            .absolute()
            .inset_0()
            .child(under)
            .children(sheet.flatten().map(|sheet| div().absolute().inset_0().opacity(seen).child(sheet)));
        let under = under.children(hand).child(self.ground(c, cx));
        let y = ring_y(self.lamp.at, room);
        let lamp = Lamp { share: None, at: (ring_x(y, room), y), r: LAMP.0, air: LAMP.1, told: None };
        let passing =
            self.passage.flying(Own { lamp: Some(lamp), night: *c, edge: Some(Self::edge(c)), band: None, over: None }, window, cx);
        let sync = SyncSign::lit(&self.sync, c, cx).into_any_element();
        let page = page(&self.passage, c, Some(under.into_any_element()), vec![sync], window, cx)
            .on_key_down(cx.listener(Self::on_key))
            .child(content)
            .child(below)
            .children(self.cover_name(c, cx))
            .children(note)
            .children(passing);
        // What has got another place in this frame is on its way with the next one.
        if self.step() {
            window.request_animation_frame();
        }
        page
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::prelude::v1::test;

    #[test]
    fn the_groups_hang_on_their_orbit_inside_of_the_window() {
        for room in [Room { w: 1440., h: 900. }, Room { w: 1674., h: 900. }, Room { w: 1440., h: 1200. }] {
            for place in 0..GROUPS.len() {
                let y = ring_y(place as f32, room);
                let x = ring_x(y, room);
                assert!((60. ..=NEAREST).contains(&x) && y > 200. && y < horizon(room).at(x) - 60., "{place} in {room:?}: {x} {y}");
            }
        }
        assert_eq!((index(Topic::Look), index(Topic::About)), (0, 5));
        // The lamp under the hand belongs to the group beside it, and does not leave the orbit.
        let room = Room { w: 1440., h: 900. };
        assert!((0..6).all(|n| (place_at(ring_y(n as f32, room), room) - n as f32).abs() < 1e-3));
        assert_eq!([0., 899.].map(|y| place_at(y, room).round()), [0., 5.]);
    }

    /// Words need 4.5 to what is behind them, titles and signs 3.
    #[test]
    fn everything_can_be_read_in_the_light_of_every_book() {
        use crate::look::palette::contrast;
        for book in 0..14 {
            let c = Night::from(palette::own(book));
            let mut pairs = vec![(c.text, c.well, 4.5), (c.text, c.floor, 4.5), (c.ink, c.lamp, 4.5), (c.quiet, c.shelf, 4.5)];
            for ground in [c.sky[0], c.sky[1], c.land[0], c.land[1]] {
                pairs.extend([(c.text, ground, 4.5), (c.quiet, ground, 4.5), (c.title, ground, 4.5), (c.lamp, ground, 3.)]);
            }
            for (words, ground, least) in pairs {
                let found = contrast(words, ground);
                assert!(found >= least, "book {book}: {words:?} on {ground:?} has {found:.2}, not {least}");
            }
        }
    }

    #[test]
    fn a_folder_at_dropbox_begins_with_a_slash() {
        assert_eq!(["/Apps/Books", "Books/New/", " Books\\Old "].map(folder), ["/Apps/Books", "/Books/New", "/Books/Old"]);
        assert_eq!((folder(""), folder(" / ")), ("/Apps/Books".to_owned(), "/Apps/Books".to_owned()));
    }

    #[test]
    fn the_horizon_is_that_of_the_reader() {
        let room = Room { w: 1440., h: 900. };
        let bow = horizon(room);
        assert!((bow.at(160.) - 794.).abs() < 0.1 && (bow.at(720.) - 764.).abs() < 0.1 && bow.at(0.) > 806.);
    }
}
