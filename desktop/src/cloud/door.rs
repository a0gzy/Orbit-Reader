//! The way to a cloud for any thread: one session for each of them, opened when somebody needs it.
use super::vault;
use crate::{model::lock, start};
use orbit_core::{
    drive::{self, Drive},
    dropbox::{self, Dropbox},
    partner::{Kind, Partner},
    trouble::{Code, Trouble},
};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicU64, Ordering::SeqCst},
};

/// Nobody gets this far with a trial: without a server another one stands in, see `stand_in`.
const NO_TRIAL: &str = "a trial never comes to a real cloud";

/// With what a session is opened: the settings of one cloud.
#[derive(Clone, Debug, PartialEq)]
pub enum With {
    Dropbox(dropbox::Config),
    Drive(drive::Config),
}

impl With {
    pub fn cloud(&self) -> Kind {
        match self {
            Self::Dropbox(_) => Kind::Dropbox,
            Self::Drive(_) => Kind::Drive,
        }
    }

    /// The name of our app there. A sign-in belongs to the app it was made for.
    pub fn key(&self) -> &str {
        match self {
            Self::Dropbox(config) => &config.app_key,
            Self::Drive(config) => &config.client_id,
        }
    }

    /// A local server stands in for this cloud.
    pub fn is_played(&self) -> bool {
        match self {
            Self::Dropbox(config) => config.test_server.is_some(),
            Self::Drive(config) => config.test_server.is_some(),
        }
    }
}

/// A session with one of the clouds. It renews its own access, so it is good for as long as the program runs.
#[derive(Clone)]
pub enum Client {
    Dropbox(Arc<Dropbox>),
    Drive(Arc<Drive>),
}

impl Client {
    pub fn partner(&self) -> &dyn Partner {
        match self {
            Self::Dropbox(client) => client.as_ref(),
            Self::Drive(client) => client.as_ref(),
        }
    }

    /// The files of Moon+ Reader lie there and nowhere else.
    pub fn dropbox(&self) -> Option<&Dropbox> {
        match self {
            Self::Dropbox(client) => Some(client),
            Self::Drive(_) => None,
        }
    }
}

/// A session, with what it was opened, and in which era of the door.
struct Session {
    with: With,
    device: String,
    era: u64,
    client: Client,
}

#[derive(Clone)]
pub struct Door {
    with: With,
    session: Arc<Mutex<Option<Session>>>,
    /// Goes up whenever somebody signs in or out: a session of before is not used any more. Nobody has to wait for that until a thread has
    /// its answer from the cloud.
    era: Arc<AtomicU64>,
}

impl Door {
    pub fn new(with: With) -> Self {
        Self { with, session: Arc::default(), era: Arc::default() }
    }

    /// The same door with these settings.
    pub fn with(&self, with: With) -> Self {
        Self { with, ..self.clone() }
    }

    pub fn cloud(&self) -> Kind {
        self.with.cloud()
    }

    pub fn key(&self) -> &str {
        self.with.key()
    }

    pub fn era(&self) -> u64 {
        self.era.load(SeqCst)
    }

    /// The session. Its first request goes for the access too, so it is there also without a network. `device` is the id of this computer in the
    /// exchange: in Google Drive its file is called after it. Reads the vault: only off the main thread.
    pub fn open(&self, device: &str) -> Result<Client, Trouble> {
        let mut session = lock(&self.session);
        let era = self.era();
        let same = |known: &&Session| known.era == era && known.with == self.with && known.device == device;
        if let Some(known) = session.as_ref().filter(same) {
            return Ok(known.client.clone());
        }
        let token = self.token()?;
        let client = match &self.with {
            With::Dropbox(config) => Client::Dropbox(Arc::new(Dropbox::open(config, &token)?)),
            With::Drive(config) => Client::Drive(Arc::new(Drive::open(config, drive::renewing(config, &token)?, device)?)),
        };
        *session = Some(Session { with: self.with.clone(), device: device.to_owned(), era, client: client.clone() });
        Ok(client)
    }

    /// A stand-in takes any token, and the real one stays where it is. A folder for trials never comes to a real cloud.
    fn token(&self) -> Result<String, Trouble> {
        if self.with.is_played() {
            return Ok("test-token".to_owned());
        }
        if start::is_trial() {
            return Err(NO_TRIAL.into());
        }
        vault::read(self.cloud(), self.key())?.ok_or_else(|| self.cloud().trouble(Code::SignedOut))
    }

    /// Somebody signed in or out: the next one opens a new session.
    pub fn close(&self) {
        self.era.fetch_add(1, SeqCst);
    }

    /// Keeps what the cloud gave for a sign-in, in place of the one before.
    pub fn keep(&self, token: &str) -> Result<(), String> {
        self.close();
        if self.is_real() { vault::write(self.cloud(), self.key(), token) } else { Ok(()) }
    }

    /// Forgets the sign-in on this computer, and only that. Google is never asked to take the grant back: that would sign out the phone and
    /// every other device with it. The door is closed before, by whoever signs out: this may come late, when the next one is in already.
    pub fn forget(&self) -> Result<(), String> {
        if self.is_real() { vault::forget(self.cloud(), self.key()) } else { Ok(()) }
    }

    /// Whether the sign-in is that of a person, not of a trial.
    fn is_real(&self) -> bool {
        !self.with.is_played() && !start::is_trial()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_trial_never_comes_to_a_real_cloud() {
        let google = drive::Config { client_id: "id".into(), client_secret: "secret".into(), test_server: None };
        for with in [With::Dropbox(dropbox::Config { app_key: "key".into(), ..Default::default() }), With::Drive(google)] {
            let door = Door::new(with);
            assert_eq!(door.open("desktop-1").err(), Some(NO_TRIAL.into()));
            // Neither does it touch what a person has kept.
            assert!(!door.is_real() && door.keep("token").is_ok() && door.forget().is_ok());
        }
    }

    #[test]
    fn a_session_holds_until_somebody_signs_in_or_out_and_for_one_device() {
        // Nobody listens there, and nobody has to: a session is there without a network.
        let played = |root: &str| dropbox::Config {
            app_key: "mock".into(),
            root: root.into(),
            test_server: Some("http://127.0.0.1:9".into()),
            ..Default::default()
        };
        let door = Door::new(With::Dropbox(played("/Apps/Books")));
        let is = |one: &Client, two: &Client| match (one, two) {
            (Client::Dropbox(one), Client::Dropbox(two)) => Arc::ptr_eq(one, two),
            (Client::Drive(one), Client::Drive(two)) => Arc::ptr_eq(one, two),
            _ => false,
        };
        let first = door.open("a").unwrap();
        assert!(is(&first, &door.open("a").unwrap()) && !is(&first, &door.open("b").unwrap()));
        assert!(!is(&door.open("b").unwrap(), &door.with(With::Dropbox(played("/Mine"))).open("b").unwrap()));
        let before = door.open("b").unwrap();
        door.close();
        assert!(!is(&before, &door.open("b").unwrap()));
    }
}
