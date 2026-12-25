//! Dropbox and Google Drive side by side, against the stand-ins of the core for both. What must not happen comes first: a page that counts
//! after one of them has answered, a cloud that is believed to have what only the other one has, and one that hangs and takes the other with it.
use super::{
    tests::{Phone, Stage, folder, index},
    *,
};
use crate::{
    model::{Away, State},
    samples::{check, clear, headless},
};
use gpui::AsyncApp;
use orbit_core::books::golden;
use std::{
    fs,
    time::{Duration, Instant},
};

const DROPBOX: Kind = Kind::Dropbox;
const DRIVE: Kind = Kind::Drive;
/// In the first line of every request to Google Drive.
const ANY: &str = "drive/v3";

/// The place of the only book in a progress file.
fn place_in(file: &[u8]) -> Option<(u64, u64)> {
    let all: serde_json::Value = serde_json::from_slice(file).ok()?;
    let place = all["progress"].as_array()?.first()?.clone();
    Some((place["chapter"].as_u64()?, place["offset"].as_u64()?))
}

impl Stage {
    /// Somebody is signed in to both, and both were heard.
    async fn both(&self, cx: &mut AsyncApp) -> bool {
        Kind::ALL.into_iter().for_each(|cloud| self.cloud(cx, |here, cx| here.pretend(cloud, Account::In, cx)));
        self.rest(cx).await && self.cloud(cx, |cloud, _| cloud.sides.iter().all(|side| side.is_in() && side.kept.exchanged.is_some()))
    }

    /// Until no round goes on.
    async fn rest(&self, cx: &mut AsyncApp) -> bool {
        self.until(cx, |cloud, _| !cloud.busy()).await
    }

    /// A round with all clouds, to its end.
    async fn round(&self, cx: &mut AsyncApp) -> bool {
        self.rest(cx).await && {
            self.cloud(cx, |cloud, cx| cloud.exchange(cx));
            self.rest(cx).await
        }
    }

    /// Where the only book stands in the file of this computer in that cloud.
    fn there(&self, cloud: Kind, cx: &mut AsyncApp) -> Option<(u64, u64)> {
        match cloud {
            Kind::Dropbox => place_in(&fs::read(self.folder.join("there/Apps/Books/orbit-progress-v1.json")).ok()?),
            Kind::Drive => {
                let library = cx.update(|cx| self.model.read(cx).library());
                let name = format!("orbit-progress-v1.{}.json", lock(library.shelf()).device());
                place_in(&self.google.lock().named(&name).first()?.bytes)
            }
        }
    }

    /// A book that lies open at (1, 2); its id.
    async fn open_book(&self, cx: &mut AsyncApp) -> String {
        let file = self.folder.join("golden.epub");
        fs::write(&file, golden::epub()).unwrap();
        cx.update(|cx| self.model.update(cx, |model, cx| model.bring(&file, cx))).await;
        self.cloud(cx, |cloud, cx| cloud.present(true, true, cx));
        cx.update(|cx| {
            self.model.update(cx, |model, cx| {
                model.open(0, cx);
                model.go(0, (1, 2).into(), cx);
                model.shelf().books[0].id.clone()
            })
        })
    }

    fn go(&self, chapter: usize, offset: usize, cx: &mut AsyncApp) {
        cx.update(|cx| self.model.update(cx, |model, cx| model.go(0, (chapter, offset).into(), cx)));
    }

    /// Pages that wait for an answer.
    fn waiting(&self, cx: &mut AsyncApp) -> usize {
        let library = cx.update(|cx| self.model.read(cx).library());
        library.flush();
        lock(library.shelf()).unsure_pages().len()
    }
}

impl Phone {
    /// It has the book too, and reads on there.
    fn reads(&self, id: &str, chapter: usize, offset: usize) {
        lock(&self.shelf).add("golden.epub", &golden::epub()).unwrap();
        self.exchange();
        // Places are told apart by the second.
        std::thread::sleep(Duration::from_millis(1100));
        lock(&self.shelf).set_position(id, chapter, offset).unwrap();
        self.exchange();
        std::thread::sleep(Duration::from_millis(1100));
    }
}

async fn wait(ms: u64, cx: &mut AsyncApp) {
    cx.background_executor().timer(Duration::from_millis(ms)).await;
}

/// The phone knows Google alone and has read on. Then a page is turned here while only Dropbox answers. If it counted now it would be the
/// latest place, and the chapters that were read on the phone would be lost.
#[test]
fn a_page_counts_only_after_both_have_answered() {
    let folder = folder("both-answer");
    let place = folder.clone();
    headless(async move |cx| {
        let stage = Stage::new(place, cx);
        let id = stage.open_book(cx).await;
        check!(stage.both(cx).await, "not signed in to both: {:?}", stage.lines(cx));
        let phone = stage.device("phone", DRIVE);
        phone.reads(&id, 2, 9);
        // Google does not answer any more, and somebody turns a page here.
        stage.google.lock().trouble = Some(ANY.into());
        stage.go(1, 3, cx);
        for _ in 0..2 {
            check!(stage.round(cx).await, "a round without an end");
            let trouble = Kind::ALL.map(|cloud| stage.cloud(cx, |here, _| here.trouble(cloud).is_some()));
            check!(trouble == [false, true], "{trouble:?} {:?}", stage.lines(cx));
            check!(stage.waiting(cx) == 1, "the page counts, though only Dropbox has answered");
        }
        check!(cx.update(|cx| stage.model.read(cx).elsewhere(0)).is_none(), "nobody could know of the phone");
        // It does again: the page has not won, somebody is asked.
        stage.google.lock().trouble = None;
        check!(stage.round(cx).await, "a round without an end");
        let asked = cx.update(|cx| stage.model.read(cx).elsewhere(0));
        check!(asked.is_some_and(|there| there.place == (2, 9).into()), "asked about {asked:?}; {:?}", stage.lines(cx));
        // What came from Google is in Dropbox at the end of the same round.
        check!(Kind::ALL.map(|cloud| stage.there(cloud, cx)) == [Some((2, 9)); 2], "{:?}", Kind::ALL.map(|cloud| stage.there(cloud, cx)));
        // He stays where he is: now everybody was asked, and both hear of it.
        cx.update(|cx| stage.model.update(cx, |model, cx| model.answer(0, false, cx)));
        check!(stage.round(cx).await && stage.waiting(cx) == 0, "the page waits for ever");
        check!(Kind::ALL.map(|cloud| stage.there(cloud, cx)) == [Some((1, 3)); 2], "{:?}", Kind::ALL.map(|cloud| stage.there(cloud, cx)));
        phone.exchange();
        check!(phone.place(&id) == Some((1, 3)), "the phone is at {:?}", phone.place(&id));
        Ok(())
    });
    clear(&folder);
}

/// One reads in Google, the other in Dropbox. Two rounds would ask twice about one book.
#[test]
fn two_devices_in_two_clouds_make_one_question_about_the_latest_place() {
    let folder = folder("one-question");
    let place = folder.clone();
    headless(async move |cx| {
        let stage = Stage::new(place, cx);
        let id = stage.open_book(cx).await;
        check!(stage.both(cx).await, "not signed in to both: {:?}", stage.lines(cx));
        stage.cloud(cx, |cloud, cx| cloud.present(false, false, cx));
        check!(stage.rest(cx).await, "a round without an end");
        let (phone, tablet) = (stage.device("phone", DRIVE), stage.device("tablet", DROPBOX));
        phone.reads(&id, 2, 9);
        tablet.reads(&id, 2, 5);
        let before = stage.lines(cx).iter().filter(|line| line.contains("Golden EPUB")).count();
        // He comes back to the book.
        stage.cloud(cx, |cloud, cx| cloud.present(true, true, cx));
        check!(stage.until(cx, |cloud, model| model.elsewhere(0).is_some() && !cloud.busy()).await, "nobody is asked");
        let asked = cx.update(|cx| stage.model.read(cx).elsewhere(0)).unwrap();
        check!(asked.place == (2, 5).into(), "{asked:?}");
        let lines = stage.lines(cx).iter().filter(|line| line.contains("Golden EPUB")).count() - before;
        check!(lines == 1, "{lines} lines about one book: {:?}", stage.lines(cx));
        // And the two hear of each other, though they have no cloud in common.
        phone.exchange();
        check!(phone.place(&id) == Some((2, 5)), "the phone is at {:?}", phone.place(&id));
        Ok(())
    });
    clear(&folder);
}

#[test]
fn one_cloud_is_dead_for_an_hour_and_the_other_hears_of_every_page() {
    let folder = folder("dead");
    let place = folder.clone();
    headless(async move |cx| {
        let stage = Stage::new(place, cx);
        stage.open_book(cx).await;
        check!(stage.both(cx).await, "not signed in to both: {:?}", stage.lines(cx));
        stage.google.lock().trouble = Some(ANY.into());
        for _ in 0..5 {
            check!(stage.round(cx).await, "a round without an end");
        }
        // It is as if that had begun an hour ago.
        stage.cloud(cx, |cloud, _| {
            let hour = Instant::now().checked_sub(Duration::from_secs(3600)).unwrap_or_else(Instant::now);
            let health = &mut cloud.side_mut(DRIVE).health;
            (health.since, health.heard) = (Some(hour), None);
        });
        // The list of the books is another matter: it is asked for once, and not by a round.
        let questions = |stage: &Stage| stage.google.lock().count("orbit-progress");
        let (asked, uploads) = (questions(&stage), stage.server.lock().progress_uploads);
        let begun = Instant::now();
        for offset in 3..6 {
            stage.go(1, offset, cx);
            wait(300, cx).await;
            check!(stage.cloud(cx, |cloud, _| !cloud.busy()), "a round at once, because nobody has heard Google for an hour");
        }
        while stage.there(DROPBOX, cx) != Some((1, 5)) {
            let health = |cloud: &mut Cloud, _: &mut Context<Cloud>| {
                let of = |side: &Side| side.health.due.map(|due| (due.soft, due.at.saturating_duration_since(Instant::now())));
                (cloud.busy(), cloud.sides.each_ref().map(of))
            };
            let time = begun.elapsed();
            check!(time < Duration::from_secs(9), "after {time:?} {:?}, {:?}", stage.there(DROPBOX, cx), stage.cloud(cx, health));
            wait(50, cx).await;
        }
        check!(stage.rest(cx).await, "a round without an end");
        let (asked, rounds) = (questions(&stage) - asked, stage.server.lock().progress_uploads - uploads);
        check!((asked, rounds) == (0, 1), "{asked} questions to a cloud that rests, {rounds} rounds for three pages");
        // Its trouble stands in the journal once, and the next thing that is said of the round is not that all is well.
        let trouble = stage.cloud(cx, |cloud, _| cloud.trouble(DRIVE)).unwrap_or_default();
        let lines = stage.lines(cx);
        check!(lines[0] == trouble.as_ref() && lines.iter().filter(|line| **line == trouble.as_ref()).count() == 1, "{lines:?}");
        // The button asks everybody. The one that is back is named, and has what was read meanwhile.
        stage.google.lock().trouble = None;
        check!(stage.round(cx).await, "a round without an end");
        check!(stage.lines(cx)[0] == fill_of(DRIVE, "cloud.journal.again.of", &[]).as_ref(), "{:?}", stage.lines(cx));
        check!(stage.there(DRIVE, cx) == Some((1, 5)) && stage.waiting(cx) == 0, "Google has {:?}", stage.there(DRIVE, cx));
        Ok(())
    });
    clear(&folder);
}

/// After Dropbox has everything, the program must not believe that Google has it too.
#[test]
fn what_only_one_cloud_has_heard_is_told_to_the_other_when_the_window_closes() {
    let folder = folder("owes");
    let place = folder.clone();
    headless(async move |cx| {
        let mut stage = Stage::new(place, cx);
        stage.open_book(cx).await;
        check!(stage.both(cx).await, "not signed in to both: {:?}", stage.lines(cx));
        stage.google.lock().trouble = Some(ANY.into());
        stage.go(2, 3, cx);
        check!(stage.round(cx).await && stage.there(DROPBOX, cx) == Some((2, 3)), "Dropbox has {:?}", stage.there(DROPBOX, cx));
        check!(stage.there(DRIVE, cx) == Some((1, 2)), "Google has {:?}", stage.there(DRIVE, cx));
        // The next day the window is opened and closed at once.
        stage.google.lock().trouble = None;
        stage.restart(cx);
        check!(stage.cloud(cx, |cloud, _| cloud.connected()) == Kind::ALL, "nobody is signed in any more");
        stage.cloud(cx, |cloud, cx| cloud.goodbye(cx)).await;
        check!(stage.there(DRIVE, cx) == Some((2, 3)), "Google has {:?}", stage.there(DRIVE, cx));
        // With nothing to say there is nothing to wait for.
        let asked = stage.google.lock().asked.len();
        stage.cloud(cx, |cloud, cx| cloud.goodbye(cx)).await;
        check!(stage.google.lock().asked.len() == asked, "Google is asked for nothing");
        Ok(())
    });
    clear(&folder);
}

#[test]
fn a_cloud_that_hangs_takes_the_last_seconds_from_nobody() {
    let folder = folder("hangs");
    let place = folder.clone();
    headless(async move |cx| {
        let mut stage = Stage::new(place, cx);
        stage.open_book(cx).await;
        check!(stage.both(cx).await, "not signed in to both: {:?}", stage.lines(cx));
        for (cloud, other, offset) in [(DRIVE, DROPBOX, 3), (DROPBOX, DRIVE, 5)] {
            // Up to this moment all was well with both of them.
            stage.go(2, offset, cx);
            lock(&stage.holds).push(cloud);
            let begun = Instant::now();
            stage.cloud(cx, |cloud, cx| cloud.goodbye(cx)).await;
            let time = begun.elapsed();
            check!(stage.there(other, cx) == Some((2, offset as u64)), "{cloud:?} hangs, {other:?} has {:?}", stage.there(other, cx));
            check!(time < Duration::from_millis(8500), "{cloud:?} hangs, and the program stays for {time:?}");
            lock(&stage.holds).clear();
            stage.restart(cx);
            check!(stage.round(cx).await && stage.there(cloud, cx) == Some((2, offset as u64)), "{cloud:?} does not hear of it afterwards");
        }
        // One of which it is known that it does not answer is not even asked.
        stage.google.lock().trouble = Some(ANY.into());
        check!(stage.round(cx).await, "a round without an end");
        lock(&stage.holds).push(DRIVE);
        stage.go(2, 7, cx);
        let begun = Instant::now();
        stage.cloud(cx, |cloud, cx| cloud.goodbye(cx)).await;
        let time = begun.elapsed();
        check!(stage.there(DROPBOX, cx) == Some((2, 7)) && time < Duration::from_secs(3), "{:?} after {time:?}", stage.there(DROPBOX, cx));
        lock(&stage.holds).clear();
        Ok(())
    });
    clear(&folder);
}

#[test]
fn a_book_in_both_clouds_is_one_and_stays_until_it_is_gone_from_both() {
    let folder = folder("in-both");
    let place = folder.clone();
    headless(async move |cx| {
        let stage = Stage::new(place, cx);
        stage.lay("golden.epub", &golden::epub());
        let id = stage.google.lock().put("Another name.epub", &golden::epub(), &[("orbit", "book")]);
        stage.google.lock().put("golden.txt", &golden::txt(), &[("orbit", "book")]);
        check!(stage.both(cx).await, "not signed in to both: {:?}", stage.lines(cx));
        let (both, drive) = (Away::of(Kind::ALL), Away::of([DRIVE]));
        let lies = |model: &Model, title: &str| index(model, title).and_then(|book| model.shelf().books[book].away);
        let all = |_: &Cloud, model: &Model| lies(model, "Golden EPUB") == Some(both) && lies(model, "golden") == Some(drive);
        check!(stage.until(cx, all).await, "{:?}", cx.update(|cx| ["Golden EPUB", "golden"].map(|title| lies(stage.model.read(cx), title))));
        let book = cx.update(|cx| index(stage.model.read(cx), "Golden EPUB")).unwrap();
        check!(cx.update(|cx| stage.model.read(cx).shelf().books.len()) == 2, "a book stands there twice");
        // Out of one, then out of the other.
        fs::remove_file(stage.folder.join("there/Apps/Books/golden.epub")).unwrap();
        stage.cloud(cx, |cloud, cx| cloud.look(cx));
        check!(stage.until(cx, |_, model| model.shelf().books[book].away == Some(drive)).await, "it still lies in Dropbox");
        stage.google.lock().files.get_mut(&id).unwrap().trashed = true;
        stage.cloud(cx, |cloud, cx| cloud.look(cx));
        check!(stage.until(cx, |_, model| model.shelf().books[book].state == State::Gone).await, "it is still there");
        Ok(())
    });
    clear(&folder);
}

#[test]
fn the_list_of_one_cloud_does_not_wait_for_that_of_the_other() {
    let folder = folder("lists");
    let place = folder.clone();
    headless(async move |cx| {
        let stage = Stage::new(place, cx);
        stage.google.lock().put("golden.txt", &golden::txt(), &[("orbit", "book")]);
        check!(stage.both(cx).await, "not signed in to both: {:?}", stage.lines(cx));
        check!(stage.until(cx, |_, model| index(model, "golden").is_some()).await, "no book from Google");
        check!(stage.until(cx, |cloud, _| cloud.sides.iter().all(|side| !side.look.is_looking())).await, "a look without an end");
        lock(&stage.holds).push(DRIVE);
        stage.lay("golden.epub", &golden::epub());
        let begun = Instant::now();
        stage.cloud(cx, |cloud, cx| cloud.look(cx));
        check!(stage.until(cx, |_, model| index(model, "Golden EPUB").is_some()).await, "no book from Dropbox");
        check!(begun.elapsed() < Duration::from_secs(6), "it took {:?}", begun.elapsed());
        // Once more, though the first look into Google has not come back; and what lies there is not lost.
        stage.lay("golden.fb2", &golden::fb2());
        stage.cloud(cx, |cloud, cx| cloud.look(cx));
        check!(stage.until(cx, |_, model| index(model, "Golden FB2").is_some()).await, "no second book from Dropbox");
        let there = cx.update(|cx| index(stage.model.read(cx), "golden").map(|book| stage.model.read(cx).shelf().books[book].away));
        check!(there == Some(Some(Away::of([DRIVE]))), "{there:?}");
        lock(&stage.holds).clear();
        Ok(())
    });
    clear(&folder);
}

#[test]
fn a_download_goes_over_to_the_other_cloud_before_anybody_hears_a_sentence() {
    let folder = folder("over");
    let place = folder.clone();
    headless(async move |cx| {
        let stage = Stage::new(place, cx);
        let files = [("one.epub", golden::epub()), ("two.fb2", golden::fb2()), ("three.txt", golden::txt())];
        for (name, bytes) in &files {
            stage.lay(name, bytes);
            stage.google.lock().put(name, bytes, &[("orbit", "book")]);
        }
        check!(stage.both(cx).await, "not signed in to both: {:?}", stage.lines(cx));
        let all = |cloud: &Cloud, model: &Model| {
            let lie = model.shelf().books.iter().filter(|book| book.away == Some(Away::of(Kind::ALL))).count();
            lie == 3 && cloud.sides.iter().all(|side| !side.look.is_looking())
        };
        check!(stage.until(cx, all).await, "the books are not in both");
        let at = |title: &str, cx: &mut AsyncApp| cx.update(|cx| index(stage.model.read(cx), title)).unwrap();
        let (one, two, three) = (at("Golden EPUB", cx), at("Golden FB2", cx), at("three", cx));
        let failed = |stage: &Stage| stage.told.borrow().iter().any(|event| matches!(event, CloudEvent::Failed(_)));

        // Dropbox is asked first, and has trouble with this file.
        stage.server.lock().trouble = Some("one.epub".into());
        stage.cloud(cx, |cloud, cx| cloud.fetch(one, cx));
        check!(stage.until(cx, |cloud, model| model.shelf().books[one].here() && cloud.fetching(one).is_none()).await, "it does not come");
        check!(!failed(&stage) && stage.told.borrow().contains(&CloudEvent::Here(one)), "{:?}", stage.told.borrow());
        // It is known not to answer: the other one is asked first.
        stage.cloud(cx, |cloud, _| cloud.side_mut(DROPBOX).trouble = Some("no network".into()));
        let away = cx.update(|cx| stage.model.read(cx).away(two)).unwrap();
        check!(stage.cloud(cx, |cloud, _| cloud.givers(&away)) == [DRIVE, DROPBOX], "the order does not follow the trouble");
        stage.cloud(cx, |cloud, _| cloud.side_mut(DROPBOX).trouble = None);
        // None of them gives it: the sentence is about the first.
        stage.server.lock().trouble = Some("two.fb2".into());
        stage.google.lock().trouble = Some("alt=media".into());
        stage.cloud(cx, |cloud, cx| cloud.fetch(two, cx));
        check!(stage.until(cx, |cloud, _| cloud.fetching(two).is_none()).await && failed(&stage), "{:?}", stage.told.borrow());
        let said = stage.told.borrow().iter().rev().find(|event| matches!(event, CloudEvent::Failed(_))).cloned();
        check!(said == Some(CloudEvent::Failed(fill_of(DROPBOX, "cloud.trouble.later", &[]))), "{said:?}");
        (stage.server.lock().trouble, stage.google.lock().trouble) = (None, None);

        // Without a sign-in to one the book comes from the other, and only without both somebody is asked who he is.
        stage.cloud(cx, |cloud, cx| cloud.leave(DROPBOX, cx));
        check!(stage.cloud(cx, |cloud, cx| cloud.asks_who(three, cx)).is_none(), "Google can be asked");
        stage.cloud(cx, |cloud, cx| cloud.fetch(three, cx));
        check!(stage.until(cx, |_, model| model.shelf().books[three].here()).await, "it does not come from Google");
        stage.cloud(cx, |cloud, cx| cloud.leave(DRIVE, cx));
        check!(stage.cloud(cx, |cloud, cx| cloud.asks_who(two, cx)) == Some(DROPBOX), "nobody asks for a sign-in");
        Ok(())
    });
    clear(&folder);
}

#[test]
fn a_book_goes_to_the_cloud_that_is_wanted_and_to_no_other() {
    let folder = folder("send-one");
    let place = folder.clone();
    headless(async move |cx| {
        let stage = Stage::new(place, cx);
        stage.open_book(cx).await;
        check!(stage.both(cx).await, "not signed in to both: {:?}", stage.lines(cx));
        stage.cloud(cx, |cloud, cx| cloud.send(0, DRIVE, cx));
        check!(Kind::ALL.map(|cloud| stage.cloud(cx, |here, _| here.sending(0, cloud))) == [false, true], "it goes somewhere else");
        check!(stage.until(cx, |cloud, _| !cloud.sending(0, DRIVE)).await, "it is sent for ever");
        check!(stage.told.borrow().contains(&CloudEvent::Sent(0, DRIVE)), "{:?}", stage.told.borrow());
        let is_there = |cloud: Kind| move |here: &mut Cloud, cx: &mut Context<Cloud>| here.is_there(0, cloud, cx);
        let begun = Instant::now();
        while !stage.cloud(cx, is_there(DRIVE)) {
            check!(begun.elapsed() < Duration::from_secs(9), "nobody has seen that it is there");
            wait(20, cx).await;
        }
        check!(!stage.cloud(cx, is_there(DROPBOX)) && !stage.folder.join("there/Apps/Books/golden.epub").exists(), "it is in Dropbox too");
        check!(stage.google.lock().named("golden.epub").len() == 1, "{} files", stage.google.lock().named("golden.epub").len());
        Ok(())
    });
    clear(&folder);
}

#[test]
fn signing_out_of_one_leaves_the_other_its_round_and_takes_nothing_back_at_google() {
    let folder = folder("leave-one");
    let place = folder.clone();
    headless(async move |cx| {
        let stage = Stage::new(place, cx);
        stage.open_book(cx).await;
        check!(stage.both(cx).await, "not signed in to both: {:?}", stage.lines(cx));
        stage.go(1, 5, cx);
        lock(&stage.holds).push(DROPBOX);
        stage.cloud(cx, |cloud, cx| cloud.exchange(cx));
        wait(400, cx).await;
        stage.cloud(cx, |cloud, cx| cloud.leave(DRIVE, cx));
        check!(stage.cloud(cx, |cloud, _| cloud.busy()), "the round is thrown away");
        // Pages go on waiting for the one that is left.
        stage.go(1, 6, cx);
        check!(stage.waiting(cx) == 1, "the page counts though nobody was asked");
        lock(&stage.holds).clear();
        check!(stage.round(cx).await && stage.waiting(cx) == 0, "{:?}", stage.lines(cx));
        let states = Kind::ALL.map(|cloud| stage.cloud(cx, |here, _| (here.account(cloud), here.trouble(cloud))));
        check!(states == [(Account::In, None), (Account::Out, None)], "{states:?} {:?}", stage.lines(cx));
        check!(stage.there(DROPBOX, cx) == Some((1, 6)), "Dropbox has {:?}", stage.there(DROPBOX, cx));
        // The grant holds for the phone too: nobody may take it back from here.
        let asked = stage.google.lock().asked.clone();
        check!(!asked.iter().any(|line| line.contains("revoke")), "{asked:?}");
        // What was told there is forgotten: whoever signs in next may have another account.
        let library = cx.update(|cx| stage.model.read(cx).library());
        let begun = Instant::now();
        while !lock(library.shelf()).owes(DRIVE) {
            check!(begun.elapsed() < Duration::from_secs(9), "the shelf believes that Google has everything");
            wait(20, cx).await;
        }
        // Nobody is left: now every page counts.
        stage.cloud(cx, |cloud, cx| cloud.leave(DROPBOX, cx));
        stage.go(1, 7, cx);
        check!(stage.waiting(cx) == 0 && stage.cloud(cx, |cloud, _| cloud.connected()).is_empty(), "a page waits for nobody");
        Ok(())
    });
    clear(&folder);
}

#[test]
fn a_cloud_that_wants_a_new_sign_in_is_waited_for_and_the_other_goes_on() {
    let folder = folder("refused");
    let place = folder.clone();
    headless(async move |cx| {
        let stage = Stage::new(place, cx);
        stage.open_book(cx).await;
        check!(stage.both(cx).await, "not signed in to both: {:?}", stage.lines(cx));
        stage.google.lock().signed_out = true;
        stage.google.lock().expire_tokens();
        stage.go(2, 3, cx);
        check!(stage.round(cx).await, "a round without an end");
        let accounts = Kind::ALL.map(|cloud| stage.cloud(cx, |here, _| here.account(cloud)));
        check!(accounts == [Account::In, Account::Refused], "{accounts:?}");
        let sign = stage.cloud(cx, |cloud, _| cloud.sign());
        check!(sign.calls && !sign.tick && sign.words == fill_of(DRIVE, "sync.refused.of", &[]), "{sign:?}");
        check!(stage.there(DROPBOX, cx) == Some((2, 3)) && stage.waiting(cx) == 1, "{} pages wait", stage.waiting(cx));
        // He signs in again.
        stage.google.lock().signed_out = false;
        stage.cloud(cx, |cloud, cx| cloud.signed_in(DRIVE, cx));
        check!(stage.rest(cx).await && stage.waiting(cx) == 0, "the page waits for ever");
        check!(stage.there(DRIVE, cx) == Some((2, 3)), "Google has {:?}", stage.there(DRIVE, cx));
        check!(stage.told.borrow().contains(&CloudEvent::SignedIn(DRIVE)), "{:?}", stage.told.borrow());
        Ok(())
    });
    clear(&folder);
}

#[test]
fn what_0_7_1_has_kept_is_that_of_dropbox() {
    let old = r#"{"signed":"key","exchanged":1766500000,"root":"/Apps/Books","journal":[[1766500000,"a line"]]}"#;
    let kept: Kept = serde_json::from_str(old).unwrap();
    let dropbox = KeptSide { signed: Some("key".into()), exchanged: Some(1_766_500_000), root: "/Apps/Books".into() };
    assert_eq!((&kept.dropbox, &kept.google), (&dropbox, &KeptSide::default()));
    assert_eq!(kept.journal, [(1_766_500_000, "a line".to_owned())]);
    // And that version finds its own again.
    let new = serde_json::to_value(&kept).unwrap();
    assert_eq!((&new["signed"], &new["root"], &new["google"]["signed"]), (&"key".into(), &"/Apps/Books".into(), &serde_json::Value::Null));
    assert_eq!(serde_json::from_value::<Kept>(new).unwrap(), kept);
    assert_eq!(serde_json::from_str::<Kept>("{}").unwrap(), Kept::default());
}

#[test]
fn without_its_ids_there_is_no_google() {
    let ids = |id: &str, secret: &str| drive::Config { client_id: id.into(), client_secret: secret.into(), test_server: None };
    assert!(is_known(&With::Drive(ids("id", "secret"))));
    assert!(![ids("", ""), ids("id", ""), ids("", "secret")].into_iter().any(|config| is_known(&With::Drive(config))));
    // A trial with a server needs none, and never comes out with those of the build.
    let set = CloudPrefs { test_server: Some("http://127.0.0.1:9".into()), ..CloudPrefs::default() };
    assert_eq!((google(&set).client_id.as_str(), google(&set).test_server.is_some()), ("mock", true));
}

/// The few words in the bar of the window, for every state of two clouds.
#[test]
fn the_bar_of_the_window_names_the_cloud_that_needs_somebody() {
    let folder = folder("sign");
    let place = folder.clone();
    headless(async move |cx| {
        let stage = Stage::alone(&place, CloudPrefs::default(), cx);
        let sign = |cx: &mut AsyncApp| stage.cloud(cx, |cloud, _| cloud.sign());
        let act = |cx: &mut AsyncApp, act: fn(&mut Cloud, &mut Context<Cloud>)| stage.cloud(cx, act);
        check!(sign(cx).words == t("cloud.none") && !sign(cx).calls && !sign(cx).tick, "nobody: {:?}", sign(cx));
        // A program without the ids of Google speaks as before.
        act(cx, |cloud, cx| cloud.pretend_none(DRIVE, cx));
        check!(sign(cx).words == fill_of(DROPBOX, "cloud.out", &[]), "Dropbox alone: {:?}", sign(cx));
        check!(stage.cloud(cx, |cloud, _| cloud.offered()) == [DROPBOX], "Google is offered");
        act(cx, |cloud, cx| cloud.pretend(DRIVE, Account::Asked, cx));
        check!(sign(cx).words == t("cloud.asked.answer"), "asked: {:?}", sign(cx));
        // One of them.
        act(cx, |cloud, cx| cloud.pretend(DRIVE, Account::In, cx));
        let (one, times) = (sign(cx), stage.cloud(cx, |cloud, _| cloud.side(DRIVE).kept.exchanged).unwrap());
        check!(one.words == last(times) && one.tick && !one.calls, "one: {one:?}");
        act(cx, |cloud, cx| cloud.pretend_lost(DRIVE, cx));
        check!(sign(cx).words == t("sync.trouble") && sign(cx).calls && !sign(cx).tick, "one in trouble: {:?}", sign(cx));
        // Both: the older time, and the name of the one that is in trouble.
        for cloud in Kind::ALL {
            stage.cloud(cx, |here, cx| here.pretend(cloud, Account::In, cx));
        }
        stage.cloud(cx, |cloud, _| cloud.side_mut(DROPBOX).kept.exchanged = Some(times - 40 * 86_400));
        check!(sign(cx).words == last(times - 40 * 86_400) && sign(cx).tick, "both: {:?}", sign(cx));
        act(cx, |cloud, cx| cloud.pretend_lost(DRIVE, cx));
        check!(sign(cx).words == fill_of(DRIVE, "sync.trouble.of", &[]), "Google lost: {:?}", sign(cx));
        act(cx, |cloud, cx| cloud.pretend(DROPBOX, Account::Refused, cx));
        check!(sign(cx).words == fill_of(DROPBOX, "sync.refused.of", &[]), "and Dropbox refused: {:?}", sign(cx));
        act(cx, |cloud, cx| cloud.pretend(DRIVE, Account::Refused, cx));
        check!(sign(cx).words == t("sync.refused"), "both refused: {:?}", sign(cx));
        act(cx, |cloud, cx| cloud.pretend_lost(DRIVE, cx));
        act(cx, |cloud, cx| cloud.pretend_lost(DROPBOX, cx));
        check!(sign(cx).words == t("sync.trouble"), "both lost: {:?}", sign(cx));
        Ok(())
    });
    clear(&folder);
}
