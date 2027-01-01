//! The calendars on the internet.

use std::io::{IsTerminal, Write, stdin};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use plumora_link::{Account, AccountAct, AccountStand, Accounts, Act, Secret, State, Topic};
use serde_json::json;

use crate::daemon;
use crate::failure::Failure;

/// The daemon tells what it has at once.
const PATIENCE: Duration = Duration::from_secs(5);

pub fn list(out: &mut impl Write, json: bool) -> Result<(), Failure> {
    for (number, account) in all()?.all.iter().enumerate() {
        if json {
            writeln!(out, "{}", json!({ "number": number + 1, "account": account }))?;
            continue;
        }
        writeln!(out, "{}  {}  {}  {}", number + 1, account.name, account.address, stand(&account.stand))?;
        for calendar in &account.calendars {
            let note = match (calendar.is_used, calendar.can_write) {
                (false, _) => "  (not here)",
                (true, false) => "  (can only be read)",
                _ => "",
            };
            writeln!(out, "   {}{note}", calendar.name)?;
        }
    }
    Ok(())
}

fn stand(stand: &AccountStand) -> &str {
    match stand {
        AccountStand::Busy => "is being looked at",
        AccountStand::Fine => "is the same on both sides",
        AccountStand::Password => "needs the right password",
        AccountStand::Locked => "waits until the keyring is open",
        AccountStand::Away => "does not answer",
        AccountStand::NoCalendars => "has no calendar at this address",
        AccountStand::ReadOnly => "has a calendar that can only be read, and it was changed here",
        AccountStand::Other(why) => why,
    }
}

pub fn add(address: &str, name: &str) -> Result<(), Failure> {
    let password = Secret(password(name)?);
    act(AccountAct::Add { address: address.into(), name: name.into(), password })
}

/// Nobody types it into a terminal, where others can read it later.
fn password(name: &str) -> Result<String, Failure> {
    if !stdin().is_terminal() {
        let mut line = String::new();
        stdin().read_line(&mut line)?;
        return Ok(line.trim_end_matches(['\n', '\r']).to_string());
    }
    let mut window = Command::new(plumora_base::place_of("plumora-page"));
    let asked = window.args(["secret", "Password for the calendar", name]).stderr(Stdio::inherit()).output()?;
    if !asked.status.success() {
        return Err(Failure::Failed("without a password nothing was added".into()));
    }
    Ok(String::from_utf8_lossy(&asked.stdout).trim_end_matches('\n').to_string())
}

pub fn remove(number: &str) -> Result<(), Failure> {
    let place = number.parse::<usize>().ok().and_then(|number| number.checked_sub(1));
    let known = all()?.all;
    let account = place.and_then(|place| known.into_iter().nth(place));
    let Account { id, .. } = account.ok_or_else(|| Failure::Asked(format!("there is no account {number}")))?;
    act(AccountAct::Remove(id))
}

pub fn act(does: AccountAct) -> Result<(), Failure> {
    daemon::act(Act::Account(does))
}

fn all() -> Result<Accounts, Failure> {
    let mut talk = daemon::talk()?;
    talk.follow(&[Topic::Accounts])?;
    let end = Instant::now() + PATIENCE;
    loop {
        match talk.state_until(end)? {
            Some(State::Accounts(all)) => return Ok(all),
            Some(_) => {}
            None => return Err(Failure::Failed("the daemon does not say which accounts there are".into())),
        }
    }
}
