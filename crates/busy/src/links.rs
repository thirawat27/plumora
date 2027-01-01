//! Each way into the network, with what goes through it.

use std::collections::HashMap;
use std::path::Path;

use crate::small::{rate, text};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum LinkKind {
    Cable,
    Wireless,
    Mobile,
    /// A way through another one, as to a company.
    Tunnel,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    /// As the kernel calls it, such as `wlan0`.
    pub name: String,
    pub kind: LinkKind,
    pub is_up: bool,
    /// Received and sent in a second. Nothing as long as it was looked at only once.
    pub moved: Option<(u64, u64)>,
    /// The same since the computer began.
    pub all: (u64, u64),
    /// How much it could carry, in megabits in a second.
    pub speed: Option<u32>,
}

pub type Counted = HashMap<String, (u64, u64)>;

/// From `/proc/net/dev`.
pub fn counted(text: &str) -> Counted {
    let of = |line: &str| {
        let (name, rest) = line.split_once(':')?;
        let parts: Vec<&str> = rest.split_whitespace().collect();
        let of = |place: usize| parts.get(place)?.parse::<u64>().ok();
        Some((name.trim().to_string(), (of(0)?, of(8)?)))
    };
    text.lines().filter_map(of).collect()
}

/// Those that lead out of the computer. What leads only from one box in it to the next one is left out.
pub fn links(system: &Path, old: &Counted, now: &Counted, seconds: f64) -> Vec<Link> {
    let of = |(name, now): (&String, &(u64, u64))| {
        let folder = system.join("class/net").join(name);
        let old = old.get(name).filter(|_| seconds > 0.0);
        Some(Link {
            name: name.clone(),
            kind: kind(&folder)?,
            is_up: text(&folder.join("operstate")).is_none_or(|state| state != "down" && state != "lowerlayerdown"),
            moved: old.map(|old| (rate(old.0, now.0, seconds), rate(old.1, now.1, seconds))),
            all: *now,
            // It is -1 without a cable, and then it is no number here.
            speed: text(&folder.join("speed")).and_then(|speed| speed.parse().ok()).filter(|speed| *speed > 0),
        })
    };
    let mut all: Vec<Link> = now.iter().filter_map(of).collect();
    all.sort_by(|one, other| (!one.is_up, one.kind, &one.name).cmp(&(!other.is_up, other.kind, &other.name)));
    all
}

fn kind(folder: &Path) -> Option<LinkKind> {
    let about = text(&folder.join("uevent")).unwrap_or_default();
    let is = about.lines().find_map(|line| line.strip_prefix("DEVTYPE=")).unwrap_or_default();
    match is {
        "wlan" => Some(LinkKind::Wireless),
        "wwan" => Some(LinkKind::Mobile),
        "wireguard" => Some(LinkKind::Tunnel),
        _ if folder.join("wireless").exists() => Some(LinkKind::Wireless),
        _ if folder.join("tun_flags").exists() => Some(LinkKind::Tunnel),
        _ => folder.join("device").exists().then_some(LinkKind::Cable),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::{Counted, LinkKind, counted, links};
    use crate::small::copy;

    const TEXT: &str = "Inter-|   Receive                            |  Transmit\n \
        face |bytes    packets errs drop fifo frame compressed multicast|bytes    packets errs drop fifo colls\n    \
        lo: 500 5 0 0 0 0 0 0 500 5 0 0 0 0 0 0\n  eth0:3000 7 0 0 0 0 0 0 900 9 0 0 0 0 0 0\n \
        wlan0: 100 1 0 0 0 0 0 0 50 1 0 0 0 0 0 0\n  wg0: 1 1 0 0 0 0 0 0 1 1 0 0 0 0 0 0\n \
        veth12: 9 1 0 0 0 0 0 0 9 1 0 0 0 0 0 0\n odd: 1 2\n";

    #[test]
    fn what_leads_out_is_shown() {
        let now = counted(TEXT);
        assert_eq!((now.len(), now["eth0"]), (5, (3000, 900)));
        let folder = copy(
            "links",
            &[
                ("class/net/eth0/device/x", ""),
                ("class/net/eth0/operstate", "down\n"),
                ("class/net/eth0/speed", "-1\n"),
                ("class/net/wlan0/device/x", ""),
                ("class/net/wlan0/uevent", "DEVTYPE=wlan\nINTERFACE=wlan0\n"),
                ("class/net/wlan0/operstate", "up\n"),
                ("class/net/wg0/uevent", "DEVTYPE=wireguard\n"),
                ("class/net/wg0/operstate", "unknown\n"),
                ("class/net/veth12/operstate", "up\n"),
            ],
        );
        let old = Counted::from([("wlan0".into(), (40, 90))]);
        let all = links(&folder, &old, &now, 2.0);
        fs::remove_dir_all(folder).unwrap();
        let is: Vec<_> = all.iter().map(|link| (link.name.as_str(), link.kind, link.is_up)).collect();
        let wanted =
            [("wlan0", LinkKind::Wireless, true), ("wg0", LinkKind::Tunnel, true), ("eth0", LinkKind::Cable, false)];
        assert_eq!(is, wanted);
        assert_eq!((all[0].moved, all[0].all), (Some((30, 0)), (100, 50)));
        assert_eq!((all[1].moved, all[2].speed), (None, None));
        assert!(links(Path::new("/nowhere"), &old, &now, 2.0).is_empty());
    }
}
