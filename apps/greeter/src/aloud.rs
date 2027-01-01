//! Reads the login screen aloud, if whoever sets up the computer wants that. Nobody else starts anything here, so what the
//! reader needs to hear of the screen has to begin with it.

use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Child, Command, Stdio};

use plumora_base::complain;
use plumora_base::manager::Places;
use plumora_base::reader::{ORCA, Reader};

/// Where programs find the bus of the session.
const BUS: &str = "DBUS_SESSION_BUS_ADDRESS";

/// The screen tells the reader over this what it shows.
pub struct Bus {
    address: String,
    /// One of our own, which goes with this.
    own: Option<Child>,
}

impl Bus {
    /// That of whoever is logged in. Not every system makes one for the login screen, and then it makes its own.
    pub fn find(surroundings: &[(String, String)], folder: &Path) -> Option<Self> {
        if let Ok(address) = std::env::var(BUS)
            && !address.is_empty()
        {
            return Some(Self { address, own: None });
        }
        let usual = folder.parent().map(|runtime| runtime.join("bus")).filter(|bus| bus.exists());
        if let Some(bus) = usual {
            return Some(Self { address: format!("unix:path={}", bus.display()), own: None });
        }
        Self::begin("dbus-daemon", surroundings, folder)
            .map_err(|error| complain!("plumora-greeter: the login screen is not read aloud without a bus: {error}"))
            .ok()
    }

    fn begin(program: &str, surroundings: &[(String, String)], folder: &Path) -> Result<Self, String> {
        let said = |error: std::io::Error| format!("{program}: {error}");
        let mut command = Command::new(program);
        command.args(["--session", "--nofork", "--nopidfile", "--print-address"]);
        command.arg(format!("--address=unix:path={}", folder.join("bus").display()));
        // What begins on this bus has nothing to say to greetd.
        command.envs(surroundings.iter().cloned()).env_remove("GREETD_SOCK");
        let mut own = command.stdin(Stdio::null()).stdout(Stdio::piped()).spawn().map_err(said)?;
        let mut address = String::new();
        if let Some(output) = own.stdout.take() {
            BufReader::new(output).read_line(&mut address).map_err(said)?;
        }
        let bus = Self { address: address.trim().to_string(), own: Some(own) };
        if bus.address.is_empty() { Err(format!("{program} ends as soon as it begins")) } else { Ok(bus) }
    }

    /// For the screen.
    pub fn place(&self) -> (String, String) {
        (BUS.to_string(), self.address.clone())
    }
}

impl Drop for Bus {
    fn drop(&mut self) {
        if let Some(own) = &mut self.own {
            let _ = own.kill();
            let _ = own.wait();
        }
    }
}

/// Begins the reader. `surroundings` are those of the screen.
pub fn begin(places: &Places, surroundings: &[(String, String)]) -> Reader {
    let display = places.x11.iter().map(|x11| ("DISPLAY".to_string(), x11.clone()));
    let wayland = ("WAYLAND_DISPLAY".to_string(), places.wayland.clone());
    let also = surroundings.iter().cloned().chain([wayland]).chain(display).collect();
    let reader = Reader::start(ORCA, also, |why| {
        complain!("plumora-greeter: the login screen is not read aloud: {why}");
    });
    reader.set(true);
    reader
}

#[cfg(test)]
mod tests {
    use super::Bus;

    #[test]
    fn a_bus_of_its_own_goes_with_it() {
        let folder = std::env::temp_dir().join(format!("plumora-aloud-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let bus = Bus::begin("dbus-daemon", &[], &folder).unwrap();
        let (name, address) = bus.place();
        assert_eq!(name, "DBUS_SESSION_BUS_ADDRESS");
        assert!(address.starts_with(&format!("unix:path={}", folder.join("bus").display())), "{address}");
        let number = bus.own.as_ref().unwrap().id();
        drop(bus);
        assert!(!std::path::Path::new(&format!("/proc/{number}")).exists());
        assert!(Bus::begin("/no/such/bus", &[], &folder).is_err());
        assert!(Bus::begin("true", &[], &folder).is_err());
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
