//! Switching the computer off, starting it anew and letting it sleep. logind does it, and where there is no systemd
//! elogind offers the same. Without both there is only the way out of the session, which needs nobody.

mod guard;
mod login;

use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::Duration;

pub use guard::{Reason, guard};
use login::Login;
use plumora_link::{Leave, LeaveAct, NotLeft, State, Ways, WhyNot};

/// Whether it can be done is said at once.
const PATIENCE: Duration = Duration::from_secs(5);
/// Nobody has to hurry with a password.
const LONG_PATIENCE: Duration = Duration::from_secs(600);

enum Event {
    Does(LeaveAct),
    Failed(NotLeft),
}

pub struct Leaving(Sender<Event>);

impl Leaving {
    /// Goes on as long as the process. `tell` hears what the computer can do, now and whenever somebody has it looked
    /// for. Without the address of a bus it is that of the system.
    pub fn start(address: Option<String>, tell: impl Fn(State) + Send + 'static) -> Self {
        let (events, heard) = channel();
        let own = events.clone();
        thread::spawn(move || follow(address.as_deref(), &own, &heard, &tell));
        Self(events)
    }

    /// It is begun, and only what goes wrong is told: after the rest there may be nobody to hear it.
    pub fn act(&self, does: LeaveAct) -> Result<(), String> {
        self.0.send(Event::Does(does)).map_err(|_| "the service for leaving is not there".to_string())
    }
}

fn follow(address: Option<&str>, events: &Sender<Event>, heard: &Receiver<Event>, tell: &dyn Fn(State)) {
    let mut ways = look(address, 0);
    tell(State::Ways(ways.clone()));
    while let Ok(event) = heard.recv() {
        match event {
            Event::Does(LeaveAct::Look(number)) => ways = look(address, number),
            Event::Does(LeaveAct::Go { leave, anyway }) => {
                ways.failed = None;
                go(address, leave, anyway, events.clone());
            }
            Event::Failed(failed) => ways.failed = Some(failed),
        }
        tell(State::Ways(ways.clone()));
    }
}

fn look(address: Option<&str>, number: u32) -> Ways {
    let looked = Login::new(address, PATIENCE).and_then(|login| {
        let looked = login.look();
        login.end();
        looked
    });
    let (all, blocks) = match looked {
        Ok(looked) => looked,
        Err(error) => {
            // The desktop starts with a look, and it is enough to say it once.
            if number == 0 {
                plumora_base::complain!("plumora-daemon: nobody can switch the computer off: {error}");
            }
            Default::default()
        }
    };
    Ways { look: number, all, blocks, failed: None }
}

/// Somebody may be asked for a password meanwhile.
fn go(address: Option<&str>, leave: Leave, anyway: bool, events: Sender<Event>) {
    let address = address.map(String::from);
    thread::spawn(move || {
        let done = Login::new(address.as_deref(), LONG_PATIENCE).and_then(|login| {
            let done = login.go(leave, anyway);
            login.end();
            done
        });
        if let Err(error) = done {
            plumora_base::complain!("plumora-daemon: {leave:?} is not possible: {error}");
            // Whoever does not hear it any more has gone with the session.
            let _ = events.send(Event::Failed(NotLeft { leave, why: why(&error) }));
        }
    });
}

fn why(error: &zbus::Error) -> WhyNot {
    let name = plumora_bus::refusal(error).map(|(name, _)| name).unwrap_or_default();
    match name.rsplit('.').next().unwrap_or_default() {
        "AccessDenied" | "InteractiveAuthorizationRequired" | "NotAuthorized" => WhyNot::NotAllowed,
        "BlockedByInhibitorLock" | "OperationInProgress" => WhyNot::Blocked,
        "SleepVerbNotSupported" | "NotSupported" | "ServiceUnknown" | "UnknownMethod" => WhyNot::Unable,
        _ => WhyNot::Other,
    }
}
