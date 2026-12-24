//! What the tests share. Words and tables: Russian belongs into `text/`, so it lies in `text/tests/` and a test names it by its
//! key, the file and a key in it, `rows("titles.parts")`. And a program without windows, for entities, threads and real letters.
use crate::model::Model;
use gpui::{App, AppContext as _, AsyncApp, Entity};
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::{cell::RefCell, path::Path, rc::Rc, sync::Mutex};

fn value(key: &str) -> Value {
    let (file, name) = key.split_once('.').unwrap_or_else(|| panic!("{key}: a file and a key are expected"));
    let json = match file {
        "letters" => include_str!("../text/tests/letters.json"),
        "numbers" => include_str!("../text/tests/numbers.json"),
        "reader" => include_str!("../text/tests/reader.json"),
        "titles" => include_str!("../text/tests/titles.json"),
        other => panic!("no samples of {other}"),
    };
    let mut all: Value = serde_json::from_str(json).unwrap_or_else(|error| panic!("{file}: {error}"));
    all.get_mut(name).unwrap_or_else(|| panic!("{key} is not there")).take()
}

/// The rows of a table.
pub fn rows<T: DeserializeOwned>(key: &str) -> Vec<T> {
    serde_json::from_value(value(key)).unwrap_or_else(|error| panic!("{key}: {error}"))
}

/// One text.
pub fn text(key: &str) -> String {
    serde_json::from_value(value(key)).unwrap_or_else(|error| panic!("{key}: {error}"))
}

/// Paragraphs of an invented story.
pub fn prose() -> Vec<&'static str> {
    include_str!("../text/tests/prose.txt").lines().filter(|line| !line.trim().is_empty()).collect()
}

/// Deletes the folder of a test. The program writes in the background, the last time after its end: then the folder is there once more.
pub fn clear(folder: &Path) {
    let gone = (0..150).any(|_| {
        let _ = std::fs::remove_dir_all(folder);
        std::thread::sleep(std::time::Duration::from_millis(20));
        !folder.exists()
    });
    assert!(gone, "{} is still in use", folder.display());
}

/// The model of a data folder, for tests in a program without windows.
pub fn model(data: &Path, cx: &mut App) -> Entity<Model> {
    let data = data.to_owned();
    cx.new(|cx| Model::new(data, false, cx))
}

/// Runs a test inside a program without windows; its result comes out of there, because a panic inside would end everything.
pub fn headless(test: impl AsyncFnOnce(&mut AsyncApp) -> Result<(), String> + 'static) {
    // One program at a time in this process.
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|error| error.into_inner());
    let result = Rc::new(RefCell::new(Err("the test did not end".to_owned())));
    let out = result.clone();
    gpui_platform::headless().run(move |cx| {
        cx.spawn(async move |cx| {
            *out.borrow_mut() = test(cx).await;
            cx.update(|cx| cx.quit());
        })
        .detach();
    });
    let result = result.borrow().clone();
    if let Err(error) = result {
        panic!("{error}");
    }
}

/// `assert!` for those tests.
macro_rules! check {
    ($what:expr, $($text:tt)+) => {
        let right: bool = $what;
        if !right {
            return Err(format!("line {}: {}", line!(), format!($($text)+)));
        }
    };
}
pub(crate) use check;
