//! A sentence that says what happened and goes away by itself: a book was added, a file could not be read.
use super::{
    motion::{Ease, Moves},
    rest,
};
use gpui::{Context, SharedString, Task};
use std::time::Duration;

/// Time to read it.
const STAYS: Duration = Duration::from_secs(5);

/// The state; a screen draws it where it likes. Belongs into the `step` of the view.
pub struct Note {
    text: SharedString,
    share: Ease,
    leaving: Option<Task<()>>,
}

impl Default for Note {
    fn default() -> Self {
        Self { text: SharedString::default(), share: Ease::new(0.).time(Duration::from_millis(200)), leaving: None }
    }
}

impl Note {
    /// Says something, in the place of what was said before. `note` finds this note in its view again.
    pub fn say<V: 'static>(&mut self, text: impl Into<SharedString>, cx: &mut Context<V>, note: fn(&mut V) -> &mut Self) {
        self.text = text.into();
        self.share.to(1.);
        self.leaving = Some(cx.spawn(async move |view, cx| {
            rest(STAYS, cx).await;
            let _ = view.update(cx, |view, cx| {
                note(view).share.to(0.);
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// The words and how much they are seen, 0 to 1; nothing when there is nothing to say.
    pub fn get(&self) -> Option<(SharedString, f32)> {
        (self.share.at > 0.).then(|| (self.text.clone(), self.share.at))
    }
}

impl Moves for Note {
    fn step(&mut self) -> bool {
        self.share.step()
    }
}
