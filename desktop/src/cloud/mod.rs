//! The clouds of a person, Dropbox and Google Drive: who is signed in, the rounds of the exchange, what lies there and in the books folder,
//! downloads and uploads.
//!
//! | file | |
//! |---|---|
//! | here | the accounts, the journal, what the screens ask |
//! | `side` | one of the clouds: its account, its pauses |
//! | `rounds` | when the devices exchange, and what comes of it: one round for all clouds |
//! | `guest` | what such a round is made of, on its thread |
//! | `away` | books that are not on this shelf |
//! | `fetch` | bringing them here, and sending a book there |
//! | `door`, `vault` | the sessions, and the sign-ins in the Credential Manager of Windows |
//! | `browser` | the sign-in to Google: its page in the browser, and what that sends back |
//! | `words`, `names` | trouble as a sentence, and what the clouds are called |
//! | `stand_in` | what only looks like a cloud: the book of the invented shelf, plays without a server |
//! | `check` | `--moon-check`: how places of Moon+ Reader fall onto the books of this library |
//!
//! Somebody may be signed in to one of them or to both. Then both are asked in one round, what one of them knows reaches the other, and a page
//! that is turned here counts when both have answered (`orbit_core::cloud::exchange`). Only places, bookmarks, hours and names go from cloud to
//! cloud, never a book.
//!
//! Everything that waits for a network does so on a thread of its own, and the shelf is locked only between the requests. The example shelf
//! exchanges with nobody. A folder for trials (`start::is_trial`) never comes to a real cloud: with `--server http://127.0.0.1:8791`, or
//! `prefs.cloud.test_server`, it speaks to the stand-ins of the core, otherwise to the one here.
mod away;
mod browser;
pub mod check;
mod door;
mod fetch;
mod guest;
/// The stand-ins for both clouds of the core, for the tests of this program. They are laid out as the core is, not as the files here.
#[cfg(test)]
#[rustfmt::skip]
#[path = "../../../core/examples/mock_clouds.rs"]
pub mod mock_clouds;
pub mod names;
mod rounds;
mod side;
mod stand_in;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod two;
mod vault;
mod words;

#[cfg(test)]
pub use mock_clouds::{drive as mock_drive, dropbox as mock};

use crate::{
    model::{Event, Model, Stir, aside, clock, is_written, lock},
    prefs::{self, CloudPrefs, Prefs, prefs},
    start,
    told::of_windows,
    ui::{
        fill,
        numbers::{between, day_month},
        t,
    },
};
use away::{Look, Place};
pub use away::EditionOffer;
pub(crate) use rounds::within;
use door::{Door, With};
use fetch::Coming;
use gpui::{App, Context, Entity, EventEmitter, SharedString, Task};
use names::fill_of;
pub use orbit_core::partner::Kind;
use orbit_core::{
    drive,
    dropbox::{self, Config},
    legacy,
    trouble::{Code, Trouble},
};
use rounds::Rounds;
use serde::{Deserialize, Serialize};
use side::{Health, KeptSide, Side};
use std::{
    collections::HashMap,
    path::PathBuf,
    rc::Rc,
    sync::{Arc, Mutex},
};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Account {
    /// Nobody is signed in.
    #[default]
    Out,
    /// The browser is open, a code is expected.
    Asked,
    Checking,
    In,
    /// The cloud wants a new sign-in.
    Refused,
}

/// What all clouds together say in the bar of the window.
#[derive(Clone, PartialEq, Debug)]
pub struct Sign {
    pub words: SharedString,
    /// A round goes on, or a sign-in is looked at.
    pub busy: bool,
    /// Something has to be done, or did not work.
    pub calls: bool,
    /// Somebody is signed in, and all is well: a tick stands in the cloud.
    pub tick: bool,
}

/// A line of the journal.
#[derive(Clone, PartialEq, Debug)]
pub struct Line {
    /// Seconds since 1970.
    pub at: u64,
    pub text: SharedString,
}

/// Told besides `cx.notify()`: what a screen may want to answer once.
#[derive(Clone, PartialEq, Debug)]
pub enum CloudEvent {
    Editions,
    /// A book was fetched, it can be read.
    Here(usize),
    /// It lies in this cloud now.
    Sent(usize, Kind),
    /// Something that somebody asked for did not come; a sentence.
    Failed(SharedString),
    SignedIn(Kind),
}

/// The journal keeps so many lines.
const LINES: usize = 60;
/// The name of `Kept` among the things that are remembered, and that of the arrangement of the library.
const KEY: &str = "cloud";
const VIEW: &str = "library.view";

/// What is found again at the next start. Up to 0.7.1 Dropbox was alone: its fields stand where they always stood.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    #[serde(flatten)]
    dropbox: KeptSide,
    google: KeptSide,
    journal: Vec<(u64, String)>,
}

/// Why a sign-in did not go through.
enum NotIn {
    /// Windows does not keep it, and says why: the cloud has taken the code, and a new one would end in the same way.
    Kept(String),
    Taken(Trouble),
}

/// What becomes of a sign-in to Dropbox that did not go through: the account, and a sentence.
fn not_signed_in(why: &NotIn) -> (Account, SharedString) {
    let trouble = match why {
        NotIn::Kept(error) => return (Account::Out, not_kept(Kind::Dropbox, error)),
        NotIn::Taken(trouble) => trouble,
    };
    match trouble.code {
        // As long as Dropbox has not looked at the code it is still good.
        Code::Offline | Code::Late => (Account::Asked, t("cloud.trouble.code.network")),
        Code::Busy => (Account::Asked, t("cloud.trouble.code.later")),
        _ => (Account::Refused, t("cloud.trouble.code")),
    }
}

/// The cloud has let somebody in, and Windows does not keep that.
fn not_kept(cloud: Kind, error: &str) -> SharedString {
    fill_of(cloud, "cloud.trouble.keep", &[("error", of_windows(error))])
}

/// The first half of a sign-in to Dropbox: with whom, and the secret that belongs to the code.
struct Login {
    config: Config,
    verifier: String,
}

pub struct Cloud {
    model: Entity<Model>,
    /// In the order of `Kind::ALL`, which is that of preference.
    sides: [Side; 2],
    journal: Rc<[Line]>,
    login: Option<Login>,
    /// The page of Google, while it is open, and the way to show one in the browser.
    page: Option<browser::Page>,
    show: fn(&str),
    rounds: Rounds,
    /// Only one thread exchanges at a time; the one that comes later waits here.
    turn: Arc<Mutex<()>>,
    /// The books folder, as the last look into it has found it.
    files: Look,
    /// Books on their way here; and those of the other shelf, which is not seen just now.
    fetching: HashMap<usize, Coming>,
    parked: HashMap<usize, Coming>,
    /// The settings that were seen last.
    set: CloudPrefs,
    folder: Option<PathBuf>,
}

impl EventEmitter<CloudEvent> for Cloud {}

/// The key of the app at Dropbox: that of this person, otherwise the one the program was built with.
fn app_key(set: &CloudPrefs) -> String {
    const OWN: Option<&str> = option_env!("DROPBOX_APP_KEY");
    let own = if server(set).is_some() { "mock" } else { OWN.unwrap_or_default() };
    Some(set.app_key.trim()).filter(|key| !key.is_empty()).unwrap_or(own).to_owned()
}

/// By what Google knows this program. Both words come from the environment of the build and stand nowhere else.
fn google(set: &CloudPrefs) -> drive::Config {
    const OWN: [Option<&str>; 2] = [option_env!("GOOGLE_CLIENT_ID"), option_env!("GOOGLE_CLIENT_SECRET")];
    let test_server = server(set);
    let [id, secret] = if test_server.is_some() { ["mock"; 2] } else { OWN.map(Option::unwrap_or_default) };
    drive::Config { client_id: id.trim().to_owned(), client_secret: secret.trim().to_owned(), test_server }
}

/// Whether the program has what a sign-in to this cloud takes; a trial needs nothing. Without a key for Dropbox it asks its reader for one,
/// and one that was built without the ids of Google knows no Google at all: nothing of it is shown then.
pub fn has_key(cloud: Kind, set: &CloudPrefs) -> bool {
    start::is_trial() || is_known(&with(cloud, set))
}

/// Google takes no sign-in without the second of its two words.
fn is_known(with: &With) -> bool {
    match with {
        With::Dropbox(config) => !config.app_key.is_empty(),
        With::Drive(config) => !config.client_id.is_empty() && !config.client_secret.is_empty(),
    }
}

/// The stand-in for the clouds that a trial speaks to.
fn server(set: &CloudPrefs) -> Option<String> {
    set.test_server.clone().filter(|server| !server.trim().is_empty()).or_else(start::server)
}

fn config(set: &CloudPrefs) -> Config {
    Config { app_key: app_key(set), root: set.root.clone(), enabled: true, test_server: server(set), moon: set.moon }
}

/// With what a session with this cloud is opened.
fn with(cloud: Kind, set: &CloudPrefs) -> With {
    match cloud {
        Kind::Dropbox => With::Dropbox(config(set)),
        Kind::Drive => With::Drive(google(set)),
    }
}

impl Cloud {
    /// After the settings were loaded.
    pub fn new(model: &Entity<Model>, cx: &mut Context<Self>) -> Self {
        cx.subscribe(model, |this: &mut Self, _, event: &Event, cx| {
            if *event == Event::Swapped {
                this.swapped(cx);
            }
        })
        .detach();
        cx.subscribe(model, |this: &mut Self, _, stir: &Stir, cx| this.on_stir(stir, cx)).detach();
        cx.observe_global::<Prefs>(|this, cx| this.on_prefs(cx)).detach();
        // Whatever has changed here: is there still somebody to ask?
        cx.observe_self(|this, cx| this.tell_of_others(cx)).detach();
        let this = cx.weak_entity();
        cx.on_system_wake(move |cx| _ = this.update(cx, |this, cx| this.back(cx))).detach();
        let kept: Kept = model.read(cx).recall(KEY).unwrap_or_default();
        let nobody = CloudPrefs::default();
        let side = |cloud: Kind, kept: KeptSide| Side::new(Door::new(with(cloud, &nobody)), kept);
        let mut this = Self {
            model: model.clone(),
            journal: kept.journal.iter().map(|(at, text)| Line { at: *at, text: text.clone().into() }).collect(),
            sides: [side(Kind::Dropbox, kept.dropbox), side(Kind::Drive, kept.google)],
            login: None,
            page: None,
            show: start::browse,
            rounds: Rounds::default(),
            turn: Arc::default(),
            files: Look::default(),
            fetching: HashMap::new(),
            parked: HashMap::new(),
            set: nobody,
            folder: None,
        };
        this.settle_in(cx);
        this.set = prefs(cx).cloud.clone();
        this.folder.clone_from(&prefs(cx).books.folder);
        this.come_in(cx);
        this.tell_of_others(cx);
        this.begin(cx);
        this
    }

    fn side(&self, cloud: Kind) -> &Side {
        &self.sides[cloud as usize]
    }

    fn side_mut(&mut self, cloud: Kind) -> &mut Side {
        &mut self.sides[cloud as usize]
    }

    /// Whoever has signed in once, with the key that is set now, is in.
    fn come_in(&mut self, cx: &App) {
        let set = &prefs(cx).cloud;
        for side in &mut self.sides {
            if side.account == Account::Out && side.kept.signed.as_deref() == Some(with(side.cloud, set).key()) {
                side.account = Account::In;
            }
        }
    }

    /// As long as somebody is signed in, there may be others who have read on, also when they cannot be asked just now: without a network, with
    /// rounds only by hand, or until he has signed in again.
    fn tell_of_others(&mut self, cx: &mut Context<Self>) {
        let there = self.sides.iter().any(Side::is_somebodys) && self.has_partner(cx);
        self.model.update(cx, |model, _| model.others(there));
    }

    /// The settings of the old program, when its library has just come over, or when the last start ended before they were written. They
    /// are forgotten there only when they are on the disk here: a disk that does not write for a moment must not cost anybody his sign-in.
    /// That program knew Dropbox alone.
    fn settle_in(&mut self, cx: &mut Context<Self>) {
        let model = self.model.read(cx);
        if model.example() || model.moving_in().is_some() {
            return;
        }
        let (library, data) = (model.library(), model.data().to_owned());
        let Some(carried) = start::carried(library.folder()) else { return };
        prefs::change(cx, |prefs| start::settings(&carried, prefs));
        let kept = &mut self.side_mut(Kind::Dropbox).kept;
        kept.signed = carried.dropbox.enabled.then(|| app_key(&prefs(cx).cloud));
        kept.exchanged = Some(carried.exchanged_at).filter(|at| *at > 0);
        let signed = kept.signed.clone();
        self.remember(cx);
        if let Some(view) = start::view(&carried) {
            self.model.update(cx, |model, _| model.remember(VIEW, &view));
        }
        // The key of the app is among them: nobody finds that again.
        self.model.read(cx).keep_copy();
        let key = prefs(cx).cloud.app_key.clone();
        let written = aside("settling in", move || {
            // As long as they are not, the next start takes them once more.
            for _ in 0..100 {
                library.flush();
                if is_written(&data, KEY, |kept: Kept| kept.dropbox.signed == signed)
                    && prefs::is_written(&data, |prefs| prefs.cloud.app_key == key)
                {
                    return legacy::forget(library.folder());
                }
                std::thread::sleep(std::time::Duration::from_secs(3));
            }
        });
        cx.spawn(async move |_, _| _ = written.await).detach();
    }

    /// Another shelf is seen: every index means another book.
    fn swapped(&mut self, cx: &mut Context<Self>) {
        // What is on its way for the other one goes on, and is seen again together with that.
        std::mem::swap(&mut self.fetching, &mut self.parked);
        for side in &mut self.sides {
            std::mem::swap(&mut side.sending, &mut side.parked);
            (side.look, side.health) = (Look::default(), Health::default());
        }
        self.files = Look::default();
        self.rounds = self.rounds.anew();
        self.settle_in(cx);
        self.come_in(cx);
        self.tell_of_others(cx);
        self.begin(cx);
        cx.notify();
    }

    fn remember(&mut self, cx: &mut Context<Self>) {
        let kept = Kept {
            dropbox: self.side(Kind::Dropbox).kept.clone(),
            google: self.side(Kind::Drive).kept.clone(),
            journal: self.journal.iter().map(|line| (line.at, line.text.to_string())).collect(),
        };
        self.model.update(cx, |model, _| model.remember(KEY, &kept));
    }

    /// Somebody has changed the settings, here or on another screen.
    fn on_prefs(&mut self, cx: &mut Context<Self>) {
        let (new, folder) = (prefs(cx).cloud.clone(), prefs(cx).books.folder.clone());
        let old = std::mem::replace(&mut self.set, new.clone());
        if std::mem::replace(&mut self.folder, folder) != self.folder {
            self.look_into(Place::Folder, cx);
        }
        if old == new {
            return;
        }
        for side in &mut self.sides {
            if with(side.cloud, &old).key() != with(side.cloud, &new).key() || server(&old) != server(&new) {
                // The sign-in belongs to the app it was made for.
                side.door.close();
                (side.account, side.trouble) = (Account::Out, None);
                self.login = None;
            }
        }
        self.come_in(cx);
        let is_well = self.sides.iter().any(|side| side.is_in() && side.trouble.is_none());
        let more = new.auto && !old.auto || new.moon && !old.moon || new.root != old.root || is_well;
        if more && self.goes_by_itself(cx) {
            self.soon(cx);
        }
        if new.root != old.root {
            // Whether it is there shall be known while he still looks at its name.
            self.back(cx);
            self.look_into(Place::Cloud(Kind::Dropbox), cx);
        }
        cx.notify();
    }

    // -------------------------------------------------------------- to see

    pub fn account(&self, cloud: Kind) -> Account {
        self.side(cloud).account
    }

    /// The clouds that this program can sign in to, Dropbox first. Dropbox is always among them.
    pub fn offered(&self) -> Vec<Kind> {
        let known = |side: &&Side| side.cloud == Kind::Dropbox || has_key(side.cloud, &self.set) && !side.hidden;
        self.sides.iter().filter(known).map(|side| side.cloud).collect()
    }

    /// The clouds that somebody is signed in to, Dropbox first; also one that wants a new sign-in just now.
    pub fn connected(&self) -> Vec<Kind> {
        self.sides.iter().filter(|side| side.is_somebodys()).map(|side| side.cloud).collect()
    }

    /// Somebody has signed in to Dropbox, but with another key than the one that is written now: with that one back he is in again.
    pub fn knows_another_key(&self) -> bool {
        let dropbox = self.side(Kind::Dropbox);
        dropbox.account == Account::Out && dropbox.kept.signed.as_ref().is_some_and(|key| *key != app_key(&self.set))
    }

    /// A round is going on.
    pub fn busy(&self) -> bool {
        self.rounds.goes()
    }

    /// How it stands with this cloud, in a few words.
    pub fn sentence(&self, cloud: Kind) -> SharedString {
        if self.side(cloud).is_in() && self.busy() { t("cloud.busy") } else { self.standing(cloud) }
    }

    /// The same as if no round were going on: there a lamp shows it, and the words stay.
    pub fn standing(&self, cloud: Kind) -> SharedString {
        let (side, dropbox) = (self.side(cloud), cloud == Kind::Dropbox);
        match side.account {
            Account::Out => fill_of(cloud, "cloud.out", &[]),
            // Dropbox shows a code, Google sends its answer by itself.
            Account::Asked => t(if dropbox { "cloud.asked" } else { "cloud.asked.answer" }),
            Account::Checking => t(if dropbox { "cloud.checking" } else { "cloud.checking.answer" }),
            Account::Refused => fill_of(cloud, "cloud.refused", &[]),
            Account::In => side.kept.exchanged.map_or_else(|| t("cloud.never"), last),
        }
    }

    /// What is wrong with this cloud at the moment, a sentence that stays until it is right again.
    pub fn trouble(&self, cloud: Kind) -> Option<SharedString> {
        self.side(cloud).trouble.clone()
    }

    /// What the bar of the window says about all of them. Its room is that of a few words: with two clouds the one that needs somebody is
    /// named, and otherwise the older of the two times tells how far everything is the same.
    pub fn sign(&self) -> Sign {
        let is_refused = |side: &Side| side.account == Account::Refused;
        let is_wrong = |side: &Side| side.trouble.is_some() || is_refused(side);
        // Also one whose very first sign-in was not taken: there somebody has to do something. Whoever has said no on the page of Google does not.
        let ours: Vec<&Side> = self.sides.iter().filter(|side| side.is_somebodys() || is_refused(side)).collect();
        let find = |is: &dyn Fn(&Side) -> bool| ours.iter().copied().find(|side| is(side));
        let signs = [Account::Checking, Account::Asked].into_iter().find_map(|now| self.sides.iter().find(|side| side.account == now));
        let words = match (signs, find(&is_refused).or_else(|| find(&is_wrong))) {
            (Some(side), _) => self.standing(side.cloud),
            (None, Some(worst)) => {
                let refused = is_refused(worst);
                // Its name says nothing when there is only one, or when both have the same trouble.
                match ours.iter().all(|side| is_wrong(side) && is_refused(side) == refused) {
                    true => t(if refused { "sync.refused" } else { "sync.trouble" }),
                    false => fill_of(worst.cloud, if refused { "sync.refused.of" } else { "sync.trouble.of" }, &[]),
                }
            }
            (None, None) if ours.is_empty() && self.offered().len() > 1 => t("cloud.none"),
            (None, None) if ours.is_empty() => self.standing(Kind::Dropbox),
            (None, None) => ours.iter().filter_map(|side| side.kept.exchanged).min().map_or_else(|| t("cloud.never"), last),
        };
        let (calls, checks) = (ours.iter().any(|side| is_wrong(side)), self.sides.iter().any(|side| side.account == Account::Checking));
        Sign { words, busy: self.busy() || checks, calls, tick: !calls && ours.iter().any(|side| side.is_in()) }
    }

    /// What happened, the newest first.
    pub fn journal(&self) -> Rc<[Line]> {
        self.journal.clone()
    }

    // --------------------------------------------------------- signing in

    /// Opens the page of this cloud in the browser. That of Dropbox shows a code, which comes back with `give_code`; that of Google sends its
    /// answer by itself.
    pub fn sign_in(&mut self, cloud: Kind, cx: &mut Context<Self>) {
        match cloud {
            Kind::Dropbox => self.ask_code(cx),
            Kind::Drive => self.ask_google(cx),
        }
    }

    fn ask_code(&mut self, cx: &mut Context<Self>) {
        self.side_mut(Kind::Dropbox).trouble = None;
        if self.is_played(cx) {
            self.stands(Kind::Dropbox, Account::Asked, None);
            return cx.notify();
        }
        let config = config(&prefs(cx).cloud);
        match dropbox::begin_login_with(&config) {
            Ok(login) => {
                start::browse(&login.url);
                self.login = Some(Login { config, verifier: login.verifier });
                self.stands(Kind::Dropbox, Account::Asked, None);
            }
            Err(error) => {
                let (why, _) = words::sentence(&error);
                self.side_mut(Kind::Dropbox).trouble = Some(why.clone());
                cx.emit(CloudEvent::Failed(why));
            }
        }
        cx.notify();
    }

    /// The code that the page of Dropbox has shown.
    pub fn give_code(&mut self, code: &str, cx: &mut Context<Self>) {
        let code = code.trim().to_owned();
        if code.is_empty() {
            return;
        }
        if self.is_played(cx) {
            return self.play_code(&code, cx);
        }
        let Some(login) = &self.login else { return self.ask_code(cx) };
        let (config, verifier) = (login.config.clone(), login.verifier.clone());
        let door = self.side(Kind::Dropbox).door.with(With::Dropbox(config.clone()));
        self.stands(Kind::Dropbox, Account::Checking, None);
        let checked = aside("sign-in", move || {
            let token = dropbox::finish_login_with(&config, &verifier, &code).map_err(NotIn::Taken)?;
            door.keep(&token).map_err(NotIn::Kept)
        });
        let signing = cx.spawn(async move |this, cx| {
            let checked = checked.await.unwrap_or_else(|| Err(NotIn::Taken(Code::Inner.into())));
            let _ = this.update(cx, |this, cx| {
                this.side_mut(Kind::Dropbox).signing = None;
                match checked {
                    Ok(()) => this.signed_in(Kind::Dropbox, cx),
                    Err(why) => {
                        let (account, why) = not_signed_in(&why);
                        // Pages of somebody who was in go on waiting for the others.
                        let account = if account == Account::Out && this.was_in(Kind::Dropbox) { Account::Refused } else { account };
                        this.stands(Kind::Dropbox, account, Some(why));
                    }
                }
                cx.notify();
            });
        });
        self.side_mut(Kind::Dropbox).signing = Some(signing);
        cx.notify();
    }

    /// How a sign-in stands, and what is wrong with it.
    fn stands(&mut self, cloud: Kind, account: Account, trouble: Option<SharedString>) {
        let side = self.side_mut(cloud);
        (side.account, side.trouble) = (account, trouble);
    }

    /// Whether somebody has signed in to this cloud here before. A new sign-in that fails leaves him `Refused` then, and not `Out`: his pages go
    /// on waiting for the others.
    fn was_in(&self, cloud: Kind) -> bool {
        self.side(cloud).kept.signed.is_some()
    }

    /// The sign-in lies in the vault now (`Door::keep`).
    fn signed_in(&mut self, cloud: Kind, cx: &mut Context<Self>) {
        let key = with(cloud, &prefs(cx).cloud).key().to_owned();
        self.stands(cloud, Account::In, None);
        let side = self.side_mut(cloud);
        side.kept.signed = Some(key);
        // It may be another account, where nobody has seen the folder of the last one.
        side.kept.root.clear();
        side.health.forget_failures();
        match cloud {
            Kind::Dropbox => self.login = None,
            Kind::Drive => self.page = None,
        }
        self.write(fill_of(cloud, "cloud.journal.in", &[]), cx);
        cx.emit(CloudEvent::SignedIn(cloud));
        self.first_round(cloud, cx);
        self.look(cx);
    }

    /// Signs out of this cloud on this computer. Nothing that is here or there goes away, and the other one goes on as if nothing had happened.
    pub fn leave(&mut self, cloud: Kind, cx: &mut Context<Self>) {
        self.stands(cloud, Account::Out, None);
        let side = self.side_mut(cloud);
        // Whatever a thread still brings from there is about somebody who is gone.
        side.door.close();
        (side.signing, side.kept.signed) = (None, None);
        side.health = Health::default();
        side.sending.clear();
        side.look.end();
        // The next one may sign in somewhere else, where nobody has seen this folder.
        side.kept.root.clear();
        match cloud {
            Kind::Dropbox => self.login = None,
            Kind::Drive => self.page = None,
        }
        self.rounds.leave(cloud);
        self.tell_of_others(cx);
        // What lies in the books folder or in the other cloud needs no sign-in to this one.
        let (model, sides) = (self.model.read(cx), &self.sides);
        self.fetching.retain(|book, coming| {
            let lies = model.away(*book).map(|away| away.lies()).unwrap_or_default();
            let stays = lies.folder || lies.clouds().any(|cloud| sides[cloud as usize].is_in());
            if !stays {
                coming.end();
            }
            stays
        });
        self.write(fill_of(cloud, "cloud.journal.out", &[]), cx);
        let door = self.way_to(cloud, cx);
        let forgotten = aside("sign-out", move || door.forget());
        cx.spawn(async move |this, cx| {
            if let Some(Err(error)) = forgotten.await {
                eprintln!("sign-in not forgotten: {error}");
                let _ = this.update(cx, |_, cx| cx.emit(CloudEvent::Failed(fill_of(cloud, "cloud.trouble.vault", &[]))));
            }
        })
        .detach();
        // The next one there has heard nothing yet. A round that goes on may still tell this one something: that comes first.
        let (library, turn) = (self.model.read(cx).library(), self.turn.clone());
        drop(aside("forgetting a cloud", move || {
            let _turn = lock(&turn);
            if let Err(error) = lock(library.shelf()).left(cloud) {
                eprintln!("what this cloud was told is not forgotten: {error}");
            }
        }));
        cx.notify();
    }

    /// This cloud takes the sign-in no longer.
    fn refused(&mut self, cloud: Kind) {
        let side = self.side_mut(cloud);
        side.account = Account::Refused;
        side.door.close();
    }

    // --------------------------------------------------------- the journal

    /// The same thing twice in a row is one line with the later time.
    fn write(&mut self, text: SharedString, cx: &mut Context<Self>) {
        let line = Line { at: clock::unix(), text };
        let old = usize::from(self.journal.first().is_some_and(|last| last.text == line.text));
        self.journal = std::iter::once(line).chain(self.journal.iter().skip(old).take(LINES - 1).cloned()).collect();
        self.remember(cx);
    }

    /// The books that are seen are those of this person, or there is a stand-in to speak to: invented books exchange with nobody.
    fn has_partner(&self, cx: &App) -> bool {
        let model = self.model.read(cx);
        model.moving_in().is_none() && !model.is_broken() && (!model.example() || self.is_played(cx) || server(&prefs(cx).cloud).is_some())
    }

    /// The door of this cloud with the settings of this moment, for a thread.
    fn way_to(&self, cloud: Kind, cx: &App) -> Door {
        self.side(cloud).door.with(with(cloud, &prefs(cx).cloud))
    }

    pub fn edition_client(&self, cx: &App) -> impl FnOnce(&str) -> Result<Option<std::sync::Arc<orbit_core::dropbox::Dropbox>>, orbit_core::trouble::Trouble> + Send + use<> {
        let door = (self.has_partner(cx) && self.connected().contains(&Kind::Dropbox)).then(|| self.way_to(Kind::Dropbox, cx));
        move |device| match door.map(|door| door.open(device)).transpose()? {
            Some(door::Client::Dropbox(client)) => Ok(Some(client)),
            _ => Ok(None),
        }
    }
}

/// The sentence about the last exchange. It has little room in the bar of the window: a day says enough for most of a year, and after that
/// nobody asks for the day.
fn last(at: u64) -> SharedString {
    const LONG_AGO: i32 = 330;
    let (then, today) = (clock::local(at), clock::now().date);
    match between(then.date, today) {
        0 => fill("cloud.last.time", &[("time", &then.time())]),
        ..=LONG_AGO => fill("cloud.last.day", &[("day", &day_month(then.date))]),
        _ => fill("cloud.last.year", &[("year", &(then.date / 10_000).to_string())]),
    }
}
