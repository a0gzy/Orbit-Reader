//! Dropbox: who is signed in, the rounds of the exchange, what lies there and in the books folder, downloads and uploads.
//!
//! | file | |
//! |---|---|
//! | here | the account, the journal, what the screens ask |
//! | `rounds` | when the devices exchange, and what comes of it |
//! | `away` | books that are not on this shelf |
//! | `fetch` | bringing them here, and sending a book there |
//! | `door`, `vault` | the session, and the sign-in in the Credential Manager of Windows |
//! | `words` | trouble as a sentence |
//! | `stand_in` | what only looks like Dropbox: the book of the invented shelf, plays without a server |
//! | `check` | `--moon-check`: how places of Moon+ Reader fall onto the books of this library |
//!
//! Everything that waits for a network does so on a thread of its own, and the shelf is locked only between the requests. The example shelf
//! exchanges with nobody. A folder for trials (`start::is_trial`) never comes to the real Dropbox: with `--server http://127.0.0.1:8791`, or
//! `prefs.cloud.test_server`, it speaks to the stand-in of the core, otherwise to the one here.
mod away;
pub mod check;
mod door;
mod fetch;
/// The stand-in for Dropbox of the core, for the tests of this program. It is laid out as the core is, not as the files here.
#[cfg(test)]
#[rustfmt::skip]
#[path = "../../../core/examples/mock_dropbox.rs"]
pub mod mock;
mod rounds;
mod stand_in;
#[cfg(test)]
mod tests;
mod vault;
mod words;

use crate::{
    model::{Away, Event, Model, Stir, aside, clock, is_written},
    prefs::{self, CloudPrefs, Prefs, prefs},
    start,
    ui::{
        fill,
        numbers::{between, day_month},
        t,
    },
};
use away::Lists;
use door::Door;
use fetch::Coming;
use gpui::{App, Context, Entity, EventEmitter, SharedString, Task};
use orbit_core::{
    dropbox::{self, Config},
    legacy,
};
use rounds::Rounds;
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, rc::Rc};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Account {
    /// Nobody is signed in.
    #[default]
    Out,
    /// The browser is open, a code is expected.
    Asked,
    Checking,
    In,
    /// Dropbox wants a new sign-in.
    Refused,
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
    /// A book was fetched, it can be read.
    Here(usize),
    Sent(usize),
    /// Something that somebody asked for did not come; a sentence.
    Failed(SharedString),
    SignedIn,
}

/// The journal keeps so many lines.
const LINES: usize = 60;
/// The name of `Kept` among the things that are remembered, and that of the arrangement of the library.
const KEY: &str = "cloud";
const VIEW: &str = "library.view";

/// What is found again at the next start.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    /// Somebody has signed in with this key of an app; the sign-in itself lies in the vault.
    signed: Option<String>,
    /// The end of the last round that went well, seconds since 1970, and the folder in Dropbox it went to.
    exchanged: Option<u64>,
    root: String,
    journal: Vec<(u64, String)>,
}

/// So begins an error of the place where Windows keeps the sign-in: Dropbox has taken the code, and a new one would end in the same way.
const NOT_KEPT: &str = "not kept: ";

/// What becomes of a sign-in that did not go through: the account, and a sentence.
fn not_signed_in(error: &str) -> (Account, SharedString) {
    if let Some(why) = error.strip_prefix(NOT_KEPT) {
        let why = why.split(" (os error").next().unwrap_or(why).trim_end_matches('.');
        return (Account::Out, fill("cloud.trouble.keep", &[("error", why)]));
    }
    let says = |parts: &[&str]| parts.iter().any(|part| error.contains(part));
    match () {
        // As long as Dropbox has not looked at the code it is still good.
        _ if says(&[dropbox::OFFLINE, dropbox::LATE]) => (Account::Asked, t("cloud.trouble.code.network")),
        _ if says(&["HTTP 5", "HTTP 429"]) => (Account::Asked, t("cloud.trouble.code.later")),
        _ => (Account::Refused, t("cloud.trouble.code")),
    }
}

/// The first half of a sign-in: with whom, and the secret that belongs to the code.
struct Login {
    config: Config,
    verifier: String,
}

pub struct Cloud {
    model: Entity<Model>,
    account: Account,
    kept: Kept,
    /// What is wrong, as long as it is.
    trouble: Option<SharedString>,
    journal: Rc<[Line]>,
    door: Door,
    login: Option<Login>,
    signing: Option<Task<()>>,
    rounds: Rounds,
    lists: Lists,
    /// Books on their way here and on their way there; and those of the other shelf, which is not seen just now.
    fetching: HashMap<usize, Coming>,
    sending: HashMap<usize, Task<()>>,
    parked: (HashMap<usize, Coming>, HashMap<usize, Task<()>>),
    /// The settings that were seen last.
    set: CloudPrefs,
    folder: Option<std::path::PathBuf>,
}

impl EventEmitter<CloudEvent> for Cloud {}

/// The key of the app at Dropbox: that of this person, otherwise the one the program was built with.
fn app_key(set: &CloudPrefs) -> String {
    const OWN: Option<&str> = option_env!("DROPBOX_APP_KEY");
    let own = if server(set).is_some() { "mock" } else { OWN.unwrap_or_default() };
    Some(set.app_key.trim()).filter(|key| !key.is_empty()).unwrap_or(own).to_owned()
}

/// Whether there is a key at all. A program that was built without one asks for that of its reader; a trial needs none.
pub fn has_key(set: &CloudPrefs) -> bool {
    start::is_trial() || !app_key(set).is_empty()
}

/// The stand-in for Dropbox that a trial speaks to.
fn server(set: &CloudPrefs) -> Option<String> {
    set.test_server.clone().filter(|server| !server.trim().is_empty()).or_else(start::server)
}

fn config(set: &CloudPrefs) -> Config {
    Config { app_key: app_key(set), root: set.root.clone(), enabled: true, test_server: server(set), moon: set.moon }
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
        let mut this = Self {
            model: model.clone(),
            account: Account::Out,
            trouble: None,
            journal: kept.journal.iter().map(|(at, text)| Line { at: *at, text: text.clone().into() }).collect(),
            kept,
            door: Door::default(),
            login: None,
            signing: None,
            rounds: Rounds::default(),
            lists: Lists::default(),
            fetching: HashMap::new(),
            sending: HashMap::new(),
            parked: Default::default(),
            set: CloudPrefs::default(),
            folder: None,
        };
        this.settle_in(cx);
        this.set = prefs(cx).cloud.clone();
        this.folder.clone_from(&prefs(cx).books.folder);
        if this.kept.signed.as_ref() == Some(&app_key(&this.set)) {
            this.account = Account::In;
        }
        this.tell_of_others(cx);
        this.begin(cx);
        this
    }

    /// As long as somebody is signed in, there may be others who have read on, also when they cannot be asked just now: without a network, with
    /// rounds only by hand, or until he has signed in again.
    fn tell_of_others(&mut self, cx: &mut Context<Self>) {
        let there = self.account != Account::Out && self.has_partner(cx);
        self.model.update(cx, |model, _| model.others(there));
    }

    /// The settings of the old program, when its library has just come over, or when the last start ended before they were written. They
    /// are forgotten there only when they are on the disk here: a disk that does not write for a moment must not cost anybody his sign-in.
    fn settle_in(&mut self, cx: &mut Context<Self>) {
        let model = self.model.read(cx);
        if model.example() || model.moving_in().is_some() {
            return;
        }
        let (library, data) = (model.library(), model.data().to_owned());
        let Some(carried) = start::carried(library.folder()) else { return };
        prefs::change(cx, |prefs| start::settings(&carried, prefs));
        self.kept.signed = carried.dropbox.enabled.then(|| app_key(&prefs(cx).cloud));
        self.kept.exchanged = Some(carried.exchanged_at).filter(|at| *at > 0);
        self.remember(cx);
        if let Some(view) = start::view(&carried) {
            self.model.update(cx, |model, _| model.remember(VIEW, &view));
        }
        // The key of the app is among them: nobody finds that again.
        self.model.read(cx).keep_copy();
        let (key, signed) = (prefs(cx).cloud.app_key.clone(), self.kept.signed.clone());
        let written = aside("settling in", move || {
            // As long as they are not, the next start takes them once more.
            for _ in 0..100 {
                library.flush();
                if is_written(&data, KEY, |kept: Kept| kept.signed == signed)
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
        std::mem::swap(&mut self.fetching, &mut self.parked.0);
        std::mem::swap(&mut self.sending, &mut self.parked.1);
        self.lists = Lists::default();
        self.rounds = self.rounds.anew();
        self.settle_in(cx);
        if self.account == Account::Out && self.kept.signed.as_ref() == Some(&app_key(&prefs(cx).cloud)) {
            self.account = Account::In;
        }
        self.tell_of_others(cx);
        self.begin(cx);
        cx.notify();
    }

    fn remember(&mut self, cx: &mut Context<Self>) {
        self.kept.journal = self.journal.iter().map(|line| (line.at, line.text.to_string())).collect();
        self.model.update(cx, |model, _| model.remember(KEY, &self.kept));
    }

    /// Somebody has changed the settings, here or on another screen.
    fn on_prefs(&mut self, cx: &mut Context<Self>) {
        let (new, folder) = (prefs(cx).cloud.clone(), prefs(cx).books.folder.clone());
        let old = std::mem::replace(&mut self.set, new.clone());
        if std::mem::replace(&mut self.folder, folder) != self.folder {
            self.look(cx);
        }
        if old == new {
            return;
        }
        if app_key(&old) != app_key(&new) || server(&old) != server(&new) {
            // The sign-in belongs to the app it was made for.
            self.door.close();
            let signed = self.kept.signed.as_ref() == Some(&app_key(&new));
            (self.account, self.trouble, self.login) = (if signed { Account::In } else { Account::Out }, None, None);
        }
        let more =
            new.auto && !old.auto || new.moon && !old.moon || new.root != old.root || self.account == Account::In && self.trouble.is_none();
        if more && self.goes_by_itself(cx) {
            self.soon(cx);
        }
        if new.root != old.root {
            // Whether it is there shall be known while he still looks at its name.
            self.back(cx);
            self.look(cx);
        }
        cx.notify();
    }

    // -------------------------------------------------------------- to see

    pub fn account(&self) -> Account {
        self.account
    }

    /// Somebody has signed in, but with another key than the one that is written now: with that one back he is in again.
    pub fn knows_another_key(&self) -> bool {
        self.account == Account::Out && self.kept.signed.as_ref().is_some_and(|key| *key != app_key(&self.set))
    }

    /// A round is going on.
    pub fn busy(&self) -> bool {
        self.rounds.goes()
    }

    /// How it stands, in a few words.
    pub fn sentence(&self) -> SharedString {
        if self.account == Account::In && self.busy() { t("cloud.busy") } else { self.standing() }
    }

    /// The same as if no round were going on, for the bar of the window: there a lamp shows it, and the words stay.
    pub fn standing(&self) -> SharedString {
        match self.account {
            Account::Out => t("cloud.out"),
            Account::Asked => t("cloud.asked"),
            Account::Checking => t("cloud.checking"),
            Account::Refused => t("cloud.refused"),
            Account::In => self.kept.exchanged.map_or_else(|| t("cloud.never"), last),
        }
    }

    /// What is wrong at the moment, a sentence that stays until it is right again.
    pub fn trouble(&self) -> Option<SharedString> {
        self.trouble.clone()
    }

    /// What happened, the newest first.
    pub fn journal(&self) -> Rc<[Line]> {
        self.journal.clone()
    }

    // --------------------------------------------------------- signing in

    /// Opens the page of Dropbox in the browser; it shows a code there that comes back with `give_code`.
    pub fn ask_code(&mut self, cx: &mut Context<Self>) {
        self.trouble = None;
        if self.is_played(cx) {
            self.account = Account::Asked;
            return cx.notify();
        }
        let config = config(&prefs(cx).cloud);
        match dropbox::begin_login_with(&config) {
            Ok(login) => {
                start::browse(&login.url);
                self.login = Some(Login { config, verifier: login.verifier });
                self.account = Account::Asked;
            }
            Err(error) => {
                let (why, _) = words::sentence(&[error]);
                self.trouble = Some(why.clone());
                cx.emit(CloudEvent::Failed(why));
            }
        }
        cx.notify();
    }

    pub fn give_code(&mut self, code: &str, cx: &mut Context<Self>) {
        let code = code.trim().to_owned();
        if code.is_empty() {
            return;
        }
        if self.is_played(cx) {
            return self.play_code(&code, cx);
        }
        let Some(login) = &self.login else { return self.ask_code(cx) };
        let (door, verifier) = (self.door.with(login.config.clone()), login.verifier.clone());
        (self.account, self.trouble) = (Account::Checking, None);
        let checked = aside("sign-in", move || {
            let token = dropbox::finish_login_with(door.config(), &verifier, &code)?;
            door.keep(&token).map_err(|error| format!("{NOT_KEPT}{error}"))
        });
        self.signing = Some(cx.spawn(async move |this, cx| {
            let checked = checked.await.unwrap_or_else(|| Err(String::new()));
            let _ = this.update(cx, |this, cx| {
                this.signing = None;
                match checked {
                    Ok(()) => this.signed_in(cx),
                    Err(error) => {
                        let (account, why) = not_signed_in(&error);
                        // Pages of somebody who was in go on waiting for the others.
                        let account = if account == Account::Out && this.kept.signed.is_some() { Account::Refused } else { account };
                        (this.account, this.trouble) = (account, Some(why));
                    }
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn signed_in(&mut self, cx: &mut Context<Self>) {
        (self.account, self.trouble, self.login) = (Account::In, None, None);
        self.kept.signed = Some(app_key(&prefs(cx).cloud));
        // It may be another account, where nobody has seen the folder of the last one.
        self.kept.root.clear();
        self.rounds.forget_failures();
        self.write(t("cloud.journal.in"), cx);
        cx.emit(CloudEvent::SignedIn);
        self.first_round(cx);
        self.look(cx);
    }

    /// Signs out. Nothing that is here or there goes away.
    pub fn leave(&mut self, cx: &mut Context<Self>) {
        (self.account, self.trouble, self.login) = (Account::Out, None, None);
        (self.signing, self.kept.signed) = (None, None);
        self.rounds = self.rounds.anew();
        self.tell_of_others(cx);
        // What lies in the books folder needs no sign-in.
        let model = self.model.read(cx);
        self.fetching.retain(|book, coming| {
            let stays = model.away(*book).is_some_and(|away| away.lies() == Away::Folder);
            if !stays {
                coming.end();
            }
            stays
        });
        self.sending.clear();
        // The next one may sign in somewhere else, where nobody has seen this folder.
        self.kept.root.clear();
        self.write(t("cloud.journal.out"), cx);
        let door = self.door.with(config(&prefs(cx).cloud));
        let forgotten = aside("sign-out", move || door.forget());
        cx.spawn(async move |this, cx| {
            if let Some(Err(error)) = forgotten.await {
                eprintln!("sign-in not forgotten: {error}");
                let _ = this.update(cx, |_, cx| cx.emit(CloudEvent::Failed(t("cloud.trouble.vault"))));
            }
        })
        .detach();
        cx.notify();
    }

    /// Dropbox takes this sign-in no longer.
    fn refused(&mut self) {
        self.account = Account::Refused;
        self.door.close();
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

    /// The door with the settings of this moment.
    fn way(&self, cx: &App) -> Door {
        self.door.with(config(&prefs(cx).cloud))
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
