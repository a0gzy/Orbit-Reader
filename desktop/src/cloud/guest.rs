//! A round on its thread: the clouds that are asked in it, and how it went with each of them. The core does the exchange itself.
use super::{
    Kind,
    door::{Client, Door},
};
use crate::model::{Library, lock};
use orbit_core::{
    Progress, Snapshot,
    cloud::{Asked, exchange},
    partner::{File, Heard, Partner, Reply, Told},
    trouble::Trouble,
};
use std::{
    collections::BTreeSet,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering::SeqCst},
    },
};

/// How a round went with every cloud that was to be asked.
pub type Ends = Vec<(Kind, Result<(), Trouble>)>;

/// What a round needs besides the library.
#[derive(Clone)]
pub struct Plan {
    /// Whom it asks, and who is waited for without being asked.
    pub doors: Vec<Door>,
    pub resting: Vec<Kind>,
    /// Nobody has seen the folder in Dropbox yet, and nobody has asked for a new one: an exchange would make it and say that all is well, while
    /// the other devices use another one. It is looked for first.
    pub unseen: bool,
    /// Places are exchanged with Moon+ Reader too.
    pub moon: bool,
    /// The book that is read: its place is offered to Moon+ Reader.
    pub current: Option<String>,
    /// Those that have said what the other devices know, as the round goes on.
    pub heard: Arc<[AtomicBool; 2]>,
}

impl Plan {
    /// Those that have not answered yet while others have.
    pub fn is_held_up(&self) -> bool {
        let heard = self.doors.iter().filter(|door| self.has_heard(door.cloud())).count();
        0 < heard && heard < self.doors.len()
    }

    fn has_heard(&self, cloud: Kind) -> bool {
        self.heard[cloud as usize].load(SeqCst)
    }

    /// The same round without those that have not answered yet: they are waited for, but not here.
    pub fn without_the_silent(mut self) -> Self {
        let silent: Vec<Kind> = self.doors.iter().map(Door::cloud).filter(|cloud| !self.has_heard(*cloud)).collect();
        self.doors.retain(|door| !silent.contains(&door.cloud()));
        self.resting.extend(silent);
        Self { heard: Arc::default(), ..self }
    }

    /// Asks them all at the same time and tells each what is known here. How it went, and the places of this computer that gave way.
    pub fn run(&self, library: &Library) -> (Ends, Vec<Progress>) {
        let device = lock(library.shelf()).device().to_owned();
        let (mut guests, mut ends, mut resting) = (Vec::new(), Ends::new(), self.resting.clone());
        for door in &self.doors {
            match door.open(&device) {
                Ok(client) => {
                    let unseen = self.unseen && door.cloud() == Kind::Dropbox;
                    guests.push(Guest { client, unseen, heard: &self.heard[door.cloud() as usize] });
                }
                Err(trouble) => {
                    // Nobody has asked it, so the others are not all of them.
                    resting.push(door.cloud());
                    ends.push((door.cloud(), Err(trouble)));
                }
            }
        }
        let partners: Vec<&dyn Partner> = guests.iter().map(|guest| guest as &dyn Partner).collect();
        let moon = guests.iter().find_map(|guest| guest.client.dropbox()).filter(|_| self.moon);
        let round = exchange(library.shelf(), &Asked { partners: &partners, resting: &resting, moon }, self.current.as_deref());
        ends.extend(round.ends);
        (ends, round.replaced)
    }
}

/// A cloud as a round asks it.
struct Guest<'a> {
    client: Client,
    /// See \`Plan\`.
    unseen: bool,
    heard: &'a AtomicBool,
}

impl Partner for Guest<'_> {
    fn kind(&self) -> Kind {
        self.client.partner().kind()
    }

    fn books(&self) -> Result<Vec<File>, Trouble> {
        self.client.partner().books()
    }

    fn read(&self, file: &File, start: u64, len: Option<u64>) -> Result<Reply, Trouble> {
        self.client.partner().read(file, start, len)
    }

    fn put_book_with(&self, name: &str, bytes: Vec<u8>, told: &mut dyn FnMut(u64, u64) -> bool) -> Result<(), Trouble> {
        self.client.partner().put_book_with(name, bytes, told)
    }

    fn app_file(&self, name: &str) -> Result<Option<(Vec<u8>, u64)>, Trouble> {
        self.client.partner().app_file(name)
    }

    fn put_app_file(&self, name: &str, bytes: Vec<u8>) -> Result<(), Trouble> {
        self.client.partner().put_app_file(name, bytes)
    }

    fn hear(&self, known: &BTreeSet<String>) -> Result<Heard, Trouble> {
        if self.unseen {
            self.client.partner().books()?;
        }
        let heard = self.client.partner().hear(known)?;
        self.heard.store(true, SeqCst);
        Ok(heard)
    }

    fn tell(&self, snapshot: &Snapshot, heard: &Heard) -> Result<Told, Trouble> {
        self.client.partner().tell(snapshot, heard)
    }
}
