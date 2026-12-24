//! The way to Dropbox for any thread: one session for the whole program, opened when somebody needs it.
use super::vault;
use crate::{model::lock, start, ui::t};
use orbit_core::dropbox::{Config, Dropbox};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicU64, Ordering::SeqCst},
};

/// Only one thread exchanges at a time; the one that comes later waits here.
type Turn = Arc<Mutex<()>>;

/// A session, with whom it is, and in which era of the door it was opened.
struct Session {
    config: Config,
    era: u64,
    client: Arc<Dropbox>,
}

#[derive(Clone, Default)]
pub struct Door {
    config: Config,
    session: Arc<Mutex<Option<Session>>>,
    /// Goes up whenever somebody signs in or out: a session of before is not used any more. Nobody has to wait for that until a thread has
    /// its answer from Dropbox.
    era: Arc<AtomicU64>,
    pub turn: Turn,
}

impl Door {
    /// The same door with these settings.
    pub fn with(&self, config: Config) -> Self {
        Self { config, ..self.clone() }
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    /// The session. A new one takes a request to Dropbox; it renews its own access from then on. Blocks: only off the main thread.
    pub fn open(&self) -> Result<Arc<Dropbox>, String> {
        let mut session = lock(&self.session);
        let era = self.era.load(SeqCst);
        if let Some(known) = session.as_ref().filter(|known| known.era == era && known.config == self.config) {
            return Ok(known.client.clone());
        }
        let client = Arc::new(Dropbox::connect(&self.config, &self.token()?)?);
        *session = Some(Session { config: self.config.clone(), era, client: client.clone() });
        Ok(client)
    }

    /// A stand-in takes any token, and the real one stays where it is. A folder for trials never comes to the real Dropbox.
    fn token(&self) -> Result<String, String> {
        if orbit_core::dropbox::test_base(&self.config)?.is_some() {
            return Ok("test-token".to_owned());
        }
        if start::is_trial() {
            return Err(t("cloud.trouble.trial").to_string());
        }
        vault::read(&self.config.app_key)?.ok_or_else(|| orbit_core::dropbox::SIGNED_OUT.to_owned())
    }

    /// Somebody signed in or out: the next one opens a new session.
    pub fn close(&self) {
        self.era.fetch_add(1, SeqCst);
    }

    /// Keeps what Dropbox gave for the code.
    pub fn keep(&self, token: &str) -> Result<(), String> {
        self.close();
        if self.is_real() { vault::write(&self.config.app_key, token) } else { Ok(()) }
    }

    pub fn forget(&self) -> Result<(), String> {
        self.close();
        if self.is_real() { vault::forget(&self.config.app_key) } else { Ok(()) }
    }

    /// Whether the sign-in is that of a person, not of a trial.
    fn is_real(&self) -> bool {
        self.config.test_server.is_none() && !start::is_trial()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_trial_never_comes_to_the_real_dropbox() {
        let door = Door::default().with(Config { app_key: "key".into(), ..Config::default() });
        assert_eq!(door.open().err(), Some(t("cloud.trouble.trial").to_string()));
        // Neither does it touch what a person has kept.
        assert!(!door.is_real() && door.keep("token").is_ok() && door.forget().is_ok());
    }
}
