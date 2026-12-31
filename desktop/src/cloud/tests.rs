//! The whole part against the stand-ins for the clouds of the core: signing in, rounds, books that are not here, trouble and its end. And the
//! one that speaks to nobody, for plays. Here Dropbox is alone, as it was up to 0.7.1; `two` has both.
use super::{door::Client, *};
use crate::{
    model::{Away, State},
    samples::{check, clear, headless, model},
};
use gpui::{AppContext as _, AsyncApp};
use orbit_core::{books::golden, cloud::Asked, shelf::Shelf};
use std::{
    cell::RefCell,
    fs,
    io::{Read, Write},
    net::{Shutdown, SocketAddr, TcpListener, TcpStream},
    path::Path,
    time::{Duration, Instant},
};

/// The core as a phone with one of these clouds.
pub struct Phone {
    pub shelf: Mutex<Shelf>,
    pub client: Client,
}

impl Phone {
    /// Rounds until one goes through: this program writes the same file.
    pub fn exchange(&self) {
        let asked = Asked { partners: &[self.client.partner()], resting: &[], moon: self.client.dropbox() };
        let done = (0..20).any(|_| orbit_core::cloud::exchange(&self.shelf, &asked, None).complete);
        assert!(done, "the phone cannot exchange");
    }

    /// Where the book with this id stands there.
    pub fn place(&self, id: &str) -> Option<(usize, usize)> {
        lock(&self.shelf).progress(id).map(|place| (place.chapter, place.offset))
    }
}

/// The clouds whose requests get no answer until they are let go: as when somebody between here and there throws them away.
pub type Holds = Arc<Mutex<Vec<Kind>>>;

/// Hands everything on to `there`, but for what goes to a cloud that is held. The first line of a request says to which one a connection goes;
/// each has its own.
fn hand_on(stream: TcpStream, there: SocketAddr, holds: &Holds) -> std::io::Result<()> {
    let other = TcpStream::connect(there)?;
    let (mut back, mut answers) = (stream.try_clone()?, other.try_clone()?);
    std::thread::spawn(move || {
        _ = std::io::copy(&mut answers, &mut back);
        _ = back.shutdown(Shutdown::Both);
    });
    let (mut stream, mut other, mut piece, mut cloud) = (stream, other, [0; 16 * 1024], None);
    loop {
        let count = stream.read(&mut piece)?;
        if count == 0 {
            return other.shutdown(Shutdown::Write);
        }
        let first = String::from_utf8_lossy(&piece[..count.min(64)]).into_owned();
        let to_dropbox = first.split(' ').nth(1).is_some_and(|path| path.starts_with("/2/") || path.starts_with("/oauth2/"));
        let cloud = *cloud.get_or_insert(if to_dropbox { Kind::Dropbox } else { Kind::Drive });
        while lock(holds).contains(&cloud) {
            std::thread::sleep(Duration::from_millis(20));
        }
        other.write_all(&piece[..count])?;
    }
}

/// A program without a window, its clouds and what it has told.
pub struct Stage {
    pub folder: PathBuf,
    pub server: mock::Shared,
    pub google: mock_drive::Shared,
    pub holds: Holds,
    pub set: CloudPrefs,
    pub model: Entity<Model>,
    pub cloud: Entity<Cloud>,
    pub told: Rc<RefCell<Vec<CloudEvent>>>,
}

pub fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("orbit-cloud-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(folder.join("there/Apps/Books")).unwrap();
    folder
}

impl Stage {
    pub fn new(folder: PathBuf, cx: &mut AsyncApp) -> Self {
        let any = || TcpListener::bind("127.0.0.1:0").unwrap();
        let (server, google, holds) = (mock::Shared::default(), mock_drive::Shared::default(), Holds::default());
        let (outer, inner) = (any(), any());
        let (address, there) = (format!("http://{}", outer.local_addr().unwrap()), inner.local_addr().unwrap());
        let (root, state, other) = (folder.join("there"), server.clone(), google.clone());
        std::thread::spawn(move || mock_clouds::serve(root, inner, state, other));
        let held = holds.clone();
        std::thread::spawn(move || {
            for stream in outer.incoming().flatten() {
                let held = held.clone();
                std::thread::spawn(move || _ = hand_on(stream, there, &held));
            }
        });
        let set = CloudPrefs { test_server: Some(address), ..CloudPrefs::default() };
        let (model, cloud) = Self::start(&folder, &set, cx);
        let mut stage = Self { folder, server, google, holds, set, model, cloud, told: Rc::default() };
        stage.listen(cx);
        stage
    }

    /// One that speaks to nobody, or to a server of its own.
    pub fn alone(folder: &Path, set: CloudPrefs, cx: &mut AsyncApp) -> Self {
        let (model, cloud) = Self::start(folder, &set, cx);
        let (server, google, holds) = Default::default();
        Self { folder: folder.to_owned(), server, google, holds, set, model, cloud, told: Rc::default() }
    }

    /// The same program is started once more.
    pub fn restart(&mut self, cx: &mut AsyncApp) {
        cx.update(|cx| self.model.read(cx).library().flush());
        (self.model, self.cloud) = Self::start(&self.folder, &self.set, cx);
        self.listen(cx);
    }

    fn start(folder: &Path, set: &CloudPrefs, cx: &mut AsyncApp) -> (Entity<Model>, Entity<Cloud>) {
        let here = folder.join("here");
        fs::create_dir_all(&here).unwrap();
        cx.update(|cx| {
            let model = model(&here, cx);
            prefs::load(&model, cx);
            prefs::change(cx, |prefs| prefs.cloud = set.clone());
            let cloud = cx.new(|cx| Cloud::new(&model, cx));
            (model, cloud)
        })
    }

    fn listen(&mut self, cx: &mut AsyncApp) {
        let list = self.told.clone();
        cx.update(|cx| cx.subscribe(&self.cloud, move |_, event: &CloudEvent, _| list.borrow_mut().push(event.clone())).detach());
    }

    pub fn cloud<T>(&self, cx: &mut AsyncApp, act: impl FnOnce(&mut Cloud, &mut Context<Cloud>) -> T) -> T {
        cx.update(|cx| self.cloud.update(cx, act))
    }

    /// Until it is so, but not longer than some seconds.
    pub async fn until(&self, cx: &mut AsyncApp, is: impl Fn(&Cloud, &Model) -> bool) -> bool {
        let begun = Instant::now();
        while begun.elapsed() < Duration::from_secs(12) {
            if cx.update(|cx| is(self.cloud.read(cx), self.model.read(cx))) {
                return true;
            }
            cx.background_executor().timer(Duration::from_millis(10)).await;
        }
        false
    }

    pub async fn sign_in(&self, cx: &mut AsyncApp) -> bool {
        self.cloud(cx, |cloud, cx| {
            cloud.sign_in(Kind::Dropbox, cx);
            cloud.give_code(" mock-code ", cx);
        });
        self.until(cx, |cloud, _| cloud.account(Kind::Dropbox) == Account::In && !cloud.busy() && exchanged(cloud).is_some()).await
    }

    /// A phone that is signed in to this cloud.
    pub fn device(&self, name: &str, cloud: Kind) -> Phone {
        let shelf = Shelf::open(&self.folder.join(name), "android").unwrap();
        let client = Door::new(with(cloud, &self.set)).open(shelf.device()).unwrap();
        Phone { shelf: Mutex::new(shelf), client }
    }

    fn phone(&self) -> Phone {
        self.device("phone", Kind::Dropbox)
    }

    pub fn lay(&self, name: &str, bytes: &[u8]) {
        fs::write(self.folder.join("there/Apps/Books").join(name), bytes).unwrap();
    }

    pub fn lines(&self, cx: &mut AsyncApp) -> Vec<String> {
        self.cloud(cx, |cloud, _| cloud.journal().iter().map(|line| line.text.to_string()).collect())
    }
}

/// The end of the last round with Dropbox that went well.
fn exchanged(cloud: &Cloud) -> Option<u64> {
    cloud.side(Kind::Dropbox).kept.exchanged
}

pub fn index(model: &Model, title: &str) -> Option<usize> {
    model.shelf().books.iter().position(|book| book.title == title)
}

#[test]
fn the_last_exchange_is_a_sentence() {
    assert!(last(clock::unix()).contains(':'));
    assert!(!last(clock::unix() - 40 * 86_400).contains(':'));
}

#[test]
fn dropbox_announces_one_list_and_keeps_deferred_revisions_available() {
    let folder = folder("edition-list");
    let place = folder.clone();
    headless(async move |cx| {
        let stage = Stage::new(place, cx);
        let names = ["first.txt", "second.txt", "third.txt"];
        for name in names {
            stage.lay(name, format!("Volume {name}. The boat was far from the shore.").as_bytes());
        }
        check!(stage.sign_in(cx).await, "no sign in");
        check!(stage.until(cx, |_, model| model.shelf().books.len() == 3).await, "missing files");
        for i in 0..3 {
            stage.cloud(cx, |cloud, cx| cloud.fetch(i, cx));
            check!(stage.until(cx, |cloud, model| model.shelf().books[i].here() && cloud.fetching(i).is_none()).await, "missing book");
        }
        for name in names {
            stage.lay(name, format!("Volume {name}. The boat was far from the shore. New ending.").as_bytes());
        }
        stage.cloud(cx, |cloud, cx| cloud.look(cx));
        check!(stage.until(cx, |cloud, _| cloud.edition_offers().len() == 3).await, "missing offers");
        let versions: Vec<_> =
            stage.cloud(cx, |cloud, _| cloud.edition_offers().iter().map(|o| (o.id.clone(), o.file.version.clone())).collect());
        let library = cx.update(|cx| stage.model.read(cx).library());
        lock(library.shelf()).defer_editions(&versions).unwrap();
        stage.cloud(cx, |cloud, cx| cloud.look(cx));
        check!(stage.until(cx, |cloud, _| cloud.edition_offers().iter().filter(|o| o.deferred).count() == 3).await, "lost deferrals");
        let count = || stage.told.borrow().iter().filter(|event| **event == CloudEvent::Editions).count();
        check!(count() == 1, "unexpected prompts: {:?}", stage.told.borrow());
        stage.lay(names[1], b"Volume two. Yet another ending.");
        stage.cloud(cx, |cloud, cx| cloud.look(cx));
        check!(stage.until(cx, |cloud, _| cloud.edition_offers().iter().filter(|o| !o.deferred).count() == 1).await, "new revision missed");
        check!(count() == 2, "unexpected prompts: {:?}", stage.told.borrow());
        Ok(())
    });
    clear(&folder);
}

#[test]
fn books_come_from_dropbox_and_from_the_folder_and_go_there() {
    let folder = folder("books");
    let place = folder.clone();
    headless(async move |cx| {
        let stage = Stage::new(place, cx);
        stage.lay("golden.epub", &golden::epub());
        stage.lay("golden.txt", &golden::txt());
        // The same book in both places is one book, and it is taken from the folder.
        let books = stage.folder.join("here/Book files");
        fs::create_dir_all(&books).unwrap();
        fs::write(books.join("other name.epub"), golden::epub()).unwrap();
        fs::write(books.join("golden.fb2"), golden::fb2()).unwrap();
        fs::write(books.join("picture.png"), "no book").unwrap();
        check!(stage.sign_in(cx).await, "not signed in: {:?}", stage.told.borrow());
        let all = |_: &Cloud, model: &Model| ["Golden EPUB", "Golden FB2", "golden"].iter().all(|title| index(model, title).is_some());
        check!(stage.until(cx, all).await, "books are missing");
        let shelf = cx.update(|cx| stage.model.read(cx).shelf());
        check!(shelf.books.len() == 3 && shelf.books.iter().all(|book| book.state == State::Cloud), "{} books", shelf.books.len());
        let at = |title: &str, cx: &mut AsyncApp| cx.update(|cx| index(stage.model.read(cx), title)).unwrap();
        let (epub, fb2, txt) = (at("Golden EPUB", cx), at("Golden FB2", cx), at("golden", cx));
        let dropbox = Away::of([Kind::Dropbox]);
        let lie = [epub, fb2, txt].map(|book| shelf.books[book].away);
        check!(lie == [Some(Away { folder: true, ..dropbox }), Some(Away::FOLDER), Some(dropbox)], "they lie somewhere else: {lie:?}");
        check!(shelf.books[fb2].cover.as_ref().is_some_and(|cover| cover.is_file()), "no cover");

        // From the folder, from Dropbox: the same index, the file laid into the folder.
        for book in [epub, txt] {
            stage.cloud(cx, |cloud, cx| cloud.fetch(book, cx));
            check!(stage.cloud(cx, |cloud, _| cloud.fetching(book)) == Some(0.), "it is not on its way");
            let here = |cloud: &Cloud, model: &Model| model.shelf().books[book].here() && cloud.fetching(book).is_none();
            check!(stage.until(cx, here).await, "book {book} did not come: {:?}", stage.told.borrow());
            check!(stage.told.borrow().last() == Some(&CloudEvent::Here(book)), "{:?}", stage.told.borrow());
        }
        check!(books.join("golden.txt").is_file(), "the download is not in the books folder");
        let file = cx.update(|cx| stage.model.read(cx).file(epub)).unwrap();
        check!(file.path == books.join("other name.epub") && !file.missing, "{file:?}");
        // It does not come back as a book that is not here, however often somebody looks.
        stage.cloud(cx, |cloud, cx| cloud.look(cx));
        cx.background_executor().timer(Duration::from_millis(400)).await;
        let states =
            |cx: &mut AsyncApp| cx.update(|cx| stage.model.read(cx).shelf().books.iter().map(|book| book.state).collect::<Vec<_>>());
        check!(states(cx).len() == 3 && states(cx)[fb2] == State::Cloud, "{:?}", states(cx));

        // A book of this computer goes there.
        stage.cloud(cx, |cloud, cx| cloud.fetch(fb2, cx));
        check!(stage.until(cx, |_, model| model.shelf().books[fb2].here()).await, "the third one did not come");
        stage.cloud(cx, |cloud, cx| cloud.send(fb2, Kind::Dropbox, cx));
        check!(stage.cloud(cx, |cloud, _| cloud.sending(fb2, Kind::Dropbox)), "nothing is sent");
        check!(stage.until(cx, |cloud, _| !cloud.sending(fb2, Kind::Dropbox)).await, "it is sent for ever");
        check!(stage.told.borrow().contains(&CloudEvent::Sent(fb2, Kind::Dropbox)), "{:?}", stage.told.borrow());
        check!(stage.folder.join("there/Apps/Books/golden.fb2").is_file(), "it is not there");

        // Off the shelf it lies in the folder again, at its index and with what was read of it.
        cx.update(|cx| {
            stage.model.update(cx, |model, cx| {
                model.count(epub, 300., 900, cx);
                model.go(epub, (1, 3).into(), cx);
                model.take_off(epub, cx);
            })
        });
        let lies = |_: &Cloud, model: &Model| model.shelf().books[epub].away.is_some_and(|away| away.folder);
        check!(stage.until(cx, lies).await, "it is gone for good");
        stage.cloud(cx, |cloud, cx| cloud.fetch(epub, cx));
        let back = |_: &Cloud, model: &Model| model.shelf().books[epub].here();
        check!(stage.until(cx, back).await, "it does not come back");
        let shelf = cx.update(|cx| stage.model.read(cx).shelf());
        check!(shelf.books[epub].place == (1, 3).into() && shelf.books.len() == 3, "{:?}", shelf.books[epub].place);
        // Deleted with its file it is nowhere.
        cx.update(|cx| stage.model.update(cx, |model, cx| model.delete(fb2, true, cx)));
        check!(stage.until(cx, |_, model| !model.shelf().books[fb2].here()).await, "it stays");
        check!(!books.join("golden.fb2").exists(), "its file is still there");
        Ok(())
    });
    clear(&folder);
}

#[test]
fn a_book_whose_file_lies_in_the_folder_is_known() {
    let folder = folder("in-folder");
    let place = folder.clone();
    headless(async move |cx| {
        let stage = Stage::new(place, cx);
        let (books, outside) = (stage.folder.join("here/Book files"), stage.folder.join("golden.txt"));
        fs::create_dir_all(&books).unwrap();
        fs::write(books.join("golden.epub"), golden::epub()).unwrap();
        fs::write(&outside, golden::txt()).unwrap();
        stage.cloud(cx, |cloud, cx| cloud.look(cx));
        check!(stage.until(cx, |_, model| index(model, "Golden EPUB").is_some()).await, "nothing lies in the folder");
        cx.update(|cx| stage.model.update(cx, |model, cx| model.bring(&outside, cx))).await;
        let at = |title: &str, cx: &mut AsyncApp| cx.update(|cx| index(stage.model.read(cx), title)).unwrap();
        let (epub, txt) = (at("Golden EPUB", cx), at("golden", cx));
        stage.cloud(cx, |cloud, cx| cloud.fetch(epub, cx));
        check!(stage.until(cx, |cloud, model| model.shelf().books[epub].here() && cloud.fetching(epub).is_none()).await, "it did not come");
        // One of them stays there when it is taken off; deleted with its file none does.
        let lies = |book: usize, but: Option<&Path>, cx: &mut AsyncApp| stage.cloud(cx, |cloud, cx| cloud.is_in_folder(book, but, cx));
        check!(lies(epub, None, cx) && !lies(txt, None, cx) && !lies(99, None, cx), "it lies somewhere else");
        let file = cx.update(|cx| stage.model.read(cx).file(epub)).unwrap().path;
        check!(!lies(epub, Some(&file), cx) && !lies(epub, Some(&file.with_file_name("GOLDEN.epub")), cx), "{file:?} counts");
        // The same book once more, under another name.
        fs::write(books.join("other name.epub"), golden::epub()).unwrap();
        stage.cloud(cx, |cloud, cx| cloud.look(cx));
        let begun = Instant::now();
        while !lies(epub, Some(&file), cx) {
            check!(begun.elapsed() < Duration::from_secs(12), "the other file is not seen");
            cx.background_executor().timer(Duration::from_millis(10)).await;
        }
        Ok(())
    });
    clear(&folder);
}

#[test]
fn a_download_shows_its_way_and_can_be_stopped() {
    let folder = folder("stop");
    let place = folder.clone();
    headless(async move |cx| {
        let stage = Stage::new(place, cx);
        // A big book on a slow line.
        let text = golden::txt().repeat(4000);
        stage.lay("big.txt", &text);
        stage.server.lock().pace = Some(text.len() as u64 / 3);
        check!(stage.sign_in(cx).await, "not signed in");
        check!(stage.until(cx, |_, model| index(model, "big").is_some()).await, "no book");
        stage.cloud(cx, |cloud, cx| cloud.fetch(0, cx));
        check!(stage.until(cx, |cloud, _| cloud.fetching(0).is_some_and(|share| share > 0.2)).await, "nothing comes");
        let begun = Instant::now();
        stage.cloud(cx, |cloud, cx| cloud.stop(0, cx));
        check!(stage.cloud(cx, |cloud, _| cloud.fetching(0)).is_none() && begun.elapsed() < Duration::from_millis(50), "it is not let go");
        cx.background_executor().timer(Duration::from_millis(700)).await;
        let state = cx.update(|cx| stage.model.read(cx).shelf().books[0].state);
        let silent = !stage.told.borrow().iter().any(|event| matches!(event, CloudEvent::Failed(_) | CloudEvent::Here(_)));
        check!(state == State::Cloud && silent, "{state:?} {:?}", stage.told.borrow());
        // Dropbox goes away in the middle: a sentence, and the book can be asked for again.
        stage.server.lock().cut = Some(text.len() / 3);
        stage.cloud(cx, |cloud, cx| cloud.fetch(0, cx));
        check!(stage.until(cx, |cloud, _| cloud.fetching(0).is_some_and(|share| share > 0.1)).await, "nothing comes again");
        stage.server.lock().trouble = Some("big".into());
        // It is asked again for a quarter of a minute.
        let over = |cloud: &Cloud, _: &Model| cloud.fetching(0).is_none();
        check!(stage.until(cx, over).await || stage.until(cx, over).await, "it goes on for ever");
        let later = CloudEvent::Failed(fill_of(Kind::Dropbox, "cloud.trouble.later", &[]));
        check!(stage.told.borrow().last() == Some(&later), "{:?}", stage.told.borrow());
        // A line that breaks off again and again is no trouble as long as something comes.
        (stage.server.lock().trouble, stage.server.lock().pace) = (None, None);
        stage.cloud(cx, |cloud, cx| cloud.fetch(0, cx));
        check!(stage.until(cx, |_, model| model.shelf().books[0].here()).await, "it does not come: {:?}", stage.told.borrow());
        Ok(())
    });
    clear(&folder);
}

#[test]
fn a_place_from_the_phone_is_asked_about_and_the_journal_tells_of_it() {
    let folder = folder("place");
    let place = folder.clone();
    headless(async move |cx| {
        let stage = Stage::new(place, cx);
        let file = stage.folder.join("golden.epub");
        fs::write(&file, golden::epub()).unwrap();
        let added = cx.update(|cx| stage.model.update(cx, |model, cx| model.bring(&file, cx))).await;
        check!(added == Some(0), "not added");
        cx.update(|cx| {
            stage.model.update(cx, |model, cx| {
                model.open(0, cx);
                model.go(0, (1, 2).into(), cx);
            })
        });
        check!(stage.sign_in(cx).await, "not signed in");
        let phone = stage.phone();
        let id = cx.update(|cx| stage.model.read(cx).shelf().books[0].id.clone());
        lock(&phone.shelf).add("golden.epub", &golden::epub()).unwrap();
        phone.exchange();
        check!(lock(&phone.shelf).progress(&id).is_some_and(|place| place.offset == 2), "the phone has not heard of it");
        cx.background_executor().timer(Duration::from_millis(1100)).await;
        lock(&phone.shelf).set_position(&id, 2, 9).unwrap();
        phone.exchange();
        // Somebody comes back to the book: the others are asked at once.
        stage.cloud(cx, |cloud, cx| cloud.present(true, true, cx));
        check!(stage.until(cx, |_, model| model.elsewhere(0).is_some()).await, "nobody is asked: {:?}", stage.lines(cx));
        let there = cx.update(|cx| stage.model.read(cx).elsewhere(0)).unwrap();
        check!(there.place == (2, 9).into() && there.from == crate::model::Device::Android, "{there:?}");
        // The journal hears of it at the end of the round.
        let told = |cloud: &Cloud, _: &Model| cloud.journal().iter().any(|line| line.text.contains("Golden EPUB"));
        check!(stage.until(cx, told).await, "{:?}", stage.lines(cx));
        // No: the phone hears of it, without anybody pressing a button.
        cx.update(|cx| stage.model.update(cx, |model, cx| model.answer(0, false, cx)));
        stage.cloud(cx, |cloud, cx| cloud.present(false, false, cx));
        let begun = Instant::now();
        let heard = loop {
            phone.exchange();
            let place = lock(&phone.shelf).progress(&id).map(|place| (place.chapter, place.offset));
            if place == Some((1, 2)) || begun.elapsed() > Duration::from_secs(12) {
                break place;
            }
            cx.background_executor().timer(Duration::from_millis(200)).await;
        };
        check!(heard == Some((1, 2)), "the phone is at {heard:?}");
        Ok(())
    });
    clear(&folder);
}

#[test]
fn trouble_is_told_once_and_goes_by_itself() {
    let folder = folder("trouble");
    let place = folder.clone();
    headless(async move |cx| {
        let mut stage = Stage::new(place, cx);
        check!(stage.sign_in(cx).await, "not signed in");
        let quiet = stage.lines(cx).len();
        stage.server.lock().trouble = Some("orbit-progress".into());
        for _ in 0..3 {
            stage.cloud(cx, |cloud, cx| cloud.exchange(cx));
            check!(stage.until(cx, |cloud, _| !cloud.busy()).await, "a round without an end");
        }
        let trouble = stage.cloud(cx, |cloud, _| cloud.trouble(Kind::Dropbox));
        check!(trouble == Some(fill_of(Kind::Dropbox, "cloud.trouble.later", &[])), "{trouble:?}");
        check!(stage.lines(cx).len() == quiet + 1, "{:?}", stage.lines(cx));
        // It is all right again.
        stage.server.lock().trouble = None;
        stage.cloud(cx, |cloud, cx| cloud.exchange(cx));
        check!(stage.until(cx, |cloud, _| !cloud.busy() && cloud.trouble(Kind::Dropbox).is_none()).await, "the trouble stays");
        check!(stage.lines(cx)[0] == t("cloud.journal.again"), "{:?}", stage.lines(cx));
        // Who has signed in once is signed in after a restart, and the journal is there.
        let lines = stage.lines(cx).len();
        stage.restart(cx);
        check!(stage.cloud(cx, |cloud, _| cloud.account(Kind::Dropbox)) == Account::In && stage.lines(cx).len() == lines, "somebody else");
        // Dropbox does not take the sign-in any more.
        stage.server.lock().signed_out = true;
        stage.server.lock().expire_tokens();
        stage.cloud(cx, |cloud, cx| cloud.exchange(cx));
        check!(stage.until(cx, |cloud, _| cloud.account(Kind::Dropbox) == Account::Refused).await, "{:?}", stage.cloud(cx, |cloud, _| cloud.account(Kind::Dropbox)));
        let refused = fill_of(Kind::Dropbox, "cloud.trouble.refused", &[]);
        check!(stage.cloud(cx, |cloud, _| cloud.trouble(Kind::Dropbox)) == Some(refused), "another sentence");
        stage.server.lock().signed_out = false;
        check!(stage.sign_in(cx).await && stage.cloud(cx, |cloud, _| cloud.trouble(Kind::Dropbox)).is_none(), "nobody can sign in again");
        stage.cloud(cx, |cloud, cx| cloud.leave(Kind::Dropbox, cx));
        check!(stage.cloud(cx, |cloud, _| (cloud.account(Kind::Dropbox), cloud.busy())) == (Account::Out, false), "still in");
        Ok(())
    });
    clear(&folder);
}

#[test]
fn what_is_not_sent_goes_out_after_the_window_is_closed() {
    let folder = folder("goodbye");
    let place = folder.clone();
    headless(async move |cx| {
        let stage = Stage::new(place, cx);
        let file = stage.folder.join("golden.epub");
        fs::write(&file, golden::epub()).unwrap();
        cx.update(|cx| stage.model.update(cx, |model, cx| model.bring(&file, cx))).await;
        check!(stage.sign_in(cx).await, "not signed in");
        cx.update(|cx| stage.model.update(cx, |model, cx| model.go(0, (2, 3).into(), cx)));
        stage.cloud(cx, |cloud, cx| cloud.goodbye(cx)).await;
        let there = fs::read_to_string(stage.folder.join("there/Apps/Books/orbit-progress-v1.json")).unwrap();
        check!(there.contains("\"chapter\":2,\"offset\":3"), "{there}");
        // With a network that hangs nobody waits for ever. With nothing to send there is nothing to wait for.
        stage.server.lock().trouble = Some("orbit".into());
        let begun = Instant::now();
        stage.cloud(cx, |cloud, cx| cloud.goodbye(cx)).await;
        check!(begun.elapsed() < Duration::from_secs(1), "{:?}", begun.elapsed());
        Ok(())
    });
    clear(&folder);
}

#[test]
fn a_play_without_a_server_speaks_to_nobody() {
    let folder = folder("alone");
    let place = folder.clone();
    headless(async move |cx| {
        let mut stage = Stage::alone(&place, CloudPrefs::default(), cx);
        stage.listen(cx);
        let wait = |ms: u64, cx: &mut AsyncApp| cx.background_executor().timer(Duration::from_millis(ms));
        for (code, account, trouble) in [("x1", Account::Refused, true), ("n1", Account::In, true), ("abc", Account::In, false)] {
            stage.cloud(cx, |cloud, cx| cloud.sign_in(Kind::Dropbox, cx));
            check!(stage.cloud(cx, |cloud, _| cloud.account(Kind::Dropbox)) == Account::Asked, "{code}: no code is asked");
            stage.cloud(cx, |cloud, cx| cloud.give_code(code, cx));
            wait(1200, cx).await;
            check!(stage.cloud(cx, |cloud, _| cloud.busy()) == (account == Account::In), "{code}: a round follows the sign-in");
            wait(1700, cx).await;
            let (found, wrong, busy) = stage.cloud(cx, |cloud, _| (cloud.account(Kind::Dropbox), cloud.trouble(Kind::Dropbox).is_some(), cloud.busy()));
            check!((found, wrong, busy) == (account, trouble, false), "{code}: {found:?}, trouble {wrong}, busy {busy}");
        }
        let signed = stage.told.borrow().iter().filter(|event| **event == CloudEvent::SignedIn(Kind::Dropbox)).count();
        check!(signed == 2, "{:?}", stage.told.borrow());
        stage.cloud(cx, |cloud, cx| cloud.leave(Kind::Dropbox, cx));
        // An empty code is none, and nobody fetches a book that is not there.
        stage.cloud(cx, |cloud, cx| cloud.give_code("  ", cx));
        stage.cloud(cx, |cloud, cx| cloud.fetch(7, cx));
        check!(stage.cloud(cx, |cloud, _| cloud.account(Kind::Dropbox) == Account::Out && cloud.fetching(7).is_none()), "something began");
        Ok(())
    });
    clear(&folder);
}

/// Answers one request with this status, after it was read to its end.
fn answers(listener: std::net::TcpListener, status: u16) {
    use std::io::{BufRead, BufReader, Read, Write};
    let (stream, _) = listener.accept().unwrap();
    let mut request = BufReader::new(stream);
    let (mut line, mut length) = (String::new(), 0);
    while request.read_line(&mut line).is_ok_and(|read| read > 2) {
        length = line.to_lowercase().strip_prefix("content-length:").map_or(length, |length| length.trim().parse().unwrap());
        line.clear();
    }
    request.read_exact(&mut vec![0; length]).unwrap();
    write!(request.into_inner(), "HTTP/1.1 {status} X\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{{}}").unwrap();
}

#[test]
fn a_code_is_wrong_only_when_dropbox_does_not_take_it() {
    let folder = folder("code");
    let place = folder.clone();
    headless(async move |cx| {
        for (status, account, sentence) in [
            (Some(503), Account::Asked, "cloud.trouble.code.later"),
            (Some(429), Account::Asked, "cloud.trouble.code.later"),
            (Some(400), Account::Refused, "cloud.trouble.code"),
            (None, Account::Asked, "cloud.trouble.code.network"),
        ] {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let set = CloudPrefs { test_server: Some(format!("http://{}", listener.local_addr().unwrap())), ..CloudPrefs::default() };
            match status {
                Some(status) => drop(std::thread::spawn(move || answers(listener, status))),
                None => drop(listener),
            }
            let stage = Stage::alone(&place, set, cx);
            stage.cloud(cx, |cloud, cx| {
                cloud.sign_in(Kind::Dropbox, cx);
                cloud.give_code("mock-code", cx);
            });
            check!(stage.until(cx, |cloud, _| cloud.account(Kind::Dropbox) != Account::Checking).await, "{status:?}: checked for ever");
            let found = stage.cloud(cx, |cloud, _| (cloud.account(Kind::Dropbox), cloud.trouble(Kind::Dropbox)));
            check!(found == (account, Some(t(sentence))), "{status:?}: {found:?}");
        }
        Ok(())
    });
    clear(&folder);
}

/// Windows takes a sign-in only up to some length: so its refusal is a true one here, under a name of its own.
#[test]
fn a_sign_in_that_windows_does_not_keep_is_no_wrong_code() {
    let (key, token) = (format!("orbit-test-long-{}", std::process::id()), "sl.secret".repeat(400));
    let error = vault::write(Kind::Dropbox, &key, &token).unwrap_err();
    let _ = vault::forget(Kind::Dropbox, &key);
    let (account, why) = not_signed_in(&NotIn::Kept(error));
    assert_eq!(account, Account::Out);
    assert!(why != t("cloud.trouble.code") && why.contains("Windows") && !why.contains("os error") && !why.contains("secret"), "{why}");
}

/// The step that signs in is no signing out for somebody who is in: a page that waits for the others goes on waiting.
#[test]
fn a_play_that_signs_in_once_more_counts_no_page() {
    let folder = folder("pretend");
    let place = folder.clone();
    headless(async move |cx| {
        let mut stage = Stage::new(place, cx);
        let file = stage.folder.join("golden.epub");
        fs::write(&file, golden::epub()).unwrap();
        cx.update(|cx| stage.model.update(cx, |model, cx| model.bring(&file, cx))).await;
        stage.cloud(cx, |cloud, cx| cloud.pretend(Kind::Dropbox, Account::In, cx));
        check!(stage.until(cx, |cloud, _| !cloud.busy() && exchanged(cloud).is_some()).await, "no round");
        // A page without a network, and the next start.
        stage.server.lock().trouble = Some("orbit-progress".into());
        cx.update(|cx| stage.model.update(cx, |model, cx| model.go(0, (2, 3).into(), cx)));
        stage.restart(cx);
        stage.cloud(cx, |cloud, cx| cloud.pretend(Kind::Dropbox, Account::In, cx));
        check!(stage.cloud(cx, |cloud, _| cloud.busy()), "no round begins");
        let library = cx.update(|cx| stage.model.read(cx).library());
        library.flush();
        let waits = lock(library.shelf()).unsure_pages().len();
        check!(waits == 1, "{waits} pages wait for an answer");
        // With a network they have it.
        check!(stage.until(cx, |cloud, _| !cloud.busy()).await, "a round without an end");
        stage.server.lock().trouble = None;
        stage.cloud(cx, |cloud, cx| cloud.pretend(Kind::Dropbox, Account::In, cx));
        check!(stage.until(cx, |cloud, _| !cloud.busy() && cloud.trouble(Kind::Dropbox).is_none()).await, "{:?}", stage.lines(cx));
        check!(lock(library.shelf()).unsure_pages().is_empty() && there(&stage) == Some((2, 3)), "Dropbox has {:?}", there(&stage));
        Ok(())
    });
    clear(&folder);
}

/// The journal of the exchange as Dropbox has it: chapter and offset of the only book in it.
fn there(stage: &Stage) -> Option<(u64, u64)> {
    let text = fs::read_to_string(stage.folder.join("there/Apps/Books/orbit-progress-v1.json")).ok()?;
    let all: serde_json::Value = serde_json::from_str(&text).ok()?;
    let place = all["progress"].as_array()?.first()?.clone();
    Some((place["chapter"].as_u64()?, place["offset"].as_u64()?))
}

/// A book here and on the phone, both signed in and at (1, 2); then the phone reads on to (2, 9) and has sent it.
async fn read_on_the_phone(stage: &Stage, cx: &mut AsyncApp) -> Result<(), String> {
    let file = stage.folder.join("golden.epub");
    fs::write(&file, golden::epub()).unwrap();
    let added = cx.update(|cx| stage.model.update(cx, |model, cx| model.bring(&file, cx))).await;
    check!(added == Some(0), "not added");
    cx.update(|cx| {
        stage.model.update(cx, |model, cx| {
            model.open(0, cx);
            model.go(0, (1, 2).into(), cx);
        })
    });
    check!(stage.sign_in(cx).await, "not signed in");
    // The book lies open in the window that is in front.
    stage.cloud(cx, |cloud, cx| cloud.present(true, true, cx));
    cx.background_executor().timer(Duration::from_millis(300)).await;
    check!(stage.until(cx, |cloud, _| !cloud.busy()).await, "a round without an end");
    let phone = stage.phone();
    let id = cx.update(|cx| stage.model.read(cx).shelf().books[0].id.clone());
    lock(&phone.shelf).add("golden.epub", &golden::epub()).unwrap();
    phone.exchange();
    cx.background_executor().timer(Duration::from_millis(1100)).await;
    lock(&phone.shelf).set_position(&id, 2, 9).unwrap();
    phone.exchange();
    check!(there(stage) == Some((2, 9)), "the phone has not sent it: {:?}", there(stage));
    cx.background_executor().timer(Duration::from_millis(1100)).await;
    Ok(())
}

#[test]
fn a_page_turned_in_a_window_that_was_open_all_the_time() {
    let folder = folder("found-open");
    let place = folder.clone();
    headless(async move |cx| {
        let stage = Stage::new(place, cx);
        read_on_the_phone(&stage, cx).await?;
        // He comes back to the computer: the window is still in front, the book still open. He turns one page.
        cx.update(|cx| stage.model.update(cx, |model, cx| model.go(0, (1, 3).into(), cx)));
        let begun = Instant::now();
        while begun.elapsed() < Duration::from_secs(9) && there(&stage) == Some((2, 9)) {
            cx.background_executor().timer(Duration::from_millis(50)).await;
        }
        check!(stage.until(cx, |cloud, _| !cloud.busy()).await, "a round without an end");
        let asked = cx.update(|cx| stage.model.read(cx).elsewhere(0).is_some());
        check!(asked, "nobody is asked, and Dropbox has {:?} now instead of (2, 9) of the phone", there(&stage));
        Ok(())
    });
    clear(&folder);
}

#[test]
fn a_page_turned_before_the_network_is_back() {
    let folder = folder("found-net");
    let place = folder.clone();
    headless(async move |cx| {
        let stage = Stage::new(place, cx);
        read_on_the_phone(&stage, cx).await?;
        // He comes back, the window comes to the front, and the network is not there for some seconds.
        stage.server.lock().trouble = Some("orbit-progress".into());
        stage.cloud(cx, |cloud, cx| cloud.present(false, false, cx));
        stage.cloud(cx, |cloud, cx| cloud.present(true, true, cx));
        check!(stage.until(cx, |cloud, _| cloud.trouble(Kind::Dropbox).is_some() && !cloud.busy()).await, "no trouble");
        cx.update(|cx| stage.model.update(cx, |model, cx| model.go(0, (1, 3).into(), cx)));
        cx.background_executor().timer(Duration::from_millis(700)).await;
        stage.server.lock().trouble = None;
        stage.cloud(cx, |cloud, cx| cloud.exchange(cx));
        check!(stage.until(cx, |cloud, _| !cloud.busy() && cloud.trouble(Kind::Dropbox).is_none()).await, "the trouble stays");
        let asked = cx.update(|cx| stage.model.read(cx).elsewhere(0).is_some());
        check!(asked, "nobody is asked, and Dropbox has {:?} now instead of (2, 9) of the phone", there(&stage));
        Ok(())
    });
    clear(&folder);
}

/// He turns a page and closes the window at once: nobody is left who could be asked.
#[test]
fn a_page_that_gives_way_after_the_window_was_closed_is_offered_at_the_next_start() {
    let folder = folder("found-close");
    let place = folder.clone();
    headless(async move |cx| {
        let mut stage = Stage::new(place, cx);
        read_on_the_phone(&stage, cx).await?;
        cx.update(|cx| stage.model.update(cx, |model, cx| model.go(0, (1, 3).into(), cx)));
        stage.cloud(cx, |cloud, cx| cloud.goodbye(cx)).await;
        check!(there(&stage) == Some((2, 9)), "Dropbox has {:?}", there(&stage));
        (stage.model, stage.cloud) = Stage::start(&stage.folder, &stage.set, cx);
        let (book, asked) = cx.update(|cx| (stage.model.read(cx).shelf().books[0].place, stage.model.read(cx).elsewhere(0)));
        // It was read later than the one of the phone: the window begins there, and asks.
        check!((book, asked.map(|there| there.place)) == ((1, 3).into(), Some((2, 9).into())), "{book:?}, asked about {asked:?}");
        Ok(())
    });
    clear(&folder);
}

fn json(file: &Path) -> serde_json::Value {
    serde_json::from_slice(&fs::read(file).unwrap_or_default()).unwrap_or_default()
}

#[test]
fn the_example_and_back_while_a_book_comes() {
    let folder = folder("found-two");
    let place = folder.clone();
    headless(async move |cx| {
        let mine = place.join("here/mine");
        for shelf in [&mine, &place.join("here/example")] {
            fs::create_dir_all(shelf).unwrap();
        }
        let stage = Stage::new(place, cx);
        let file = stage.folder.join("golden.epub");
        fs::write(&file, golden::epub()).unwrap();
        cx.update(|cx| stage.model.update(cx, |model, cx| model.bring(&file, cx))).await;
        cx.update(|cx| stage.model.update(cx, |model, cx| model.go(0, (1, 2).into(), cx)));
        let text = golden::txt().repeat(4000);
        stage.lay("big.txt", &text);
        check!(stage.sign_in(cx).await, "not signed in");
        check!(stage.until(cx, |_, model| index(model, "big").is_some()).await, "no book");
        let (big, id) = cx.update(|cx| {
            let model = stage.model.read(cx);
            (index(model, "big").unwrap(), model.shelf().books[index(model, "Golden EPUB").unwrap()].id.clone())
        });
        // Rounds go through quickly, the download takes four seconds.
        stage.server.lock().pace = Some(text.len() as u64 / 4);
        stage.cloud(cx, |cloud, cx| cloud.fetch(big, cx));
        check!(stage.until(cx, |cloud, _| cloud.fetching(big).is_some_and(|share| share > 0.1)).await, "nothing comes");
        // A look at the example, and back.
        for _ in 0..2 {
            let other = cx.update(|cx| stage.model.update(cx, |model, cx| model.other_shelf(cx)));
            check!(other, "no other shelf");
            cx.background_executor().timer(Duration::from_millis(100)).await;
        }
        cx.update(|cx| stage.cloud.update(cx, |cloud, _| cloud.side_mut(Kind::Dropbox).account = Account::Out));
        // Now he reads for five minutes. It is on the disk.
        cx.update(|cx| {
            stage.model.update(cx, |model, cx| {
                let book = index(model, "Golden EPUB").unwrap();
                model.go(book, (2, 5).into(), cx);
                model.count(book, 300., 900, cx);
            })
        });
        cx.update(|cx| stage.model.read(cx).library().flush());
        let known = |cx: &mut AsyncApp| {
            let _ = cx;
            let all = json(&mine.join("reading.json"));
            (all["progress"][&id]["chapter"].as_u64(), all["progress"][&id]["offset"].as_u64(), all["seconds"][&id].as_f64())
        };
        let before = known(cx);
        check!(before == (Some(2), Some(5), Some(300.)), "it is not on the disk: {before:?}");
        // The download comes to its end, on the thread that has the shelf of before.
        cx.background_executor().timer(Duration::from_millis(6000)).await;
        let after = known(cx);
        // The program is closed: everything that is not written is written now.
        cx.update(|cx| stage.model.read(cx).library().flush());
        let closed = known(cx);
        check!(after == before && closed == before, "before the end of the download {before:?}, after it {after:?}, closed {closed:?}");
        Ok(())
    });
    clear(&folder);
}

#[test]
fn settings_that_cannot_be_read_for_a_moment() {
    use std::os::windows::fs::OpenOptionsExt;
    let folder = folder("found-prefs");
    let place = folder.clone();
    headless(async move |cx| {
        let library = place.join("Library");
        fs::create_dir_all(&library).unwrap();
        let first = cx.update(|cx| {
            let model = model(&library, cx);
            prefs::load(&model, cx);
            prefs::change(cx, |prefs| (prefs.cloud.app_key, prefs.page.size) = ("own-key".into(), 25.));
            model.read(cx).library()
        });
        first.flush();
        let file = library.join("program.json");
        check!(json(&file)["prefs"]["cloud"]["app_key"] == "own-key", "not written");
        // The next start, while a scanner, a backup or OneDrive has the file for itself.
        let held = fs::OpenOptions::new().read(true).share_mode(0).open(&file).unwrap();
        let second = cx.update(|cx| {
            let model = model(&library, cx);
            prefs::load(&model, cx);
            model
        });
        drop(held);
        // The window notes where it stands, as it does at every start.
        cx.update(|cx| second.update(cx, |model, _| model.remember("window", &1)));
        cx.update(|cx| second.read(cx).library().flush());
        let kept = json(&file);
        check!(kept["prefs"]["cloud"]["app_key"] == "own-key", "the settings are gone for good: {kept}");
        Ok(())
    });
    clear(&folder);
}

/// An old library with these books, as in `model/tests.rs`.
fn old_library(folder: &Path, books: usize) {
    let texts = |n: usize| (0..3).map(|c| format!("Book {n}, chapter {c}. ").repeat(80)).collect::<Vec<_>>();
    let book = |n: usize| {
        let chapters: Vec<_> = texts(n).iter().map(|text| serde_json::json!({"title": "One", "text": text})).collect();
        serde_json::json!({"id": format!("book-{n}"), "title": format!("Book {n}"), "author": "A", "format": "EPUB", "chapters": chapters})
    };
    let state = serde_json::json!({
        "device": "desktop-1", "generation": 1, "books": (0..books).map(book).collect::<Vec<_>>(),
        "font": 24.0, "settings": {"auto": false, "books_dir": "", "dropbox": {"app_key": "key", "root": "/Apps/Mine", "enabled": true}},
    });
    fs::create_dir_all(folder.join("Data")).unwrap();
    fs::write(folder.join("Data/state.json"), state.to_string()).unwrap();
}

#[test]
fn settings_of_the_old_program_that_could_not_be_written() {
    let folder = folder("found-carried");
    let place = folder.clone();
    old_library(&folder, 2);
    headless(async move |cx| {
        let library = place.join("Library");
        // For some seconds nothing can be written there: a folder stands in the way of the file.
        fs::create_dir_all(library.join("program.json/x")).unwrap();
        let (model, _cloud) = cx.update(|cx| {
            let model = model(&library, cx);
            prefs::load(&model, cx);
            let cloud = cx.new(|cx| Cloud::new(&model, cx));
            (model, cloud)
        });
        let begun = Instant::now();
        while begun.elapsed() < Duration::from_secs(10) && cx.update(|cx| model.read(cx).moving_in().is_some()) {
            cx.background_executor().timer(Duration::from_millis(10)).await;
        }
        cx.background_executor().timer(Duration::from_millis(1500)).await;
        let trouble = cx.update(|cx| model.read(cx).trouble());
        check!(trouble.is_some(), "it could be written");
        check!(library.join("carried.json").exists(), "key, folder and the rest are neither here nor there any more");
        Ok(())
    });
    clear(&folder);
}

#[test]
fn an_old_library_without_books_and_settings_that_were_changed() {
    let folder = folder("found-empty");
    let place = folder.clone();
    old_library(&folder, 0);
    headless(async move |cx| {
        let library = place.join("Library");
        fs::create_dir_all(&library).unwrap();
        for start in 0..2 {
            let (model, _cloud) = cx.update(|cx| {
                let model = model(&library, cx);
                prefs::load(&model, cx);
                let cloud = cx.new(|cx| Cloud::new(&model, cx));
                (model, cloud)
            });
            cx.background_executor().timer(Duration::from_millis(1500)).await;
            let size = cx.update(|cx| prefs(cx).page.size);
            if start == 0 {
                check!(size == 21.5, "nothing came over: {size}");
                cx.update(|cx| prefs::change(cx, |prefs| prefs.page.size = 30.));
                cx.background_executor().timer(Duration::from_millis(900)).await;
                cx.update(|cx| model.read(cx).library().flush());
            } else {
                check!(size == 30., "the size that was chosen is {size} after the second start");
            }
        }
        Ok(())
    });
    clear(&folder);
}

#[test]
fn stars_that_could_not_be_written() {
    let folder = folder("found-stars");
    let place = folder.clone();
    headless(async move |cx| {
        let library = place.join("Library");
        fs::create_dir_all(&library).unwrap();
        let file = place.join("golden.epub");
        fs::write(&file, golden::epub()).unwrap();
        let model = cx.update(|cx| model(&library, cx));
        cx.update(|cx| model.update(cx, |model, cx| model.bring(&file, cx))).await;
        let id = cx.update(|cx| model.read(cx).shelf().books[0].id.clone());
        let book = library.join("books").join(&id).join("book.json");
        // The disk does not write for a moment.
        fs::rename(&book, book.with_extension("kept")).unwrap();
        fs::create_dir_all(book.join("x")).unwrap();
        cx.update(|cx| model.update(cx, |model, cx| model.stars(0, 5, cx)));
        cx.update(|cx| model.read(cx).library().flush());
        cx.background_executor().timer(Duration::from_millis(200)).await;
        check!(cx.update(|cx| model.read(cx).trouble()).is_some(), "it could be written");
        // It does again, and the program says that everything is saved.
        fs::remove_dir_all(&book).unwrap();
        fs::rename(book.with_extension("kept"), &book).unwrap();
        cx.update(|cx| model.read(cx).library().flush());
        cx.background_executor().timer(Duration::from_millis(200)).await;
        let trouble = cx.update(|cx| model.read(cx).trouble());
        let rating = json(&book)["edits"]["rating"].clone();
        check!(rating == 5, "trouble {trouble:?}, but the disk has {rating} stars");
        Ok(())
    });
    clear(&folder);
}

#[test]
fn a_file_in_the_books_folder_that_somebody_holds() {
    use std::os::windows::fs::OpenOptionsExt;
    let folder = folder("found-held");
    let file = folder.join("golden.epub");
    fs::write(&file, golden::epub()).unwrap();
    let covers = orbit_core::cloud::Covers::new(&folder.join("cloud"));
    let held = fs::OpenOptions::new().read(true).share_mode(0).open(&file).unwrap();
    let first = covers.local(&file);
    drop(held);
    let again = covers.local(&file);
    clear(&folder);
    assert!(first.is_err());
    assert!(again.is_ok(), "nobody holds it any more, and it still is {:?}", again.err());
}

#[test]
fn a_typing_error_in_the_folder_of_dropbox() {
    let folder = folder("found-root");
    let place = folder.clone();
    headless(async move |cx| {
        let stage = Stage::new(place, cx);
        check!(stage.sign_in(cx).await, "not signed in");
        stage.cloud(cx, |cloud, _| cloud.side_mut(Kind::Dropbox).kept.exchanged = None);
        cx.update(|cx| prefs::change(cx, |prefs| prefs.cloud.root = "/Apps/Bokks".into()));
        check!(
            stage.until(cx, |cloud, _| !cloud.busy() && (exchanged(cloud).is_some() || cloud.trouble(Kind::Dropbox).is_some())).await,
            "no round"
        );
        cx.background_executor().timer(Duration::from_millis(1500)).await;
        let (sentence, trouble) = stage.cloud(cx, |cloud, _| (cloud.sentence(Kind::Dropbox), cloud.trouble(Kind::Dropbox)));
        let made = stage.folder.join("there/Apps/Bokks/orbit-progress-v1.json").is_file();
        check!(trouble.is_some() && !made, "a new folder in Dropbox: {made}; trouble: {trouble:?}; the bar says: {sentence}");
        // Its name is said. Neither a book nor the end of the program makes it.
        check!(trouble.is_some_and(|trouble| trouble.contains("/Apps/Bokks")), "the sentence does not say which");
        let file = stage.folder.join("golden.epub");
        fs::write(&file, golden::epub()).unwrap();
        cx.update(|cx| stage.model.update(cx, |model, cx| model.bring(&file, cx))).await;
        stage.cloud(cx, |cloud, cx| cloud.send(0, Kind::Dropbox, cx));
        check!(stage.until(cx, |cloud, _| !cloud.sending(0, Kind::Dropbox)).await, "it is sent for ever");
        stage.cloud(cx, |cloud, cx| cloud.goodbye(cx)).await;
        check!(!stage.folder.join("there/Apps/Bokks").exists(), "the folder was made: {:?}", stage.told.borrow());
        // Whoever presses the button wants it.
        stage.cloud(cx, |cloud, cx| cloud.exchange(cx));
        check!(stage.until(cx, |cloud, _| !cloud.busy() && cloud.trouble(Kind::Dropbox).is_none()).await, "{:?}", stage.lines(cx));
        check!(stage.folder.join("there/Apps/Bokks/orbit-progress-v1.json").is_file(), "it was not made");
        Ok(())
    });
    clear(&folder);
}

#[test]
fn a_book_that_cannot_be_deleted_whole() {
    use std::os::windows::fs::OpenOptionsExt;
    let folder = folder("found-delete");
    let place = folder.clone();
    headless(async move |cx| {
        let library = place.join("Library");
        fs::create_dir_all(&library).unwrap();
        let file = place.join("golden.epub");
        fs::write(&file, golden::epub()).unwrap();
        let model = cx.update(|cx| model(&library, cx));
        cx.update(|cx| model.update(cx, |model, cx| model.bring(&file, cx))).await;
        let id = cx.update(|cx| model.read(cx).shelf().books[0].id.clone());
        let told = Rc::new(RefCell::new(Vec::new()));
        let list = told.clone();
        cx.update(|cx| cx.subscribe(&model, move |_, event: &Event, _| list.borrow_mut().push(event.clone())).detach());
        // A scanner looks into one of its files.
        let held = fs::OpenOptions::new().read(true).share_mode(1).open(library.join("books").join(&id).join("c1.json")).unwrap();
        cx.update(|cx| model.update(cx, |model, cx| model.delete(0, false, cx)));
        cx.background_executor().timer(Duration::from_millis(900)).await;
        drop(held);
        let here = cx.update(|cx| model.read(cx).shelf().books[0].here());
        // The window says that it was not deleted, so he reads on.
        cx.update(|cx| model.update(cx, |model, cx| model.go(0, (2, 3).into(), cx)));
        cx.update(|cx| model.read(cx).library().flush());
        let reading = json(&library.join("reading.json"));
        let book = library.join("books").join(&id).join("book.json").is_file();
        check!(
            !here || (book && reading["progress"][&id]["chapter"] == 2),
            "in the window: {here}, told {:?}; on the disk: book {book}, place {}",
            told.borrow(),
            reading["progress"][&id]
        );
        Ok(())
    });
    clear(&folder);
}

#[test]
fn back_at_the_book_after_some_rounds_that_failed() {
    let folder = folder("found-pause");
    let place = folder.clone();
    headless(async move |cx| {
        let stage = Stage::new(place, cx);
        read_on_the_phone(&stage, cx).await?;
        // An evening without a network: several rounds failed, the last one just now.
        stage.server.lock().trouble = Some("orbit-progress".into());
        for _ in 0..5 {
            stage.cloud(cx, |cloud, cx| cloud.exchange(cx));
            check!(stage.until(cx, |cloud, _| !cloud.busy()).await, "a round without an end");
        }
        // The network is there again. He goes to the library and opens the book once more.
        stage.server.lock().trouble = None;
        let before = stage.server.lock().progress_uploads;
        stage.cloud(cx, |cloud, cx| cloud.present(false, true, cx));
        cx.update(|cx| stage.model.update(cx, |model, cx| model.open(0, cx)));
        stage.cloud(cx, |cloud, cx| cloud.present(true, true, cx));
        cx.background_executor().timer(Duration::from_millis(1500)).await;
        cx.update(|cx| stage.model.update(cx, |model, cx| model.go(0, (1, 3).into(), cx)));
        cx.background_executor().timer(Duration::from_millis(6000)).await;
        let asked = cx.update(|cx| stage.model.read(cx).elsewhere(0).is_some());
        let rounds = stage.server.lock().progress_uploads - before;
        check!(asked, "nobody is asked: {rounds} rounds in the seven seconds since the network is back and the book was opened");
        Ok(())
    });
    clear(&folder);
}

/// The old library while somebody holds one of its two files for a moment: a backup, a scanner, OneDrive.
#[test]
fn an_old_library_that_is_held_for_a_moment() {
    use std::os::windows::fs::OpenOptionsExt;
    let folder = folder("found-old");
    old_library(&folder, 2);
    let old = folder.join("Data");
    let mut state = json(&old.join("state.json"));
    let place = |chapter: usize| {
        let text =
            state["books"][1]["chapters"].as_array().unwrap().iter().map(|c| c["text"].as_str().unwrap().to_owned()).collect::<Vec<_>>();
        let revision = orbit_core::books::text_revision(text.iter().map(String::as_str));
        serde_json::json!({"book-1": {"book_id": "book-1", "title": "", "chapter": chapter, "offset": 7, "percent": 0.4,
            "updated_at": 1_797_000_000 + chapter, "device": "desktop-1", "text_revision": revision}})
    };
    let (before, now) = (place(0), place(2));
    state["progress"] = before;
    fs::write(old.join("state.json"), state.to_string()).unwrap();
    // The state before the last book was added, as the old program keeps it.
    let mut backup = state.clone();
    backup["books"].as_array_mut().unwrap().pop();
    fs::write(old.join("state.backup.json"), backup.to_string()).unwrap();
    let reading = serde_json::json!({"device": "desktop-1", "generation": 1, "progress": now, "reading_seconds": {"book-1": 9000.0},
        "reading_words": {}, "peer_statistics": {}, "conflict_archive": [], "dirty": true, "last_published": "", "last_published_at": 0,
        "log": [], "spread": true, "turn_style": "Slide"});
    fs::write(old.join("reading.json"), reading.to_string()).unwrap();
    let mut said = Vec::new();
    for held in ["nothing", "reading.json", "state.json"] {
        let new = folder.join(format!("Library-{held}"));
        let file = fs::OpenOptions::new().read(true).share_mode(0).open(old.join(held)).ok();
        let taken = legacy::take_over(&old, &new, &mut |_, _| ());
        drop(file);
        let made = json(&new.join("reading.json"));
        said.push(format!(
            "{held} held: {}, books {}, chapter {}, seconds {}",
            if taken.is_ok() { "taken over" } else { "refused" },
            fs::read_dir(new.join("books")).map_or(0, |all| all.count()),
            made["progress"]["book-1"]["chapter"],
            made["peers"]["book-1"]["desktop-1"]["seconds"]
        ));
    }
    clear(&folder);
    assert!(said[1].contains("refused") && said[2].contains("refused"), "{said:#?}");
}

/// He signs out while a book is on its way: it does not arrive afterwards.
#[test]
fn signing_out_ends_a_download() {
    let folder = folder("out");
    let place = folder.clone();
    headless(async move |cx| {
        let stage = Stage::new(place, cx);
        let text = golden::txt().repeat(4000);
        stage.lay("big.txt", &text);
        stage.server.lock().pace = Some(text.len() as u64);
        check!(stage.sign_in(cx).await, "not signed in");
        check!(stage.until(cx, |_, model| index(model, "big").is_some()).await, "no book");
        stage.cloud(cx, |cloud, cx| cloud.fetch(0, cx));
        check!(stage.until(cx, |cloud, _| cloud.fetching(0).is_some_and(|share| share > 0.1)).await, "nothing comes");
        stage.cloud(cx, |cloud, cx| cloud.leave(Kind::Dropbox, cx));
        cx.background_executor().timer(Duration::from_millis(2500)).await;
        let state = cx.update(|cx| stage.model.read(cx).shelf().books[0].state);
        let events = stage.told.borrow().clone();
        check!(
            state == State::Cloud && !events.contains(&CloudEvent::Here(0)),
            "signed out, and then {state:?} {events:?} {:?}",
            stage.lines(cx)
        );
        Ok(())
    });
    clear(&folder);
}

/// Another account, in which the folder of his own is not there: nobody has asked for it to be made.
#[test]
fn another_account_gets_no_folder_that_nobody_wanted() {
    let folder = folder("account");
    let place = folder.clone();
    headless(async move |cx| {
        let stage = Stage::new(place, cx);
        fs::create_dir_all(stage.folder.join("there/My/Library")).unwrap();
        cx.update(|cx| prefs::change(cx, |prefs| prefs.cloud.root = "/My/Library".into()));
        check!(stage.sign_in(cx).await, "not signed in: {:?} {:?}", stage.told.borrow(), stage.lines(cx));
        stage.cloud(cx, |cloud, cx| cloud.leave(Kind::Dropbox, cx));
        // The other account has nothing of it.
        fs::remove_dir_all(stage.folder.join("there/My")).unwrap();
        stage.cloud(cx, |cloud, cx| {
            cloud.sign_in(Kind::Dropbox, cx);
            cloud.give_code(" mock-code ", cx);
        });
        check!(stage.until(cx, |cloud, _| cloud.account(Kind::Dropbox) == Account::In).await, "not signed in again");
        check!(stage.until(cx, |cloud, _| !cloud.busy()).await, "a round without an end");
        cx.background_executor().timer(Duration::from_millis(500)).await;
        let (made, trouble) = (stage.folder.join("there/My").exists(), stage.cloud(cx, |cloud, _| cloud.trouble(Kind::Dropbox)));
        check!(!made && trouble.is_some(), "the folder was made: {made}, trouble {trouble:?}, {:?}", stage.lines(cx));
        Ok(())
    });
    clear(&folder);
}
