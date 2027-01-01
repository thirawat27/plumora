//! What only the system itself knows of the network and the sound, which may take a while.

use plumora_why::{Ground, sound_answers};

use crate::service::Service;

#[derive(Clone)]
pub struct Under {
    pub ground: Ground,
    pub sound_answers: bool,
}

impl Under {
    /// Whoever wants to know it has asked for it, so the servers for names are asked as well.
    pub fn service() -> Service<Self> {
        Service::new(|| Ok(Self { ground: Ground::read(true), sound_answers: sound_answers() }))
    }
}
