//! What only looks like a cloud. On the invented shelf one book is said to lie in Dropbox: whoever wants to see how that is gets it after three
//! seconds, made on the spot, without a sign-in and without a network. The rest is for plays and films without a server, where nobody is
//! there to speak to:
//!
//! - any code signs in after a second; one that begins with `x` is refused, one with `n` finds no network afterwards;
//! - a round takes a second and a half and brings nothing, an upload takes a second.
//!
//! In a play `pretend account in` is signed in to Dropbox at once, and so is every other state of `Account`; `pretend account google in` is the
//! same with Google Drive. `pretend account google none` is a program that was built without the ids of Google, `pretend account google lost` one
//! that has no network to it.
use super::{rounds::Said, *};
use crate::{
    model::{News, arrived, fill::invent},
    ui::{now, rest, since},
};
use gpui::{AppContext as _, WeakEntity};
use std::time::Duration;

const SIGNING: Duration = Duration::from_secs(1);
const ALLOWING: Duration = Duration::from_secs(3);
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
        self.stands(Kind::Dropbox, Account::Checking, None);
        let signing = after(SIGNING, cx, move |this, cx| {
            let dropbox = this.side_mut(Kind::Dropbox);
            dropbox.signing = None;
            dropbox.health.alone = first == Some('n');
            match first {
                Some('x') => this.stands(Kind::Dropbox, Account::Refused, Some(t("cloud.trouble.code"))),
                _ => this.signed_in(Kind::Dropbox, cx),
            }
        });
        self.side_mut(Kind::Dropbox).signing = Some(signing);
        cx.notify();
    }

    /// The page of Google opens nowhere in a play: after a while it is as if somebody had allowed it there.
    pub(super) fn play_google(&mut self, cx: &mut Context<Self>) {
        let allowed = after(ALLOWING, cx, |this, cx| {
            this.stands(Kind::Drive, Account::Checking, None);
            let checked = after(SIGNING, cx, |this, cx| this.signed_in(Kind::Drive, cx));
            this.page = Some((None, checked));
        });
        self.page = Some((None, allowed));
        self.stands(Kind::Drive, Account::Asked, None);
        cx.notify();
    }

    pub(super) fn play_round(&self, clouds: Vec<Kind>, asked: bool, cx: &mut Context<Self>) -> Task<()> {
        after(ROUND, cx, move |this, cx| {
            let how = |cloud: Kind| -> Said {
                let alone = this.side(cloud).health.alone;
                (cloud, alone.then(|| words::sentence(&cloud.trouble(Code::Offline))))
            };
            let said = clouds.into_iter().map(how).collect();
            this.told(said, News::default(), asked, cx);
        })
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
                let id = invent(&away.ok_or(Code::Inner)?, of.shelf(), of.folder())?;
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

    pub(super) fn play_send(&mut self, book: usize, cloud: Kind, cx: &mut Context<Self>) {
        let going = after(SENDING, cx, move |this, cx| {
            this.side_mut(cloud).sending.remove(&book);
            this.sent(book, cloud, cx);
        });
        self.side_mut(cloud).sending.insert(book, going);
        cx.notify();
    }

    /// For plays: this state at once. With a server that is a true sign-in, and everything follows that follows one. Whoever is signed in there
    /// stays it, and only a round begins: signing out would count the pages that still wait for an answer of the others.
    pub fn pretend(&mut self, cloud: Kind, account: Account, cx: &mut Context<Self>) {
        self.side_mut(cloud).hidden = false;
        if account == Account::In && self.side(cloud).is_in() && !self.is_played(cx) {
            return self.exchange(cx);
        }
        self.leave(cloud, cx);
        if account == Account::In && !self.is_played(cx) {
            return self.signed_in(cloud, cx);
        }
        let key = with(cloud, &prefs(cx).cloud).key().to_owned();
        let side = self.side_mut(cloud);
        side.account = account;
        // Whoever has to sign in again was in before.
        side.kept.signed = matches!(account, Account::In | Account::Refused).then_some(key);
        self.journal = Rc::new([]);
        if account == Account::In {
            self.side_mut(cloud).kept.exchanged = Some(clock::unix());
            self.write(t("cloud.journal.round"), cx);
        }
        cx.notify();
    }

    /// For plays: this cloud does not answer.
    pub fn pretend_lost(&mut self, cloud: Kind, cx: &mut Context<Self>) {
        self.pretend(cloud, Account::In, cx);
        let side = self.side_mut(cloud);
        side.health.alone = true;
        side.health.went_wrong(std::time::Instant::now());
        side.trouble = Some(words::sentence(&cloud.trouble(Code::Offline)).0);
        cx.notify();
    }

    /// For plays: a program that does not know this cloud.
    pub fn pretend_none(&mut self, cloud: Kind, cx: &mut Context<Self>) {
        self.leave(cloud, cx);
        self.side_mut(cloud).hidden = true;
        self.journal = Rc::new([]);
        cx.notify();
    }
}
