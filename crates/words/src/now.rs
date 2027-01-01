//! What time it is here. Somebody may choose another time zone while the desktop runs, and all of it has to follow.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::{env, fs};

use jiff::tz::TimeZone;
use jiff::{Timestamp, ZonedDateTime};

const LINK: &str = "/etc/localtime";

/// With the zone that the system has now, and not with that of some minutes ago.
pub fn now() -> ZonedDateTime {
    here(Timestamp::now())
}

/// The zone that the system has now.
pub fn zone() -> TimeZone {
    now().time_zone().clone()
}

/// What time that is here, in seconds since 1970. Nothing if no calendar has it.
pub fn at(seconds: i64) -> Option<ZonedDateTime> {
    Timestamp::from_second(seconds).ok().map(here)
}

fn here(time: Timestamp) -> ZonedDateTime {
    static KNOWN: Mutex<Option<(PathBuf, TimeZone)>> = Mutex::new(None);
    let link = if env::var_os("TZ").is_none() { fs::read_link(LINK).ok() } else { None };
    let Some(link) = link else { return time.to_zoned_datetime(TimeZone::system()) };
    let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    if known.as_ref().is_none_or(|(of, _)| *of != link) {
        let Some(zone) = name(&link).and_then(|name| TimeZone::get(name).ok()) else {
            return time.to_zoned_datetime(TimeZone::system());
        };
        *known = Some((link, zone));
    }
    let zone = known.as_ref().map_or(TimeZone::UTC, |(_, zone)| zone.clone());
    time.to_zoned_datetime(zone)
}

/// `../usr/share/zoneinfo/Asia/Bangkok`, wherever that folder is.
fn name(link: &Path) -> Option<&str> {
    let (_, name) = link.to_str()?.split_once("zoneinfo/")?;
    Some(name.strip_prefix("posix/").unwrap_or(name))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::name;

    #[test]
    fn a_link_names_its_zone() {
        assert_eq!(name(Path::new("../usr/share/zoneinfo/Asia/Bangkok")), Some("Asia/Bangkok"));
        assert_eq!(name(Path::new("/nix/store/abc-tzdata/share/zoneinfo/posix/UTC")), Some("UTC"));
        assert_eq!(name(Path::new("/etc/other")), None);
    }
}
