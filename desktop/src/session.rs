//! What the window looked like when the program was closed: place, size, maximised or not, and the screen. The next start finds it
//! again in `program.json` of the data folder. What the command line says wins, and a place that is on no screen any more is not used.
use crate::{
    app::Screen,
    ui::win32::{self, Hwnd, Rect},
};
use serde::{Deserialize, Serialize};

/// Its name among the things that are remembered.
pub const KEY: &str = "window";

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Session {
    pub stand: Option<Stand>,
    pub maximised: bool,
    pub screen: Option<Screen>,
}

/// Where a window stands while it is not maximised, in pixels of the screen: its corner, and the size of what it shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stand {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Stand {
    /// The strip the window is moved by, without its ends: with less than this on a screen nobody could fetch the window back.
    fn grip(self) -> Rect {
        let end = (self.w / 4).min(200);
        Rect { left: self.x + end, top: self.y, right: self.x + self.w - end, bottom: self.y + 30 }
    }

    /// The same place on a screen that leaves this area free, never larger than it.
    fn inside(self, area: Rect) -> Self {
        Self { w: self.w.min(area.right - area.left), h: self.h.min(area.bottom - area.top), ..self }
    }

    /// Nothing when the screen it stood on is gone.
    pub fn seen(self) -> Option<Self> {
        if self.w <= 0 || self.h <= 0 {
            return None;
        }
        win32::free_area(self.grip()).map(|area| self.inside(area))
    }
}

impl Session {
    /// The window as it is now. One that is minimised or fills the whole screen keeps the place it had before.
    pub fn of(self, window: Hwnd, screen: Screen) -> Self {
        let now = Self { screen: Some(screen), ..self };
        match win32::state(window) {
            win32::State::Normal => {
                let (outer, (w, h)) = (win32::outer(window), win32::client(window));
                Self { stand: Some(Stand { x: outer.left, y: outer.top, w, h }), maximised: false, ..now }
            }
            win32::State::Maximised => Self { maximised: true, ..now },
            win32::State::Hidden => now,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_that_nobody_could_fetch_is_not_there() {
        let area = win32::work_area();
        let stand = Stand { x: area.left + 40, y: area.top + 30, w: 1200, h: 700 };
        assert_eq!(stand.seen(), Some(stand.inside(area)));
        assert_eq!(Stand { x: 90_000, ..stand }.seen(), None);
        assert_eq!(Stand { y: -90_000, ..stand }.seen(), None);
        assert_eq!(Stand::default().seen(), None);
    }

    #[test]
    fn a_smaller_screen_gets_a_smaller_window() {
        let area = Rect { left: 0, top: 0, right: 1366, bottom: 728 };
        let stand = Stand { x: 10, y: 10, w: 1920, h: 700 };
        assert_eq!(stand.inside(area), Stand { w: 1366, ..stand });
    }

    #[test]
    fn it_is_read_again_and_an_older_one_too() {
        let session = Session { stand: Some(Stand { x: 1, y: 2, w: 1440, h: 900 }), maximised: true, screen: Some(Screen::Stats) };
        let text = serde_json::to_string(&session).unwrap();
        assert_eq!(serde_json::from_str::<Session>(&text).unwrap(), session);
        // One of the prototype names its look too, and older ones the shelf that was seen.
        assert_eq!(serde_json::from_str::<Session>(r#"{"look":"m","example":true}"#).unwrap(), Session::default());
    }
}
