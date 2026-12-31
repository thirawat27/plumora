//! With a real bus, and a stand-in on it for logind that is about to sleep.

use std::io::Read;
use std::os::unix::net::UnixStream;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use plumora_bus::Trial;
use plumora_leave::{Reason, guard};
use zbus::wire::{OwnedFd, OwnedObjectPath};
use zbus::{Connection, connection, fdo};

const PLACE: &str = "/org/freedesktop/login1";
const OWN: &str = "/org/freedesktop/login1/session/c2";
const LONG: Duration = Duration::from_secs(10);

struct Login(Sender<UnixStream>);

#[zbus::interface(name = "org.freedesktop.login1.Manager")]
impl Login {
    #[zbus(name = "GetSessionByPID")]
    fn session(&self, number: u32) -> fdo::Result<OwnedObjectPath> {
        assert_eq!(number, std::process::id());
        Ok(OwnedObjectPath::try_from(OWN).unwrap())
    }

    fn inhibit(&self, what: &str, _who: &str, _why: &str, how: &str) -> OwnedFd {
        assert_eq!((what, how), ("sleep", "delay"));
        let (ours, its) = UnixStream::pair().unwrap();
        self.0.send(ours).unwrap();
        std::os::fd::OwnedFd::from(its).into()
    }
}

fn say(login: &Connection, place: &str, interface: &str, name: &str, about: Option<bool>) {
    let to = None::<&str>;
    let done = match about {
        Some(is) => zbus::block_on(login.emit_signal(to, place, interface, name, &(is,))),
        None => zbus::block_on(login.emit_signal(to, place, interface, name, &())),
    };
    done.unwrap();
}

fn next<T>(heard: &Receiver<T>) -> T {
    heard.recv_timeout(LONG).expect("nothing comes")
}

#[test]
fn the_computer_sleeps_only_when_the_screens_are_locked() {
    let bus = Trial::new();
    let (holds, held) = channel();
    let builder =
        connection::Builder::address(bus.address.as_str()).serve_at(PLACE, Login(holds)).name("org.freedesktop.login1");
    let login = zbus::block_on(builder.build()).unwrap();
    let ((asks, asked), (locks, locked)) = (channel(), channel::<()>());
    guard(Some(bus.address.clone()), move |why| {
        asks.send(why).unwrap();
        locked.recv_timeout(LONG).unwrap();
    });
    let mut hold: UnixStream = next(&held);
    let manager = "org.freedesktop.login1.Manager";
    say(&login, PLACE, manager, "PrepareForSleep", Some(true));
    assert_eq!(next(&asked), Reason::Sleep);
    hold.set_read_timeout(Some(Duration::from_millis(200))).unwrap();
    assert!(hold.read(&mut [0]).is_err(), "it lets go before the screens are locked");
    locks.send(()).unwrap();
    hold.set_read_timeout(Some(LONG)).unwrap();
    assert_eq!(hold.read(&mut [0]).unwrap(), 0);
    // It holds the next sleep up again.
    say(&login, PLACE, manager, "PrepareForSleep", Some(false));
    let _hold = next(&held);
    let session = "org.freedesktop.login1.Session";
    say(&login, "/org/freedesktop/login1/session/other", session, "Lock", None);
    say(&login, OWN, session, "Lock", None);
    assert_eq!(next(&asked), Reason::Asked);
    locks.send(()).unwrap();
    assert!(asked.recv_timeout(Duration::from_millis(100)).is_err(), "another session is not ours");
}
