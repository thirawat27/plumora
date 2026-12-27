//! The time zones, from their files.

use super::zone::Zone;
use super::*;

pub fn zones() -> Vec<String> {
    let text = std::fs::read_to_string("/usr/share/zoneinfo/zone1970.tab").unwrap_or_default();
    let mut zones: Vec<String> = text
        .lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| line.split('\t').nth(2))
        .map(str::to_string)
        .collect();
    zones.sort();
    zones
}

pub fn zone() -> String {
    let link = std::fs::read_link("/etc/localtime").unwrap_or_default();
    let text = link.to_string_lossy();
    text.split_once("zoneinfo/").map_or(String::new(), |(_, zone)| zone.to_string())
}

/// How many seconds a zone is away from Greenwich now.
pub fn offset_of(zone: &str) -> Option<i64> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
    Some(Zone::named(zone)?.offset(now as i64))
}

/// Whether the clock follows the network.
pub fn is_clock_right() -> bool {
    ask(&["timedatectl", "show", "--property=NTP", "--value"]).is_some_and(|text| text.trim() == "yes")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_zone_tells_how_far_away_it_is() {
        let read = |zone: &str, now: i64| {
            Zone::read(&std::fs::read(Path::new("/usr/share/zoneinfo").join(zone)).unwrap())
                .map(|zone| zone.offset(now))
        };
        // In the winter and the summer of 2026.
        let (winter, summer) = (1_767_225_600, 1_782_864_000);
        assert_eq!(read("Asia/Bangkok", winter), Some(7 * 3600));
        assert_eq!([read("Europe/Berlin", winter), read("Europe/Berlin", summer)], [Some(3600), Some(7200)]);
        assert_eq!(read("America/St_Johns", winter), Some(-12_600));
        assert_eq!(Zone::read(b"TZif2"), None);
    }
}
