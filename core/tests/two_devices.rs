//! A reader with a phone and a tablet, one of them without a network for a
//! while: nothing read on either of them may be lost or counted twice.
use orbit_core::{
    books,
    cloud::{self, sync},
    dropbox::{Config, Dropbox},
    history::{report, Query, Span},
    shelf::Shelf,
    statistics::Counters,
};
use std::{path::PathBuf, sync::Mutex, time::Duration};

#[path = "../examples/mock_dropbox.rs"]
mod mock;

fn folder(name: &str) -> PathBuf {
    let dir = PathBuf::from(format!("target/test-fixtures/{name}-{:x}", rand::random::<u64>()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Positions are compared by the second they were set in.
fn a_moment_later() {
    std::thread::sleep(Duration::from_millis(1100));
}

#[test]
fn reading_without_a_network_is_added_and_never_counted_twice() {
    let root = folder("two-devices-cloud");
    std::fs::create_dir_all(root.join("Apps/Books")).unwrap();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let config = Config {
        app_key: "mock".into(),
        enabled: true,
        test_server: Some(format!("http://{}", listener.local_addr().unwrap())),
        ..Config::default()
    };
    std::thread::spawn(move || mock::serve(root, listener, mock::Shared::default()));
    let client = Dropbox::connect(&config, "refresh").unwrap();
    let device = |name: &str| Mutex::new(Shelf::open(&folder(name), "android").unwrap());
    let (phone, tablet) = (device("two-phone"), device("two-tablet"));
    let exchange = |shelf: &Mutex<Shelf>| -> cloud::Round {
        let round = sync(shelf, &client, None, false);
        assert!(round.complete, "{:?}", round.log);
        round
    };
    let id = phone.lock().unwrap().add("golden.epub", &books::golden::epub()).unwrap().id;
    tablet.lock().unwrap().add("golden.epub", &books::golden::epub()).unwrap();

    // An hour on the phone, which has no network: nobody hears of it yet.
    phone.lock().unwrap().add_reading(&id, 3600., 13_000, 2026122019).unwrap();
    phone.lock().unwrap().set_position(&id, 1, 10).unwrap();
    a_moment_later();
    // Half an hour on the tablet the next morning, further on in the book.
    tablet.lock().unwrap().add_reading(&id, 1800., 6_000, 2026122108).unwrap();
    tablet.lock().unwrap().set_position(&id, 2, 5).unwrap();
    exchange(&tablet);
    // The phone is back: it takes over the place and keeps its own hour.
    let round = exchange(&phone);
    assert_eq!(round.moved, std::slice::from_ref(&id));
    assert_eq!(phone.lock().unwrap().progress(&id).map(|p| (p.chapter, p.offset)), Some((2, 5)));
    a_moment_later();
    // Reading goes on there, from where the tablet stopped, in the same hour
    // of the clock on both devices.
    phone.lock().unwrap().add_reading(&id, 600., 2_000, 2026122108).unwrap();
    phone.lock().unwrap().set_position(&id, 3, 1).unwrap();
    // However often the devices meet, and in whatever order.
    for shelf in [&phone, &tablet, &tablet, &phone, &tablet, &phone] {
        exchange(shelf);
    }

    for shelf in [&phone, &tablet] {
        let shelf = shelf.lock().unwrap();
        assert_eq!(shelf.progress(&id).map(|p| (p.chapter, p.offset)), Some((3, 1)));
        let mut total = Counters::default();
        shelf.statistics(&id).into_values().for_each(|device| total.add(device));
        assert_eq!(total, Counters { seconds: 6000., words: 21_000 });
        let ask = |span, date| {
            report(shelf.history(), &shelf.all_statistics(), Query { span, date, today: 20261222, book: None })
        };
        let day = ask(Span::Day, 20261221);
        assert_eq!(day.total, Counters { seconds: 2400., words: 8_000 });
        // Two devices share the hour of eight: both show, one above the other.
        assert_eq!(day.bars[8].devices, [1800., 600.]);
        let all = ask(Span::All, 0);
        assert_eq!((all.total, all.undated), (total, Counters::default()));
        assert_eq!(all.devices.len(), 2);
    }
}
