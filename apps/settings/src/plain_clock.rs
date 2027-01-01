//! The clock of a computer on which nobody keeps it for others: its zone is a link, and a service asks for the time.

use std::fs;
use std::path::Path;

use crate::command::{run, with_rights};
use crate::keeper::Keeper;
use crate::service::Why;

/// What the services that ask for the time are called, and the programs that they start.
const SERVICES: [&str; 7] = ["chronyd", "chrony", "ntpsec", "ntpd", "ntp", "openntpd", "isc-ntpd"];
const PROGRAMS: [&str; 3] = ["chronyd", "ntpd", "openntpd"];

/// `$1` is the zone, and `$2` the folder with the link. Some keep its name in a file as well.
const ZONE: &str = r#"zone=/usr/share/zoneinfo/$1
[ -f "$zone" ] || { echo "$zone is not there" >&2; exit 1; }
ln -sfn "$zone" "$2/localtime" && { [ ! -e "$2/timezone" ] || echo "$1" > "$2/timezone"; }"#;
/// `$1` is in seconds since 1970. Not every computer has a clock that goes on while it is off.
const TIME: &str = r#"date -u -s "@$1" > /dev/null && { hwclock -w 2> /dev/null || true; }"#;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clock {
    /// Such as `Asia/Bangkok`.
    pub zone: String,
    /// Whether the time comes from the network, and whether it could.
    pub is_from_network: bool,
    pub can_be: bool,
    /// It has come from there, if somebody tells.
    pub is_right: Option<bool>,
}

pub fn read() -> Clock {
    let is_from_network = runs();
    Clock {
        zone: zone_in(Path::new("/etc")),
        is_from_network,
        can_be: asker().is_some(),
        is_right: if is_from_network { is_right() } else { None },
    }
}

fn zone_in(folder: &Path) -> String {
    let link = fs::read_link(folder.join("localtime")).ok().and_then(|to| {
        let to = to.to_str()?.to_string();
        to.split_once("zoneinfo/").map(|(_, zone)| zone.to_string())
    });
    let written = || fs::read_to_string(folder.join("timezone")).ok().map(|zone| zone.trim().to_string());
    link.or_else(written).filter(|zone| is_plain(zone)).unwrap_or_else(|| "UTC".into())
}

fn is_plain(zone: &str) -> bool {
    let is_sign = |sign: char| sign.is_ascii_alphanumeric() || "_+-/".contains(sign);
    !zone.is_empty() && !zone.starts_with('/') && zone.chars().all(is_sign)
}

fn asker() -> Option<(Keeper, &'static str)> {
    let keeper = Keeper::here()?;
    SERVICES.into_iter().find(|service| keeper.has(service)).map(|service| (keeper, service))
}

fn runs() -> bool {
    let all = fs::read_dir("/proc").into_iter().flatten().flatten();
    let mut names = all.filter_map(|process| fs::read_to_string(process.path().join("comm")).ok());
    names.any(|name| PROGRAMS.contains(&name.trim()))
}

/// Only chrony tells it to everybody.
fn is_right() -> Option<bool> {
    told_right(&run("chronyc", &["-n", "tracking"]).ok()?)
}

fn told_right(told: &str) -> Option<bool> {
    let state = told.lines().find_map(|line| line.strip_prefix("Leap status"))?;
    Some(!state.contains("Not synchronised"))
}

pub fn set_zone(zone: &str) -> Result<(), Why> {
    if !is_plain(zone) {
        return Err(Why::Other(format!("{zone} is no time zone")));
    }
    with_rights("sh", &["-c", ZONE, "sh", zone, "/etc"])
}

pub fn set_from_network(is: bool) -> Result<(), Why> {
    let (keeper, service) = asker().ok_or(Why::Missing)?;
    keeper.switch(service, is)
}

/// In millionths of a second since 1970.
pub fn set_time(time: i64) -> Result<(), Why> {
    with_rights("sh", &["-c", TIME, "sh", &time.div_euclid(1_000_000).to_string()])
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::symlink;
    use std::path::Path;
    use std::process::Command;

    use super::{ZONE, told_right, zone_in};

    #[test]
    fn the_zone_is_a_link_and_perhaps_a_name() {
        let folder = std::env::temp_dir().join(format!("plumora-zone-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        assert_eq!(zone_in(&folder), "UTC");
        fs::write(folder.join("timezone"), "Asia/Tokyo\n").unwrap();
        assert_eq!(zone_in(&folder), "Asia/Tokyo");
        symlink("../usr/share/zoneinfo/Europe/Paris", folder.join("localtime")).unwrap();
        assert_eq!(zone_in(&folder), "Europe/Paris");
        let set = |zone: &str| {
            let set = Command::new("sh").args(["-c", ZONE, "sh", zone]).arg(&folder).output().unwrap();
            set.status.success()
        };
        assert!(!set("Asia/Nowhere"));
        assert_eq!(zone_in(&folder), "Europe/Paris");
        // Not every container has the zones.
        if Path::new("/usr/share/zoneinfo/Asia/Bangkok").is_file() {
            assert!(set("Asia/Bangkok"));
            assert_eq!(zone_in(&folder), "Asia/Bangkok");
            assert_eq!(fs::read_to_string(folder.join("timezone")).unwrap(), "Asia/Bangkok\n");
        }
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn chrony_tells_whether_the_clock_is_right() {
        assert_eq!(told_right("Stratum : 3\nLeap status     : Normal\n"), Some(true));
        assert_eq!(told_right("Leap status     : Not synchronised\n"), Some(false));
        assert_eq!(told_right(""), None);
    }
}
