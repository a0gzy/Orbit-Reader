//! What only looks like Dropbox. On the invented shelf one book is said to lie there: whoever wants to see how that is gets it after three
//! seconds, made on the spot, without a sign-in and without a network. The rest is for plays and films without a server, where nobody is
//! there to speak to:
//!
//! - any code signs in after a second; one that begins with `x` is refused, one with `n` finds no network afterwards;
//! - a round takes a second and a half and brings nothing, an upload takes a second.
//!
//! `pretend account in` in a play is signed in at once, and so is every other state of `Account`.
use super::*;
use crate::{
    model::{News, arrived, fill::invent},
    ui::{now, rest, since},
};
use gpui::{AppContext as _, WeakEntity};
use std::time::Duration;

const SIGNING: Duration = Duration::from_secs(1);
const ROUND: Duration = Duration::from_millis(1500);
const FETCHING: Duration = Duration::from_secs(3);
const SENDING: Duration = Duration::from_secs(1);

/// Something that happens after a while, unless its task is dropped before.
fn after(time: Duration, cx: &mut Context<Cloud>, then: impl FnOnce(&mut Cloud, &mut Context<Cloud>) + 'static) -> Task<()> {
    cx.spawn(async move |this: WeakEntity<Cloud>, cx| {
        rest(time, cx).await;
        let _ = this.update(cx, |this, cx| {
            then(this, cx);
            cx.notify();
        });
    })
}

impl Cloud {
    /// Nobody is there to speak to: a trial without a server.
    pub(super) fn is_played(&self, cx: &App) -> bool {
        start::is_trial() && server(&prefs(cx).cloud).is_none()
    }

    /// The books that are seen are invented, and lie in no Dropbox: the one that is said to be there is made when somebody wants it.
    pub(super) fn is_invented(&self, cx: &App) -> bool {
        self.model.read(cx).example() && server(&prefs(cx).cloud).is_none()
    }

    pub(super) fn play_code(&mut self, code: &str, cx: &mut Context<Self>) {
        let first = code.chars().next();
        (self.account, self.trouble) = (Account::Checking, None);
        self.signing = Some(after(SIGNING, cx, move |this, cx| {
            this.signing = None;
            if first == Some('x') {
                (this.account, this.trouble) = (Account::Refused, Some(t("cloud.trouble.code")));
                return;
            }
            this.rounds.alone = first == Some('n');
            this.signed_in(cx);
        }));
        cx.notify();
    }

    pub(super) fn play_round(&mut self, asked: bool, cx: &mut Context<Self>) {
        self.rounds.going = Some(after(ROUND, cx, move |this, cx| {
            let trouble = this.rounds.alone.then(|| (t("cloud.trouble.network"), false));
            this.told(trouble, News::default(), asked, cx);
        }));
        cx.notify();
    }

    pub(super) fn play_fetch(&mut self, book: usize, cx: &mut Context<Self>) {
        self.fetching.insert(book, Coming::new());
        cx.spawn(async move |this: WeakEntity<Self>, cx| {
            let begun = now();
            loop {
                rest(Duration::from_millis(40), cx).await;
                let share = (since(begun).as_secs_f32() / FETCHING.as_secs_f32()).min(1.);
                let goes_on = this.update(cx, |this, cx| {
                    cx.notify();
                    this.fetching.get_mut(&book).map(|coming| coming.share = share).is_some()
                });
                match goes_on {
                    Ok(true) if share < 1. => {}
                    Ok(true) => break,
                    _ => return,
                }
            }
            let invented = this.update(cx, |this, cx| {
                let model = this.model.read(cx);
                (model.away(book).filter(|_| model.example()), model.library())
            });
            let Ok((away, library)) = invented else { return };
            let of = library.clone();
            let made = cx.background_spawn(async move {
                let id = invent(&away.ok_or_else(String::new)?, of.shelf(), of.folder())?;
                arrived(of.shelf(), of.folder(), &id)
            });
            let made = made.await;
            let _ = this.update(cx, |this, cx| {
                this.fetching.remove(&book);
                match made {
                    Ok(import) if library.is(&this.model.read(cx).library()) => {
                        let book = this.model.update(cx, |model, cx| model.arrive(import, book, cx));
                        cx.emit(CloudEvent::Here(book));
                    }
                    _ => {
                        let why = t("cloud.trouble.trial");
                        this.write(why.clone(), cx);
                        cx.emit(CloudEvent::Failed(why));
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn play_send(&mut self, book: usize, cx: &mut Context<Self>) {
        let going = after(SENDING, cx, move |this, cx| {
            this.sending.remove(&book);
            this.sent(book, cx);
        });
        self.sending.insert(book, going);
        cx.notify();
    }

    /// For plays: this state at once. With a server that is a true sign-in, and everything follows that follows one. Whoever is signed in there
    /// stays it, and only a round begins: signing out would count the pages that still wait for an answer of the others.
    pub fn pretend(&mut self, account: Account, cx: &mut Context<Self>) {
        if account == Account::In && self.account == Account::In && !self.is_played(cx) {
            return self.exchange(cx);
        }
        self.leave(cx);
        if account == Account::In && !self.is_played(cx) {
            return self.signed_in(cx);
        }
        self.account = account;
        self.journal = Rc::new([]);
        if account == Account::In {
            self.kept.exchanged = Some(clock::unix());
            self.write(t("cloud.journal.round"), cx);
        }
        cx.notify();
    }
}
