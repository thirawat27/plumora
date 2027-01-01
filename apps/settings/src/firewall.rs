//! The firewall, by the commands of the two that distributions have.

use crate::command::{is_there, run, with_rights};
use crate::keeper::Keeper;
use crate::service::Why;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Ufw,
    Firewalld,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Firewall {
    pub kind: Kind,
    pub is_on: bool,
    /// Somebody is known who starts it.
    pub can_change: bool,
}

pub fn read() -> Result<Firewall, Why> {
    if is_there("firewall-cmd") {
        // It ends with a failure while it does not run.
        let is_on = run("firewall-cmd", &["--state"]).is_ok_and(|told| told.trim() == "running");
        let can_change = Keeper::here().is_some_and(|keeper| keeper.has("firewalld"));
        // Where both are, the one that runs counts.
        if is_on || !is_there("ufw") {
            return Ok(Firewall { kind: Kind::Firewalld, is_on, can_change });
        }
    }
    if !is_there("ufw") {
        return Err(Why::Missing);
    }
    // Only the administrator may ask it, but everybody may read what it does after the next start.
    let kept = std::fs::read_to_string("/etc/ufw/ufw.conf").map_err(|error| Why::Other(error.to_string()))?;
    Ok(Firewall { kind: Kind::Ufw, is_on: is_enabled(&kept), can_change: true })
}

fn is_enabled(kept: &str) -> bool {
    let last = kept.lines().rev().find_map(|line| line.trim().strip_prefix("ENABLED="));
    last.is_some_and(|word| word.trim().trim_matches('"').eq_ignore_ascii_case("yes"))
}

pub fn set(kind: Kind, is: bool) -> Result<(), Why> {
    match (kind, is) {
        (Kind::Ufw, true) => with_rights("ufw", &["--force", "enable"]),
        (Kind::Ufw, false) => with_rights("ufw", &["disable"]),
        (Kind::Firewalld, _) => Keeper::here().ok_or(Why::Missing)?.switch("firewalld", is),
    }
}

#[cfg(test)]
mod tests {
    use super::is_enabled;

    #[test]
    fn the_file_of_ufw_is_read() {
        assert!(is_enabled("# ENABLED=no\nENABLED=yes\nLOGLEVEL=low\n"));
        assert!(!is_enabled("ENABLED=no\n") && !is_enabled("#ENABLED=yes\n") && !is_enabled(""));
    }
}
