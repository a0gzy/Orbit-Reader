//! The sign-in to Google with the browser of this person. Google asks him there and sends the browser back to this computer: to 127.0.0.1, where
//! nobody else in the network comes, and to a port that Windows gives for this one time. What the browser brings is only taken with the `state`
//! of this sign-in, and it is worth nothing without the secret half, which never leaves the program (`orbit_core::drive::Login`).
//!
//! ```ignore
//! let (browser, waiting) = Browser::open(&config, start::browse)?;   // the page is open; to drop `browser` ends it all
//! aside("browser", move || waiting.answer()).await                   // Some(Answer::Code(allowed)): he has allowed it
//! aside("sign-in", move || allowed.token()).await                    // the refresh token, for the vault
//! browser.again();                                                   // the same page once more: whichever tab comes first counts
//! ```
//!
//! `Cloud::ask_google` does all of that. The account is `Asked` as long as the page is open, and `Checking` while Google looks at the code.
use super::{Account, Cloud, CloudEvent, NotIn, google, names::fill_of, not_kept};
use crate::{
    model::aside,
    prefs::prefs,
    ui::{t, text::language},
};
use gpui::{Context, SharedString, Task, WeakEntity};
use orbit_core::{
    drive::{self, Brought, Config, Login},
    partner::Kind,
    trouble::{Code, Trouble},
};
use std::{
    io::{ErrorKind, Read, Write},
    net::{Ipv4Addr, Shutdown, TcpListener, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering::SeqCst},
    },
    time::{Duration, Instant},
};

/// Whoever has not answered for so long does something else by now.
const PATIENCE: Duration = Duration::from_secs(600);
/// So often the thread looks whether a browser calls, and whether anybody still waits for it.
const LOOK: Duration = Duration::from_millis(100);
/// A caller has so much time to say what he wants. Browsers call once more without a word, to be quicker later: nobody waits for that.
const CALL: Duration = Duration::from_secs(10);
/// No browser says more than that, and no more than so many call at the same time.
const WORDS: usize = 16 * 1024;
const CALLERS: usize = 16;

/// A sign-in in the browser, for as long as somebody waits for it. When it is dropped the thread that listens ends, and the page leads nowhere.
pub struct Browser {
    url: String,
    show: Box<dyn Fn(&str)>,
    over: Arc<AtomicBool>,
}

/// The other half of it, for a thread of its own.
pub struct Waiting {
    listener: TcpListener,
    config: Config,
    login: Login,
    over: Arc<AtomicBool>,
    patience: Duration,
}

/// What came of the page.
pub enum Answer {
    Code(Allowed),
    Denied,
    /// Nobody has said anything for ten minutes.
    Silence,
    /// Nobody waits any more.
    Over,
}

/// The code that the browser has brought, with everything that belongs to it.
pub struct Allowed {
    config: Config,
    login: Login,
    code: String,
}

impl Allowed {
    /// Exchanges the code for the refresh token. Blocks: only off the main thread.
    pub fn token(&self) -> Result<String, Trouble> {
        drive::finish_login(&self.config, &self.login, &self.code)
    }
}

impl Browser {
    /// Listens, and shows the page of Google with `show`: from outside, so that a test opens nothing.
    pub fn open(config: &Config, show: impl Fn(&str) + 'static) -> Result<(Self, Waiting), Trouble> {
        let no_port = |error: std::io::Error| Kind::Drive.trouble(Code::Inner).because(format!("no port of this computer: {error}"));
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).map_err(no_port)?;
        listener.set_nonblocking(true).map_err(no_port)?;
        let port = listener.local_addr().map_err(no_port)?.port();
        let login = drive::begin_login(config, &format!("http://127.0.0.1:{port}"))?;
        let browser = Self { url: login.url.clone(), show: Box::new(show), over: Arc::default() };
        browser.again();
        let waiting = Waiting { listener, config: config.clone(), login, over: browser.over.clone(), patience: PATIENCE };
        Ok((browser, waiting))
    }

    pub fn again(&self) {
        (self.show)(&self.url);
    }
}

impl Drop for Browser {
    fn drop(&mut self) {
        self.over.store(true, SeqCst);
    }
}

/// Somebody who has called, and what he has said so far.
struct Caller {
    stream: TcpStream,
    said: Vec<u8>,
    since: Instant,
}

/// What a caller wants.
enum Wants {
    /// He has not said it yet.
    Nothing,
    /// This page, `/?state=..&code=..`.
    Page(String),
    /// He is gone, or no browser speaks like that.
    NoMore,
}

impl Caller {
    fn new(stream: TcpStream) -> Option<Self> {
        stream.set_nonblocking(true).ok()?;
        Some(Self { stream, said: Vec::new(), since: Instant::now() })
    }

    fn wants(&mut self) -> Wants {
        let mut piece = [0; 2048];
        let gone = loop {
            match self.stream.read(&mut piece) {
                Ok(0) => break true,
                Ok(count) => self.said.extend_from_slice(&piece[..count]),
                Err(error) => break error.kind() != ErrorKind::WouldBlock,
            }
            if self.said.len() > WORDS {
                return Wants::NoMore;
            }
        };
        if self.said.windows(4).any(|end| end == b"\r\n\r\n") {
            let first = self.said.split(|byte| *byte == b'\r').next().unwrap_or_default();
            let mut words = std::str::from_utf8(first).unwrap_or_default().split(' ');
            return match (words.next(), words.next()) {
                (Some("GET"), Some(page)) => Wants::Page(page.to_owned()),
                _ => Wants::NoMore,
            };
        }
        if gone || self.since.elapsed() > CALL { Wants::NoMore } else { Wants::Nothing }
    }

    /// The answer. A page is shown, but nobody keeps it: the address over it has the code.
    fn answer(self, status: &str, page: &str) {
        let mut stream = self.stream;
        let head = format!(
            "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\n\
             Referrer-Policy: no-referrer\r\nConnection: close\r\n\r\n",
            page.len()
        );
        let said = stream
            .set_nonblocking(false)
            .and_then(|()| stream.set_write_timeout(Some(CALL)))
            .and_then(|()| stream.write_all((head + page).as_bytes()))
            .and_then(|()| stream.shutdown(Shutdown::Write));
        if let Err(error) = said {
            // The code is here all the same.
            eprintln!("the browser did not hear the answer: {error}");
        }
    }
}

impl Waiting {
    /// Waits until the browser is back. Blocks: for a thread of its own.
    pub fn answer(self) -> Answer {
        let (begun, mut callers) = (Instant::now(), Vec::<Caller>::new());
        loop {
            match () {
                _ if self.over.load(SeqCst) => return Answer::Over,
                _ if begun.elapsed() > self.patience => return Answer::Silence,
                _ => {}
            }
            while let Ok((stream, _)) = self.listener.accept() {
                if callers.len() < CALLERS {
                    callers.extend(Caller::new(stream));
                }
            }
            for mut caller in std::mem::take(&mut callers) {
                let page = match caller.wants() {
                    Wants::Nothing => {
                        callers.push(caller);
                        continue;
                    }
                    Wants::NoMore => continue,
                    Wants::Page(page) => page,
                };
                match self.login.brought(&page) {
                    Brought::Code(code) => {
                        caller.answer("200 OK", &self::page("cloud.browser.done", "cloud.browser.done.how"));
                        return Answer::Code(Allowed { config: self.config, login: self.login, code });
                    }
                    Brought::Denied => {
                        caller.answer("200 OK", &self::page("cloud.browser.denied", "cloud.browser.denied.how"));
                        return Answer::Denied;
                    }
                    // The sign of the page, or the answer to another sign-in: that is not taken.
                    Brought::Nothing => caller.answer("404 Not Found", ""),
                }
            }
            // While somebody speaks he is listened to.
            std::thread::sleep(if callers.is_empty() { LOOK } else { LOOK / 10 });
        }
    }
}

/// What the browser shows at the end, in the language of the program: the sign of the program and two sentences. It repeats nothing of the
/// address and fetches nothing.
fn page(name: &str, how: &str) -> String {
    let words = |key: &str| t(key).replace('&', "&amp;").replace('<', "&lt;");
    PAGE.replace("{language}", language().code()).replace("{name}", &words(name)).replace("{how}", &words(how))
}

/// The sign is that of `build/icon.rs`.
const PAGE: &str = r##"<!doctype html>
<html lang="{language}">
<meta charset="utf-8">
<meta name="viewport" content="width=device-width">
<title>Orbit Reader</title>
<style>
:root { color-scheme: light dark; --sky: #f4f0e7; --ink: #2b2721; --quiet: #6d6557 }
@media (prefers-color-scheme: dark) { :root { --sky: #141820; --ink: #f3ede1; --quiet: #aca698 } }
body { margin: 0; min-height: 100vh; box-sizing: border-box; padding: 24px; display: grid; place-content: center; justify-items: center;
  text-align: center; background: var(--sky); color: var(--ink); font: 400 18px/1.5 "Segoe UI", system-ui, sans-serif }
svg { width: 104px; height: 104px }
h1 { margin: 26px 0 8px; font-size: 30px; line-height: 1.2; font-weight: 600 }
p { margin: 0; max-width: 27em; color: var(--quiet) }
</style>
<svg viewBox="14 14 80 80" aria-hidden="true"><rect x="14" y="14" width="80" height="80" rx="17" fill="#2f6652"/>
<g fill="#f8f7f2"><path d="M53 46.5C49 43.9 44.4 43.1 40 43.9V62.5C44.4 61.7 49 62.5 53 65.1Z"/>
<path opacity=".82" d="M55 46.5C59 43.9 63.6 43.1 68 43.9V62.5C63.6 61.7 59 62.5 55 65.1Z"/></g>
<circle cx="54" cy="54" r="25" fill="none" stroke="#f8f7f2" stroke-opacity=".55" stroke-width="2.5"/>
<circle cx="71.7" cy="36.3" r="3.6" fill="#e8c46a"/></svg>
<h1>{name}</h1>
<p>{how}</p>
"##;

/// The page that is open, and who waits for its answer. In a play there is only the one who waits.
pub type Page = (Option<Browser>, Task<()>);

/// Why nobody is signed in to Google now, for the person before the page.
fn not_signed_in(why: &NotIn) -> SharedString {
    let of = |key: &str| fill_of(Kind::Drive, key, &[]);
    match why {
        NotIn::Kept(error) => not_kept(Kind::Drive, error),
        // The code is good for one time, and there is no field to give it once more: the way is always that over the page.
        NotIn::Taken(trouble) => match trouble.code {
            Code::Offline | Code::Late | Code::BrokenOff => of("cloud.trouble.page.network"),
            Code::Busy => of("cloud.trouble.page.later"),
            _ => of("cloud.trouble.page"),
        },
    }
}

impl Cloud {
    /// Shows the page of Google and waits for the browser. Asked once more meanwhile it shows the same page again.
    pub(super) fn ask_google(&mut self, cx: &mut Context<Self>) {
        if let Some((browser, _)) = &self.page {
            return browser.iter().for_each(Browser::again);
        }
        if self.is_played(cx) {
            return self.play_google(cx);
        }
        let (browser, waiting) = match Browser::open(&google(&prefs(cx).cloud), self.show) {
            Ok(begun) => begun,
            Err(trouble) => {
                eprintln!("no sign-in to Google: {trouble}");
                return self.no_google(not_signed_in(&NotIn::Taken(trouble)), true, cx);
            }
        };
        let door = self.way_to(Kind::Drive, cx);
        let waits = cx.spawn(async move |this: WeakEntity<Self>, cx| {
            let answer = aside("browser", move || waiting.answer()).await;
            let why = match answer {
                Some(Answer::Code(allowed)) => {
                    let _ = this.update(cx, |this, cx| {
                        this.stands(Kind::Drive, Account::Checking, None);
                        cx.notify();
                    });
                    let checked = aside("sign-in", move || {
                        let token = allowed.token().map_err(NotIn::Taken)?;
                        door.keep(&token).map_err(NotIn::Kept)
                    });
                    match checked.await.unwrap_or_else(|| Err(NotIn::Taken(Code::Inner.into()))) {
                        Ok(()) => {
                            let _ = this.update(cx, |this, cx| this.signed_in(Kind::Drive, cx));
                            return;
                        }
                        Err(why) => not_signed_in(&why),
                    }
                }
                Some(Answer::Denied) => t("cloud.trouble.page.denied"),
                // Whoever has called it off waits for nothing.
                Some(Answer::Over) => return,
                Some(Answer::Silence) | None => {
                    // Ten minutes later he does something else. It is said where he left it.
                    let _ = this.update(cx, |this, cx| this.no_google(t("cloud.trouble.page.silence"), false, cx));
                    return;
                }
            };
            let _ = this.update(cx, |this, cx| this.no_google(why, true, cx));
        });
        self.page = Some((Some(browser), waits));
        self.stands(Kind::Drive, Account::Asked, None);
        cx.notify();
    }

    /// The sign-in came to nothing. Whoever was signed in before is still asked for a new one, and pages wait for that. `aloud`: he is waiting
    /// for it just now.
    fn no_google(&mut self, why: SharedString, aloud: bool, cx: &mut Context<Self>) {
        self.page = None;
        self.stands(Kind::Drive, if self.was_in(Kind::Drive) { Account::Refused } else { Account::Out }, Some(why.clone()));
        if aloud {
            cx.emit(CloudEvent::Failed(why));
        }
        cx.notify();
    }

    /// Nobody wants to sign in there any more, or he does it somewhere else: what the browser still shows leads nowhere. A code that has come
    /// already is looked at all the same.
    pub fn call_off(&mut self, cloud: Kind, cx: &mut Context<Self>) {
        if !matches!(self.account(cloud), Account::Out | Account::Asked) {
            return;
        }
        match cloud {
            Kind::Drive => self.page = None,
            Kind::Dropbox => self.login = None,
        }
        self.stands(cloud, if self.was_in(cloud) { Account::Refused } else { Account::Out }, None);
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::{super::mock_drive as mock, *};
    use crate::{
        prefs::{self, CloudPrefs},
        samples::{check, clear, headless, model},
    };
    use gpui::{AppContext as _, AsyncApp, Entity};
    use std::{cell::RefCell, collections::BTreeMap, prelude::v1::test, rc::Rc};

    /// The stand-in for Google, and a sign-in that has begun there. The addresses that were shown are written down and not opened.
    struct Scene {
        google: mock::Shared,
        config: Config,
        shown: Rc<RefCell<Vec<String>>>,
    }

    impl Scene {
        fn new() -> Self {
            let (google, listener) = (mock::Shared::default(), TcpListener::bind("127.0.0.1:0").unwrap());
            let server = format!("http://{}", listener.local_addr().unwrap());
            let (state, nowhere) = (google.clone(), std::env::temp_dir().join(format!("orbit-browser-{}", std::process::id())));
            std::thread::spawn(move || mock::serve(nowhere, listener, state));
            let config = Config { client_id: "id".into(), client_secret: "secret".into(), test_server: Some(server) };
            Self { google, config, shown: Rc::default() }
        }

        fn begin(&self) -> (Browser, Waiting) {
            let shown = self.shown.clone();
            Browser::open(&self.config, move |url| shown.borrow_mut().push(url.to_owned())).unwrap()
        }
    }

    /// What a server says to a browser: status, headers, page.
    struct Said(u16, BTreeMap<String, String>, String);

    fn say(address: &str, words: &str) -> Said {
        let mut stream = TcpStream::connect(address).unwrap();
        stream.write_all(words.as_bytes()).unwrap();
        let mut all = Vec::new();
        let mut piece = [0; 4096];
        // Google keeps the connection open: it is over with the length that it says.
        loop {
            let text = String::from_utf8_lossy(&all).into_owned();
            if let Some((head, body)) = text.split_once("\r\n\r\n") {
                let mut lines = head.lines();
                let status = lines.next().and_then(|line| line.split(' ').nth(1)).and_then(|status| status.parse().ok()).unwrap_or(0);
                let headers: BTreeMap<String, String> =
                    lines.filter_map(|line| line.split_once(": ")).map(|(key, value)| (key.to_lowercase(), value.to_owned())).collect();
                if headers.get("content-length").and_then(|size| size.parse().ok()).is_none_or(|size: usize| body.len() >= size) {
                    return Said(status, headers, body.to_owned());
                }
            }
            match stream.read(&mut piece).unwrap() {
                0 => return Said(0, BTreeMap::new(), text),
                count => all.extend_from_slice(&piece[..count]),
            }
        }
    }

    fn get(url: &str) -> Said {
        let (host, page) = url.strip_prefix("http://").unwrap().split_once('/').map_or_else(
            // Google writes its answer behind the address that it was given, and that one ends with the port.
            || url.strip_prefix("http://").unwrap().split_once('?').map(|(host, rest)| (host, format!("/?{rest}"))).unwrap(),
            |(host, page)| (host, format!("/{page}")),
        );
        say(host, &format!("GET {page} HTTP/1.1\r\nHost: {host}\r\nUser-Agent: test\r\n\r\n"))
    }

    /// The address that Google sends the browser to.
    fn way_back(url: &str) -> String {
        let said = get(url);
        assert_eq!(said.0, 302, "{}", said.2);
        said.1["location"].clone()
    }

    fn part<'a>(url: &'a str, name: &str) -> &'a str {
        url.split(['?', '&']).find_map(|pair| pair.strip_prefix(name)?.strip_prefix('=')).unwrap_or_default()
    }

    #[test]
    fn whoever_allows_it_is_signed_in_and_the_page_repeats_nothing() {
        let scene = Scene::new();
        let (_browser, waiting) = scene.begin();
        let url = scene.shown.borrow()[0].clone();
        let browser = std::thread::spawn(move || get(&way_back(&url)));
        let Answer::Code(allowed) = waiting.answer() else { panic!("no code") };
        assert_eq!(allowed.token().as_deref(), Ok("mock-google-refresh"));
        let Said(status, headers, page) = browser.join().unwrap();
        assert_eq!((status, headers["cache-control"].as_str(), headers["connection"].as_str()), (200, "no-store", "close"));
        assert!(page.contains(t("cloud.browser.done").as_ref()) && page.contains(t("cloud.browser.done.how").as_ref()), "{page}");
        let url = scene.shown.borrow()[0].clone();
        assert!(!page.contains("mock-code") && !page.contains(part(&url, "state")), "{page}");
        assert!(["{language}", "{name}", "{how}"].iter().all(|hole| PAGE.contains(hole) && !page.contains(hole)), "{page}");
        // Google has heard the secret half, and a second try with the same code is none.
        assert_eq!(scene.google.lock().issued(), 1);
    }

    #[test]
    fn whoever_refuses_is_signed_in_nowhere() {
        let scene = Scene::new();
        scene.google.lock().person = mock::Person::Refuses;
        let (_browser, waiting) = scene.begin();
        let url = scene.shown.borrow()[0].clone();
        let browser = std::thread::spawn(move || get(&way_back(&url)).2);
        assert!(matches!(waiting.answer(), Answer::Denied));
        assert!(browser.join().unwrap().contains(t("cloud.browser.denied").as_ref()));
        assert_eq!(scene.google.lock().issued(), 0);
    }

    #[test]
    fn only_the_answer_to_this_sign_in_is_taken() {
        let scene = Scene::new();
        let (_browser, waiting) = scene.begin();
        let url = scene.shown.borrow()[0].clone();
        let browser = std::thread::spawn(move || {
            let right = way_back(&url);
            let (here, state) = (right.split('?').next().unwrap().to_owned(), part(&right, "state").to_owned());
            // The sign of a page, another sign-in, one without a word about which, a browser that says nothing, and one that never stops.
            let _silent = TcpStream::connect(here.strip_prefix("http://").unwrap()).unwrap();
            let strange = [
                get(&format!("{here}/favicon.ico")),
                get(&format!("{here}/?state=other&code=mock-code")),
                get(&format!("{here}/?code=mock-code")),
                get(&format!("{here}/?state={state}")),
                say(here.strip_prefix("http://").unwrap(), &format!("POST /?state={state}&code=stolen HTTP/1.1\r\n\r\n")),
                say(here.strip_prefix("http://").unwrap(), &format!("GET /?state={state}&code=stolen{}", "x".repeat(WORDS))),
            ];
            (strange.map(|said| (said.0, said.2.len())), get(&right).0)
        });
        let Answer::Code(allowed) = waiting.answer() else { panic!("no code") };
        assert_eq!(allowed.code, "mock-code");
        let (strange, right) = browser.join().unwrap();
        assert_eq!((strange, right), ([(404, 0), (404, 0), (404, 0), (404, 0), (0, 0), (0, 0)], 200));
    }

    #[test]
    fn the_page_opens_once_more_at_the_same_address() {
        let scene = Scene::new();
        let (browser, waiting) = scene.begin();
        browser.again();
        let shown = scene.shown.borrow().clone();
        assert!(shown.len() == 2 && shown[0] == shown[1], "{} pages", shown.len());
        // Another sign-in has a port, a state and a secret of its own.
        let (_other, _waiting) = scene.begin();
        let other = scene.shown.borrow()[2].clone();
        assert!(["redirect_uri", "state", "code_challenge"].iter().all(|name| part(&other, name) != part(&shown[0], name)));
        drop(waiting);
    }

    #[test]
    fn nobody_waits_for_ever() {
        let scene = Scene::new();
        let (_browser, waiting) = scene.begin();
        assert_eq!(waiting.patience, Duration::from_secs(600));
        let begun = Instant::now();
        assert!(matches!(Waiting { patience: Duration::from_millis(300), ..waiting }.answer(), Answer::Silence));
        assert!(begun.elapsed() >= Duration::from_millis(300) && begun.elapsed() < Duration::from_secs(5));

        // Somebody signs in elsewhere, or the program ends: the port is free again.
        let (browser, waiting) = scene.begin();
        let port = waiting.listener.local_addr().unwrap();
        let thread = std::thread::spawn(move || matches!(waiting.answer(), Answer::Over));
        drop(browser);
        assert!(thread.join().unwrap());
        assert!(TcpStream::connect_timeout(&port, Duration::from_secs(3)).is_err());
    }

    /// The browser of a test: it goes wherever the page leads, as a real one does.
    fn browses(url: &str) {
        let url = url.to_owned();
        std::thread::spawn(move || get(&way_back(&url)));
    }

    #[test]
    fn the_program_is_signed_in_as_soon_as_the_browser_is_back() {
        let folder = std::env::temp_dir().join(format!("orbit-google-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let place = folder.clone();
        headless(async move |cx| {
            let scene = Scene::new();
            let server = scene.config.test_server.clone();
            let cloud = cx.update(|cx| {
                let model = model(&place, cx);
                prefs::load(&model, cx);
                prefs::change(cx, |prefs| prefs.cloud = CloudPrefs { test_server: server, auto: false, ..CloudPrefs::default() });
                cx.new(|cx| Cloud::new(&model, cx))
            });
            async fn until(cloud: &Entity<Cloud>, cx: &mut AsyncApp, account: Account) -> bool {
                for _ in 0..600 {
                    if cx.update(|cx| cloud.read(cx).account(Kind::Drive)) == account {
                        return true;
                    }
                    cx.background_executor().timer(Duration::from_millis(10)).await;
                }
                false
            }
            let trouble = |cx: &mut AsyncApp| cx.update(|cx| cloud.read(cx).trouble(Kind::Drive));
            let act = |cx: &mut AsyncApp, act: fn(&mut Cloud, &mut Context<Cloud>)| cx.update(|cx| cloud.update(cx, act));

            // Nobody looks at the page: the program waits, and does not any more when somebody has thought better of it.
            act(cx, |cloud, cx| {
                cloud.show = |_| {};
                cloud.sign_in(Kind::Drive, cx);
            });
            check!(until(&cloud, cx, Account::Asked).await, "the page does not open");
            act(cx, |cloud, cx| cloud.call_off(Kind::Drive, cx));
            check!(until(&cloud, cx, Account::Out).await && trouble(cx).is_none(), "it still waits");

            // He says no, and yes afterwards.
            scene.google.lock().person = mock::Person::Refuses;
            act(cx, |cloud, cx| {
                cloud.show = browses;
                cloud.sign_in(Kind::Drive, cx);
            });
            check!(until(&cloud, cx, Account::Asked).await && until(&cloud, cx, Account::Out).await, "a no is no answer");
            check!(trouble(cx) == Some(t("cloud.trouble.page.denied")), "{:?}", trouble(cx));
            scene.google.lock().person = mock::Person::Allows;
            act(cx, |cloud, cx| cloud.sign_in(Kind::Drive, cx));
            check!(until(&cloud, cx, Account::In).await && trouble(cx).is_none(), "not signed in: {:?}", trouble(cx));

            // Google does not take what comes, or cannot be reached: a sentence, and the way over the page once more.
            act(cx, |cloud, cx| cloud.leave(Kind::Drive, cx));
            act(cx, |cloud, cx| {
                cloud.show = |url| browses(&url.replace("code_challenge=", "code_challenge=x"));
                cloud.sign_in(Kind::Drive, cx);
            });
            check!(until(&cloud, cx, Account::Out).await, "a wrong secret signs somebody in");
            check!(trouble(cx) == Some(fill_of(Kind::Drive, "cloud.trouble.page", &[])), "{:?}", trouble(cx));
            Ok(())
        });
        clear(&folder);
    }

    #[test]
    fn a_program_without_its_ids_opens_nothing() {
        let shown = Rc::new(RefCell::new(0));
        let count = shown.clone();
        let begun = Browser::open(&Config::default(), move |_| *count.borrow_mut() += 1);
        assert!(begun.is_err_and(|trouble| trouble.code == Code::NoKey) && *shown.borrow() == 0);
    }
}
