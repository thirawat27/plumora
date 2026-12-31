//! With a real bus, and a stand-in on it for logind. The real one is never asked.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use plumora_bus::Trial;
use plumora_leave::Leaving;
use plumora_link::{Leave, LeaveAct, NotLeft, State, WayOut, Ways, WhyNot};
use zbus::message::Header;
use zbus::{Connection, connection, fdo};

type Inhibitor = (&'static str, &'static str, &'static str, &'static str, u32, u32);

struct Login {
    done: Sender<String>,
    /// Without `PowerOffWithFlags`, as elogind.
    is_old: bool,
    refuses: bool,
}

#[zbus::interface(name = "org.freedesktop.login1.Manager")]
impl Login {
    fn can_suspend(&self) -> &str {
        "yes"
    }

    fn can_hibernate(&self) -> &str {
        "na"
    }

    fn can_reboot(&self) -> &str {
        "challenge"
    }

    fn can_power_off(&self) -> &str {
        "yes"
    }

    fn list_inhibitors(&self) -> Vec<Inhibitor> {
        vec![
            ("sleep", "NetworkManager", "Turns the radio off", "delay", 0, 1),
            ("shutdown:sleep", "Discs", "Writes a disc", "block", 1000, 2),
            ("shutdown:sleep", "Discs", "Writes a disc", "block", 1000, 3),
        ]
    }

    fn can_suspend_then_hibernate(&self) -> &str {
        if self.is_old { "na" } else { "yes" }
    }

    fn suspend_then_hibernate(&self, interactive: bool) {
        self.done.send(format!("deep {interactive}")).unwrap();
    }

    fn suspend(&self, interactive: bool) {
        self.done.send(format!("suspend {interactive}")).unwrap();
    }

    fn power_off(&self, interactive: bool, #[zbus(header)] header: Header<'_>) -> fdo::Result<()> {
        let flags = header.primary().flags();
        self.done.send(format!("off {interactive} {flags:?}")).unwrap();
        if self.refuses { Err(fdo::Error::AccessDenied("no".into())) } else { Ok(()) }
    }

    fn power_off_with_flags(&self, flags: u64) -> fdo::Result<()> {
        if self.is_old {
            return Err(fdo::Error::UnknownMethod("no such thing".into()));
        }
        self.done.send(format!("off with {flags}")).unwrap();
        Ok(())
    }
}

fn login(bus: &Trial, is_old: bool, refuses: bool) -> (Connection, Receiver<String>) {
    let (done, heard) = channel();
    let builder = connection::Builder::address(bus.address.as_str())
        .serve_at("/org/freedesktop/login1", Login { done, is_old, refuses })
        .name("org.freedesktop.login1");
    (zbus::block_on(builder.build()).unwrap(), heard)
}

fn start(address: String) -> (Leaving, Receiver<State>) {
    let (teller, told) = channel();
    let tell = move |state| {
        // The test may be over.
        let _ = teller.send(state);
    };
    (Leaving::start(Some(address), tell), told)
}

fn wait(told: &Receiver<State>, wanted: impl Fn(&Ways) -> bool) -> Ways {
    let until = Instant::now() + Duration::from_secs(10);
    loop {
        let state = told.recv_timeout(until.saturating_duration_since(Instant::now())).expect("it is not told");
        if let State::Ways(ways) = state
            && wanted(&ways)
        {
            return ways;
        }
    }
}

fn next(done: &Receiver<String>) -> String {
    done.recv_timeout(Duration::from_secs(10)).expect("nothing is done")
}

#[test]
fn it_says_what_the_computer_can_do_and_who_is_against_it() {
    let bus = Trial::new();
    let (_login, done) = login(&bus, false, false);
    let (service, told) = start(bus.address.clone());
    service.act(LeaveAct::Look(7)).unwrap();
    let ways = wait(&told, |ways| ways.look == 7);
    let way = |leave, asks| WayOut { leave, asks };
    assert_eq!(ways.all, [way(Leave::Sleep, false), way(Leave::Restart, true), way(Leave::Off, false)]);
    assert_eq!(ways.blocks.len(), 1);
    assert_eq!((ways.blocks[0].who.as_str(), ways.blocks[0].why.as_str()), ("Discs", "Writes a disc"));
    service.act(LeaveAct::Go { leave: Leave::Sleep, anyway: false }).unwrap();
    assert_eq!(next(&done), "suspend true");
    service.act(LeaveAct::Go { leave: Leave::Off, anyway: true }).unwrap();
    assert_eq!(next(&done), "off with 16");
}

#[test]
fn it_hibernates_out_of_its_sleep_only_where_it_can() {
    for (is_old, wanted) in [(false, "deep true"), (true, "suspend true")] {
        let bus = Trial::new();
        let (_login, done) = login(&bus, is_old, false);
        let (service, told) = start(bus.address.clone());
        assert_eq!(wait(&told, |_| true).sleeps_deep, !is_old);
        service.sleep_deep(true);
        service.act(LeaveAct::Go { leave: Leave::Sleep, anyway: false }).unwrap();
        assert_eq!(next(&done), wanted);
    }
}

#[test]
fn an_older_one_is_asked_in_its_own_way() {
    let bus = Trial::new();
    let (_login, done) = login(&bus, true, false);
    let (service, _told) = start(bus.address.clone());
    service.act(LeaveAct::Go { leave: Leave::Off, anyway: true }).unwrap();
    let said = next(&done);
    assert!(said.starts_with("off true") && said.contains("ALLOW_INTERACTIVE_AUTH"), "{said}");
}

#[test]
fn a_refusal_is_told_until_somebody_looks_again() {
    let bus = Trial::new();
    let (_login, _done) = login(&bus, false, true);
    let (service, told) = start(bus.address.clone());
    service.act(LeaveAct::Go { leave: Leave::Off, anyway: false }).unwrap();
    let ways = wait(&told, |ways| ways.failed.is_some());
    assert_eq!(ways.failed, Some(NotLeft { leave: Leave::Off, why: WhyNot::NotAllowed }));
    service.act(LeaveAct::Look(1)).unwrap();
    assert_eq!(wait(&told, |ways| ways.look == 1).failed, None);
}

#[test]
fn without_logind_the_computer_can_do_nothing() {
    let bus = Trial::new();
    for address in [bus.address.clone(), "unix:path=/nowhere/at/all".to_string()] {
        let (service, told) = start(address);
        service.act(LeaveAct::Look(1)).unwrap();
        let ways = wait(&told, |ways| ways.look == 1);
        assert_eq!(ways, Ways { look: 1, ..Ways::default() });
        service.act(LeaveAct::Go { leave: Leave::Off, anyway: false }).unwrap();
        assert!(wait(&told, |ways| ways.failed.is_some()).all.is_empty());
    }
}
