//! A portal on a bus of its own, with a session that the test plays.

use std::os::unix::net::UnixListener;
use std::path::PathBuf;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use plumora_bus::Trial;
use plumora_link::{Asker, SessionAct, hear_session};
use zbus::{Connection, connection};

use crate::bus::{NAME, live};

pub struct Trying {
    pub bus: Trial,
    pub session: UnixListener,
    place: PathBuf,
}

impl Trying {
    pub fn new(name: &str) -> Self {
        let place = std::env::temp_dir().join(format!("plumora-portal-{}-{name}", std::process::id()));
        let (bus, session) = (Trial::new(), UnixListener::bind(&place).unwrap());
        let (address, there) = (bus.address.clone(), place.clone());
        thread::spawn(move || live(Some(&address), Arc::new(move || Ok(there.clone()))));
        Self { bus, session, place }
    }

    pub fn connect(&self, name: Option<&str>) -> Connection {
        let builder = connection::Builder::address(self.bus.address.as_str());
        let builder = name.into_iter().fold(builder, connection::Builder::name);
        let connection = zbus::block_on(builder.build()).unwrap();
        for _ in 0..200 {
            let is_there = plumora_bus::ask(&connection, "NameHasOwner", &(NAME,)).unwrap();
            if is_there.body().deserialize::<bool>().unwrap() {
                return connection;
            }
            thread::sleep(Duration::from_millis(20));
        }
        panic!("the portal does not come");
    }

    pub fn hear(&self) -> (SessionAct, Asker) {
        hear_session(self.session.accept().unwrap().0).unwrap()
    }
}

impl Drop for Trying {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.place);
    }
}
