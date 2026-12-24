//! Keys. A key becomes an action, and the action goes from the element that has the keyboard outwards: field, layer,
//! screen, program. A screen answers one with `.on_action(cx.listener(|this, _: &Contents, window, cx| ...))` on its root; what it
//! does not answer, the program does (see `app.rs`).
//!
//! On Windows gpui names letters by their place on the keyboard, so the Russian layout needs nothing special.
use gpui::*;

actions!(
    orbit,
    [
        /// Escape: closes what is open, then the search, then leads from the reader to the library, from the settings to where one was.
        Back,
        Find,
        ToLibrary,
        ToReader,
        ToStats,
        ToSettings,
        WholeScreen,
        // Along a shelf or through periods.
        Left,
        Right,
        Up,
        Down,
        First,
        Last,
        /// Enter: the thing that is chosen.
        Open,
        // In the reader.
        Next,
        Previous,
        NextChapter,
        PreviousChapter,
        ChapterStart,
        ChapterEnd,
        Bookmark,
        Contents,
        /// What is marked on the page, into the clipboard.
        Copy,
        /// The library asks for it: the contents shall be seen, also when they are open already.
        ShowContents,
        Auto,
        Bigger,
        Smaller,
        // While the text is read by itself: the light waits or goes on, quicker or slower.
        Pause,
        Faster,
        Slower,
    ]
);

pub fn bind(cx: &mut App) {
    // Never while somebody types; layers have their own keys.
    let page = |name: &str| format!("{name} && !Field && !Layer");
    let (reader, library, stats) = (page("Reader"), page("Library"), page("Stats"));
    let mut keys = vec![
        KeyBinding::new("escape", Back, None),
        KeyBinding::new("ctrl-f", Find, None),
        KeyBinding::new("ctrl-1", ToLibrary, None),
        KeyBinding::new("ctrl-2", ToReader, None),
        KeyBinding::new("ctrl-3", ToStats, None),
        KeyBinding::new("ctrl-4", ToSettings, None),
        KeyBinding::new("ctrl-,", ToSettings, None),
        KeyBinding::new("f11", WholeScreen, None),
    ];
    for name in [&library, &stats] {
        let on = Some(name.as_str());
        keys.extend([
            KeyBinding::new("left", Left, on),
            KeyBinding::new("right", Right, on),
            KeyBinding::new("up", Up, on),
            KeyBinding::new("down", Down, on),
            KeyBinding::new("home", First, on),
            KeyBinding::new("end", Last, on),
            KeyBinding::new("enter", Open, on),
        ]);
    }
    let on = Some(reader.as_str());
    for key in ["right", "down", "pagedown", "space"] {
        keys.push(KeyBinding::new(key, Next, on));
    }
    for key in ["left", "up", "pageup", "shift-space"] {
        keys.push(KeyBinding::new(key, Previous, on));
    }
    for key in ["+", "=", "ctrl-+", "ctrl-="] {
        keys.push(KeyBinding::new(key, Bigger, on));
    }
    for key in ["-", "ctrl--"] {
        keys.push(KeyBinding::new(key, Smaller, on));
    }
    keys.extend([
        KeyBinding::new("ctrl-right", NextChapter, on),
        KeyBinding::new("ctrl-left", PreviousChapter, on),
        KeyBinding::new("home", ChapterStart, on),
        KeyBinding::new("end", ChapterEnd, on),
        KeyBinding::new("b", Bookmark, on),
        KeyBinding::new("c", Contents, on),
        KeyBinding::new("a", Auto, on),
        // Behind the last page: on with the next book.
        KeyBinding::new("enter", Open, on),
    ]);
    // Also while the menu of the marked words is open; a field has its own.
    keys.push(KeyBinding::new("ctrl-c", Copy, Some("Reader && !Field")));
    // The keys that turned the pages lead the light then: the reader adds "Light" to the context of its page.
    let light = format!("{reader} && Light");
    let on = Some(light.as_str());
    keys.extend([KeyBinding::new("space", Pause, on), KeyBinding::new("up", Faster, on), KeyBinding::new("down", Slower, on)]);
    cx.bind_keys(keys);
}
