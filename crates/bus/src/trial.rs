//! A bus of its own for a test.

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};

pub struct Trial {
    daemon: Child,
    pub address: String,
}

impl Trial {
    pub fn new() -> Self {
        Self::at(None)
    }

    /// Where another one was before.
    pub fn at(address: Option<&str>) -> Self {
        let mut daemon = Command::new("dbus-daemon")
            .args(["--session", "--nofork", "--print-address"])
            .args(address.map(|address| format!("--address={address}")))
            .stdout(Stdio::piped())
            .spawn()
            .expect("the tests need dbus-daemon");
        let mut address = String::new();
        BufReader::new(daemon.stdout.take().expect("it was asked for")).read_line(&mut address).expect("it has one");
        Self { daemon, address: address.trim().to_string() }
    }
}

impl Default for Trial {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for Trial {
    fn drop(&mut self) {
        let _ = self.daemon.kill();
        let _ = self.daemon.wait();
    }
}
