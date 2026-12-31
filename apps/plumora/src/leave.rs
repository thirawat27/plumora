//! Logging out, switching off, and starting the desktop anew.

use std::time::{Duration, Instant};

use plumora_link::{Act, Flow, Leave, LeaveAct, SessionAct, State, Talk, Topic, ask_session};

use crate::daemon::talk;
use crate::failure::Failure;

const HOW: [(&str, Leave); 6] = [
    ("lock", Leave::Lock),
    ("log-out", Leave::LogOut),
    ("off", Leave::Off),
    ("restart", Leave::Restart),
    ("sleep", Leave::Sleep),
    ("hibernate", Leave::Hibernate),
];

/// The daemon looks what the computer can do now, and may have only just begun.
const PATIENCE: Duration = Duration::from_secs(6);

/// Shows the choice, or begins with this one. What is not saved is asked for either way.
pub fn begin(how: Option<&str>) -> Result<(), Failure> {
    let leave = match how {
        Some(how) => Some(known(how)?),
        None => None,
    };
    let mut talk = talk()?;
    if let (Some(leave), Some(how)) = (leave, how)
        && !leave.is_of_session()
        && !can(&mut talk, leave)?
    {
        return Err(Failure::Failed(format!("this computer does not let you do that: {how}")));
    }
    Ok(talk.act(Act::Leave(leave))?)
}

fn known(how: &str) -> Result<Leave, Failure> {
    let known = HOW.iter().find(|(name, _)| *name == how).map(|(_, leave)| *leave);
    known.ok_or_else(|| Failure::Asked("one can leave with lock, log-out, off, restart, sleep or hibernate".into()))
}

fn can(talk: &mut Talk, leave: Leave) -> Result<bool, Failure> {
    // What it has known since its start may be old. The number tells the answer from that.
    let number = std::process::id();
    talk.act(Act::Leaving(LeaveAct::Look(number)))?;
    talk.follow(&[Topic::Ways])?;
    let end = Instant::now() + PATIENCE;
    while let Some(state) = talk.state_until(end)? {
        if let State::Ways(ways) = state
            && ways.look == number
        {
            return Ok(ways.all.iter().any(|way| way.leave == leave));
        }
    }
    Ok(false)
}

/// For when nobody is there, so nobody is asked, and whoever blocks it is right.
pub fn sleep_alone(on_battery: bool) -> Result<(), Failure> {
    let mut talk = talk()?;
    talk.follow(&[Topic::Power])?;
    let end = Instant::now() + PATIENCE;
    let mut drains = false;
    while let Some(state) = talk.state_until(end)? {
        if let State::Power(power) = state {
            drains = power.battery.is_some_and(|battery| battery.flow == Flow::Drains);
            break;
        }
    }
    if drains == on_battery {
        talk.act(Act::Leaving(LeaveAct::Go { leave: Leave::Sleep, anyway: false }))?;
    }
    Ok(())
}

/// The session does it, because the daemon starts anew as well, and may be what is broken.
pub fn restart() -> Result<(), Failure> {
    ask(SessionAct::Restart, "no session of Plumora answers")
}

/// They are locked when this returns.
pub fn lock(away: bool) -> Result<(), Failure> {
    ask(SessionAct::Lock { away }, "the screens are not locked")
}

fn ask(act: SessionAct, else_: &str) -> Result<(), Failure> {
    let place = plumora_link::own_session().map_err(Failure::Failed)?;
    ask_session(&place, act).map_err(|error| Failure::Failed(format!("{else_}: {error}")))
}
