//! With a real bus, and a stand-in on it for logind, which has the button and the lid.

use std::io::Read;
use std::os::unix::net::UnixStream;
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

use plumora_bus::Trial;
use plumora_leave::{Buttons, Own};
use zbus::connection;
use zbus::wire::OwnedFd;

const LONG: Duration = Duration::from_secs(10);

struct Login(Sender<(String, UnixStream)>);

#[zbus::interface(name = "org.freedesktop.login1.Manager")]
impl Login {
    fn inhibit(&self, what: &str, _who: &str, _why: &str, how: &str) -> OwnedFd {
        assert_eq!(how, "block");
        let (ours, its) = UnixStream::pair().unwrap();
        self.0.send((what.into(), ours)).unwrap();
        std::os::fd::OwnedFd::from(its).into()
    }
}

#[test]
fn the_system_does_nothing_with_what_the_desktop_does() {
    let bus = Trial::new();
    let (holds, held) = channel();
    let login = connection::Builder::address(bus.address.as_str())
        .serve_at("/org/freedesktop/login1", Login(holds))
        .name("org.freedesktop.login1");
    let _login = zbus::block_on(login.build()).unwrap();
    let buttons = Buttons::start(Some(bus.address.clone()));
    buttons.set(Own { power: true, lid: false });
    let (what, _power) = held.recv_timeout(LONG).unwrap();
    assert_eq!(what, "handle-power-key");
    buttons.set(Own { power: true, lid: true });
    let (what, mut lid) = held.recv_timeout(LONG).unwrap();
    assert_eq!(what, "handle-lid-switch", "the first is held already");
    buttons.set(Own { power: true, lid: false });
    lid.set_read_timeout(Some(LONG)).unwrap();
    assert_eq!(lid.read(&mut [0]).unwrap(), 0, "it goes back to the system");
}
