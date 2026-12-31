//! New versions of the program: the latest release on GitHub. Asked by itself once a day, when somebody wants that; nothing about the reader
//! is sent. A trial asks nobody: `pretend release 9.0.0` in a play makes a version for the screens that tell about it.
//!
//! What was found is remembered in the settings: the next start tells it without asking, and the version that is newer than itself no more.
//! The library has a line about it (`news`), for a day not when somebody said "later"; the page of the program always (`found`).
pub(crate) mod install;

use crate::{
    model::{Bell, aside, clock},
    prefs::{self, NewVersion, prefs},
    start,
    ui::{fill, rest, t, win32},
};
use gpui::{App, Context, SharedString, Task};
use orbit_core::{
    trouble::{Code, Trouble},
    updates::{self, Release, is_newer},
};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
    time::Duration,
};

/// The version of this program: that of the whole repository.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Seconds between two looks that nobody asked for, and between two times that somebody is told.
const DAY: u64 = 20 * 3600;
/// The program starts first.
const FIRST: Duration = Duration::from_secs(12);
/// A program that runs for days looks again.
const HOUR: Duration = Duration::from_secs(3600);
/// So many letters of what is new are kept: nobody reads more beside a button.
const NOTES: usize = 1500;

#[derive(Default)]
pub struct Updates {
    /// Somebody has asked, and sees the version too that he did not want before.
    asked: bool,
    /// It was looked since the start.
    looked: bool,
    /// GitHub did not answer somebody who asked.
    trouble: bool,
    looking: Option<Task<()>>,
    _daily: Option<Task<()>>,
    transfer: Option<Transfer>,
    ready: Option<install::Prepared>,
    failure: Option<&'static str>,
}

struct Transfer {
    stop: Arc<AtomicBool>,
    percent: Arc<AtomicU32>,
    _watch: Task<()>,
    _work: Task<()>,
}

impl Drop for Transfer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// Whether a day is over since then.
fn is_due(then: u64, now: u64) -> bool {
    // A clock that was set back is no reason never to look again.
    now.saturating_sub(then) >= DAY || then > now
}

impl Updates {
    /// After the settings were loaded.
    pub fn new(cx: &mut Context<Self>) -> Self {
        let enabled = |cx: &App| prefs(cx).updates.check && prefs(cx).updates.download;
        let mut was_enabled = enabled(cx);
        cx.observe_global::<prefs::Prefs>(move |this, cx| {
            let now = enabled(cx);
            if now != was_enabled {
                was_enabled = now;
                if now {
                    this.automatic(cx);
                } else if this.downloading() {
                    this.cancel(cx);
                }
            }
        })
        .detach();
        let daily = cx.spawn(async move |this, cx| {
            let mut wait = FIRST;
            loop {
                cx.background_executor().timer(wait).await;
                let there = this.update(cx, |this: &mut Self, cx| {
                    let set = &prefs(cx).updates;
                    if set.check && is_due(set.checked_at, clock::unix()) && this.looking.is_none() && this.transfer.is_none() {
                        this.look(false, cx);
                    } else if wait == FIRST {
                        this.automatic(cx);
                    }
                    // The day after "later" may have begun.
                    cx.notify();
                });
                wait = HOUR;
                if there.is_err() {
                    return;
                }
            }
        });
        Self { _daily: (!start::is_trial()).then_some(daily), ..Self::default() }
    }

    /// The version that is known to be newer than this one, whatever somebody thinks of it.
    fn known<'a>(&self, cx: &'a App) -> Option<&'a NewVersion> {
        prefs(cx).updates.known.as_ref().filter(|known| is_newer(&known.version, VERSION))
    }

    /// Skipped is one version, not every later one. Who asks sees it all the same.
    fn is_skipped(&self, version: &str, cx: &App) -> bool {
        let skipped = &prefs(cx).updates.skipped;
        !self.asked && !skipped.is_empty() && !is_newer(version, skipped)
    }

    /// A version that is newer than this one, unless somebody does not want it.
    pub fn found<'a>(&self, cx: &'a App) -> Option<&'a NewVersion> {
        self.known(cx).filter(|known| !self.is_skipped(&known.version, cx))
    }

    /// The same for somebody who did not ask: not when he wants to hear of none, and once a day.
    pub fn news<'a>(&self, cx: &'a App) -> Option<&'a NewVersion> {
        let set = &prefs(cx).updates;
        self.found(cx).filter(|_| set.check && is_due(set.later_at, clock::unix()))
    }

    /// What there is to say about it: a sentence for the settings.
    pub fn state(&self, cx: &App) -> SharedString {
        if let Some(transfer) = &self.transfer {
            return fill("settings.update.progress", &[("percent", &transfer.percent.load(Ordering::Relaxed).to_string())]);
        }
        if let Some(key) = self.failure {
            return t(key);
        }
        if self.ready.is_some()
            && let Some(known) = self.known(cx)
        {
            return fill("settings.update.ready", &[("version", &known.version)]);
        }
        match self.known(cx) {
            _ if self.looking.is_some() => t("model.update.looking"),
            Some(known) if self.is_skipped(&known.version, cx) => fill("model.update.skipped", &[("version", &known.version)]),
            Some(known) => fill("model.update.found", &[("version", &known.version)]),
            None if self.trouble => t("model.update.trouble"),
            None if self.looked => t("model.update.none"),
            None => fill("model.update.version", &[("version", VERSION)]),
        }
    }

    /// Looks for one now, also for one that was skipped.
    pub fn check(&mut self, cx: &mut Context<Self>) {
        if self.downloading() || self.looking.is_some() {
            return;
        }
        self.failure = None;
        self.look(true, cx);
        cx.notify();
    }

    fn look(&mut self, asked: bool, cx: &mut Context<Self>) {
        self.trouble = false;
        // A trial speaks to nobody, and finds what it knows after a moment.
        let answer = (!start::is_trial()).then(|| aside("updates", || updates::check(VERSION)));
        self.looking = Some(cx.spawn(async move |this, cx| {
            let answer = match answer {
                Some(answer) => answer.await.unwrap_or_else(|| Err(Code::Inner.into())),
                None => {
                    rest(Duration::from_secs(1), cx).await;
                    let known = this.read_with(cx, |this, cx| this.known(cx).cloned()).ok().flatten();
                    Ok(known.map(|known| Release { version: known.version, url: known.url, notes: known.notes }))
                }
            };
            let _ = this.update(cx, |this, cx| this.answered(answer, asked, cx));
        }));
    }

    fn answered(&mut self, answer: Result<Option<Release>, Trouble>, asked: bool, cx: &mut Context<Self>) {
        self.looking = None;
        match answer {
            Ok(found) => {
                (self.looked, self.asked) = (true, asked);
                let known = found.map(|release| NewVersion {
                    version: release.version,
                    url: release.url,
                    notes: release.notes.chars().take(NOTES).collect(),
                });
                if self.known(cx).map(|v| &v.version) != known.as_ref().map(|v| &v.version) {
                    self.discard();
                }
                prefs::change(cx, |prefs| (prefs.updates.checked_at, prefs.updates.known) = (clock::unix(), known));
                self.automatic(cx);
            }
            // Nobody has to hear of a try that he did not ask for.
            Err(error) => {
                eprintln!("no answer about new versions: {error}");
                self.trouble = asked;
            }
        }
        cx.notify();
    }

    /// Nothing more about this version, ever.
    pub fn skip(&mut self, cx: &mut Context<Self>) {
        self.discard();
        self.asked = false;
        if let Some(version) = self.known(cx).map(|known| known.version.clone()) {
            prefs::change(cx, |prefs| prefs.updates.skipped = version);
        }
        cx.notify();
    }

    /// Nothing more about it in the library until tomorrow.
    pub fn later(&mut self, cx: &mut Context<Self>) {
        prefs::change(cx, |prefs| prefs.updates.later_at = clock::unix());
        cx.notify();
    }

    fn discard(&mut self) {
        self.transfer = None;
        self.ready = None;
        self.failure = None;
    }

    fn automatic(&mut self, cx: &mut Context<Self>) {
        let set = &prefs(cx).updates;
        let wanted = self.news(cx).is_some_and(|release| set.skipped.is_empty() || is_newer(&release.version, &set.skipped));
        if set.download && wanted && !self.ready() && !self.downloading() && !self.failed() {
            self.download(cx);
        }
    }

    pub fn downloading(&self) -> bool {
        self.transfer.is_some()
    }

    pub fn ready(&self) -> bool {
        self.ready.is_some()
    }

    pub fn failed(&self) -> bool {
        self.failure.is_some()
    }

    pub fn cancel(&mut self, cx: &mut Context<Self>) {
        self.discard();
        cx.notify();
    }

    pub fn download(&mut self, cx: &mut Context<Self>) {
        let Some(version) = self.found(cx).map(|known| known.version.clone()) else { return };
        if self.downloading() || self.ready() || self.looking.is_some() {
            return;
        }
        if start::is_trial() {
            self.failure = Some("settings.update.failed");
            cx.notify();
            return;
        }
        self.failure = None;
        let stop = Arc::new(AtomicBool::new(false));
        let percent = Arc::new(AtomicU32::new(0));
        let bell = Bell::default();
        let (cancel, count, changed) = (stop.clone(), percent.clone(), bell.clone());
        let result = aside("Windows update", move || {
            let bytes = updates::windows::download(VERSION, &version, |done, size| {
                let at = (done * 100 / size) as u32;
                if count.swap(at, Ordering::Relaxed) != at {
                    changed.ring();
                }
                !cancel.load(Ordering::Relaxed)
            })
            .map_err(|why| {
                eprintln!("Windows update: {why:?}");
                match why {
                    updates::windows::Failure::Integrity => "settings.update.integrity",
                    updates::windows::Failure::Release => "settings.update.changed",
                    _ => "settings.update.failed",
                }
            })?;
            if cancel.load(Ordering::Relaxed) {
                return Err("settings.update.failed");
            }
            install::Prepared::stage(&bytes).map_err(|_| "settings.update.folder")
        });
        let watch = cx.spawn(async move |this, cx| {
            loop {
                bell.rung().await;
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    return;
                }
            }
        });
        let work = cx.spawn(async move |this, cx| {
            let result = result.await.unwrap_or(Err("settings.update.failed"));
            let _ = this.update(cx, |this, cx| {
                this.transfer = None;
                match result {
                    Ok(ready) => this.ready = Some(ready),
                    Err(key) => this.failure = Some(key),
                }
                cx.notify();
            });
        });
        self.transfer = Some(Transfer { stop, percent, _watch: watch, _work: work });
        cx.notify();
    }

    pub fn restart(&mut self, window: &gpui::Window, cx: &mut Context<Self>) {
        if start::is_trial() {
            return;
        }
        let Some(hwnd) = win32::hwnd(window) else { return };
        let Some(ready) = self.ready.take() else { return };
        match ready.restart() {
            Ok(()) => win32::close(hwnd),
            Err(error) => {
                eprintln!("Cannot install update: {error}");
                self.failure = Some("settings.update.folder");
                cx.notify();
            }
        }
    }

    /// Manual fallback for a read-only installation or a missing GitHub digest.
    pub fn open(&mut self, cx: &mut Context<Self>) {
        start::browse(&updates::releases_page());
        self.later(cx);
    }

    /// For plays: as if this version had been found.
    pub fn pretend(&mut self, version: &str, cx: &mut Context<Self>) {
        let (version, url) = (version.to_owned(), updates::releases_page());
        prefs::change(cx, |prefs| prefs.updates.later_at = 0);
        self.answered(Ok(Some(Release { version, url, notes: t("model.update.notes").to_string() })), false, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        model::Model,
        samples::{check, clear, headless, model},
    };
    use gpui::{AppContext as _, Entity};
    use std::path::{Path, PathBuf};

    /// Both programs have one version, that of the repository. A copy of this folder that lies elsewhere has nobody to ask.
    #[test]
    fn the_version_is_that_of_the_repository() {
        let Ok(text) = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../Cargo.toml")) else { return };
        let version = text.lines().find_map(|line| line.strip_prefix("version = ")).unwrap();
        assert_eq!(version.trim().trim_matches('"'), VERSION);
    }

    #[test]
    fn it_is_looked_once_a_day() {
        assert!(is_due(0, 100 * DAY) && !is_due(100 * DAY, 100 * DAY + 60) && is_due(100 * DAY, 101 * DAY) && is_due(200 * DAY, DAY));
    }

    /// The program after a start: its model with the settings, and what it knows of new versions.
    fn started(place: &Path, cx: &mut App) -> (Entity<Model>, Entity<Updates>) {
        let model = model(place, cx);
        prefs::load(&model, cx);
        (model, cx.new(Updates::new))
    }

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("orbit-updates-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    fn release(version: &str) -> Release {
        Release { version: version.into(), url: format!("https://example.org/{version}"), notes: "a".repeat(5000) }
    }

    #[test]
    fn automatic_download_respects_skips_and_trials_never_fetch_an_executable() {
        let folder = folder("automatic");
        let place = folder.clone();
        headless(async move |cx| {
            let (_model, updates) = cx.update(|cx| started(&place, cx));
            cx.update(|cx| {
                check!(!prefs(cx).updates.download, "downloads must be opt-in");
                prefs::change(cx, |prefs| prefs.updates.download = true);
                updates.update(cx, |updates, cx| {
                    // A trial reports a failed attempt without launching a worker.
                    updates.answered(Ok(Some(release("9.0.0"))), false, cx);
                    check!(updates.failed() && !updates.downloading() && !updates.ready(), "unexpected trial download");
                    updates.skip(cx);
                    updates.answered(Ok(Some(release("9.0.0"))), true, cx);
                    check!(updates.found(cx).is_some() && !updates.failed(), "a skipped release was downloaded");
                    updates.later(cx);
                    updates.answered(Ok(Some(release("9.0.1"))), false, cx);
                    check!(!updates.failed(), "a deferred release was downloaded");
                    Ok(())
                })
            })
        });
        clear(&folder);
    }

    #[test]
    fn a_skipped_version_is_not_told_again_and_a_later_one_is() {
        let folder = folder("skipped");
        let place = folder.clone();
        headless(async move |cx| {
            let (_model, updates) = cx.update(|cx| started(&place, cx));
            let found = |version: &str, asked: bool, cx: &mut gpui::AsyncApp| {
                cx.update(|cx| {
                    updates.update(cx, |updates, cx| updates.answered(Ok(Some(release(version))), asked, cx));
                    updates.read(cx).found(cx).map(|known| known.version.clone())
                })
            };
            let state = |cx: &mut gpui::AsyncApp| cx.update(|cx| updates.read(cx).state(cx));
            check!(found("9.0.0", false, cx).as_deref() == Some("9.0.0"), "it is not told");
            cx.update(|cx| updates.update(cx, |updates, cx| updates.skip(cx)));
            check!(found("9.0.0", false, cx).is_none(), "it is told again");
            // Nobody hears that this one is the latest when there is a newer one that he did not want.
            check!(state(cx) == fill("model.update.skipped", &[("version", "9.0.0")]), "{}", state(cx));
            check!(
                found("9.0.1", false, cx).is_some() && found("9.0.0", true, cx).is_some(),
                "a later one, or one that was asked for, is hidden"
            );
            cx.update(|cx| updates.update(cx, |updates, cx| updates.skip(cx)));
            check!(cx.update(|cx| updates.read(cx).found(cx).is_none()), "one that was asked for and is not wanted either stays");
            // No answer is told only to who asked.
            let told = |asked: bool, cx: &mut gpui::AsyncApp| {
                cx.update(|cx| {
                    updates.update(cx, |updates, cx| {
                        updates.answered(Ok(None), asked, cx);
                        updates.answered(Err("no".into()), asked, cx);
                        updates.state(cx)
                    })
                })
            };
            check!(told(true, cx) == t("model.update.trouble") && told(false, cx) == t("model.update.none"), "the wrong sentence");
            Ok(())
        });
        clear(&folder);
    }

    #[test]
    fn a_version_is_known_after_a_restart_and_told_once_a_day() {
        let folder = folder("known");
        let place = folder.clone();
        headless(async move |cx| {
            let (model, updates) = cx.update(|cx| started(&place, cx));
            cx.update(|cx| {
                updates.update(cx, |updates, cx| updates.answered(Ok(Some(release("9.0.0"))), false, cx));
                check!(updates.read(cx).news(cx).is_some(), "the library does not tell it");
                updates.update(cx, |updates, cx| updates.later(cx));
                check!(updates.read(cx).news(cx).is_none(), "the library tells it although somebody said later");
                check!(updates.read(cx).found(cx).is_some(), "the page of the program has forgotten it");
                model.read(cx).library().flush();
                Ok(())
            })?;
            drop((model, updates));
            let (_model, updates) = cx.update(|cx| started(&place, cx));
            cx.update(|cx| {
                let found = updates.read(cx).found(cx).cloned();
                check!(found.as_ref().is_some_and(|known| known.url.ends_with("/9.0.0") && known.notes.len() == NOTES), "{found:?}");
                check!(updates.read(cx).news(cx).is_none(), "later was forgotten with the start");
                // A day later, and for who wants to hear of no version.
                prefs::change(cx, |prefs| prefs.updates.later_at -= DAY);
                check!(updates.read(cx).news(cx).is_some(), "it is never told again");
                prefs::change(cx, |prefs| prefs.updates.check = false);
                check!(updates.read(cx).news(cx).is_none(), "it is told to who does not want that");
                // This program is that version now.
                prefs::change(cx, |prefs| prefs.updates.known = Some(NewVersion { version: VERSION.into(), ..NewVersion::default() }));
                check!(updates.read(cx).found(cx).is_none(), "the program tells of itself");
                Ok(())
            })
        });
        clear(&folder);
    }
}
