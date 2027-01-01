//! Where a phone in the same network finds this computer.

use std::fs;
use std::net::Ipv4Addr;
use std::path::Path;

/// A part of a network that is reached without anybody between.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Near {
    pub own: Ipv4Addr,
    mask: u32,
}

impl Near {
    /// Whether this one is near too. Nobody from the internet is.
    pub fn has(&self, other: Ipv4Addr) -> bool {
        let is_beside = self.mask != 0 && u32::from(other) & self.mask == u32::from(self.own) & self.mask;
        other == self.own || is_beside || other.is_private() || other.is_link_local()
    }
}

/// Nothing without a network.
pub fn near() -> Option<Near> {
    let read = |file: &str| fs::read_to_string(Path::new("/proc/net").join(file)).unwrap_or_default();
    let is_real = |device: &str| Path::new("/sys/class/net").join(device).join("device").exists();
    choose(&read("route"), &read("fib_trie"), &is_real)
}

#[derive(Clone, Copy)]
struct Route<'a> {
    device: &'a str,
    to: u32,
    mask: u32,
    metric: u32,
}

/// The one of the device over which the computer goes online, as the phone is mostly there too. `is_real` is not true
/// for those that only programs have made, such as a VPN or a virtual machine: these count last.
fn choose(routes: &str, trie: &str, is_real: &dyn Fn(&str) -> bool) -> Option<Near> {
    let routes: Vec<Route<'_>> = routes.lines().skip(1).filter_map(route).collect();
    let own = own(trie);
    let online = |device: &str| {
        let ways = routes.iter().filter(|route| route.device == device && route.mask == 0);
        ways.map(|route| route.metric).min().unwrap_or(u32::MAX)
    };
    let near = routes.iter().filter(|route| route.mask != 0).filter_map(|route| {
        let own = own.iter().find(|own| u32::from(**own) & route.mask == route.to)?;
        Some(((!is_real(route.device), online(route.device)), Near { own: *own, mask: route.mask }))
    });
    near.min_by_key(|(order, _)| *order).map(|(_, near)| near)
}

/// A line such as `wlan0 0001A8C0 00000000 0001 0 0 600 00FFFFFF 0 0 0`. The numbers are turned as the processor has them.
fn route(line: &str) -> Option<Route<'_>> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let number = |at: usize| u32::from_str_radix(words.get(at)?, 16).ok();
    let address = |at| number(at).map(|number| u32::from_be_bytes(number.to_ne_bytes()));
    Some(Route { device: words.first()?, to: address(1)?, mask: address(7)?, metric: words.get(6)?.parse().ok()? })
}

/// The addresses of this computer. Each stands above a line that says so.
fn own(trie: &str) -> Vec<Ipv4Addr> {
    let (mut all, mut last) = (Vec::new(), None);
    for line in trie.lines() {
        if let Some(address) = line.trim_start().strip_prefix("|-- ") {
            last = address.trim().parse::<Ipv4Addr>().ok();
        } else if line.contains("/32 host LOCAL")
            && let Some(address) = last
            && !address.is_loopback()
            && !all.contains(&address)
        {
            all.push(address);
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use std::net::Ipv4Addr;

    use super::choose;

    const HEAD: &str = "Iface\tDestination\tGateway\tFlags\tRefCnt\tUse\tMetric\tMask\tMTU\tWindow\tIRTT\n";

    fn trie(all: &[&str]) -> String {
        all.iter().map(|one| format!("        |-- {one}\n           /32 host LOCAL\n")).collect()
    }

    fn line(device: &str, to: [u8; 4], metric: u32, mask: [u8; 4]) -> String {
        let hex = |is: [u8; 4]| format!("{:08X}", u32::from_ne_bytes(is));
        format!("{device}\t{}\t00000000\t0001\t0\t0\t{metric}\t{}\t0\t0\t0\n", hex(to), hex(mask))
    }

    #[test]
    fn the_address_is_that_of_the_network_at_home() {
        let routes = [
            HEAD.to_string(),
            line("tun0", [0; 4], 50, [0; 4]),
            line("wlan0", [0; 4], 600, [0; 4]),
            line("eth0", [10, 9, 0, 0], 100, [255, 255, 0, 0]),
            line("tun0", [10, 8, 0, 0], 50, [255, 255, 255, 0]),
            line("wlan0", [192, 168, 1, 0], 600, [255, 255, 255, 0]),
        ];
        let own = trie(&["127.0.0.1", "10.8.0.2", "10.9.0.5", "192.168.1.23"]);
        let near = |is_real: &dyn Fn(&str) -> bool| choose(&routes.concat(), &own, is_real).unwrap();
        let home = near(&|device| device != "tun0");
        assert_eq!(home.own, Ipv4Addr::new(192, 168, 1, 23));
        assert!(home.has(Ipv4Addr::new(192, 168, 1, 99)) && home.has(Ipv4Addr::new(10, 0, 0, 1)));
        assert!(!home.has(Ipv4Addr::new(8, 8, 8, 8)));
        // Without a way online any network is better than none, as with a hotspot of its own.
        let alone = [HEAD.to_string(), line("wlan0", [10, 42, 0, 0], 600, [255, 255, 255, 0])].concat();
        assert_eq!(choose(&alone, &trie(&["10.42.0.1"]), &|_| true).unwrap().own, Ipv4Addr::new(10, 42, 0, 1));
        assert_eq!(near(&|_| false).own, Ipv4Addr::new(10, 8, 0, 2));
    }

    #[test]
    fn without_a_network_there_is_no_address() {
        assert_eq!(choose("", "", &|_| true), None);
        assert_eq!(choose(HEAD, &trie(&["127.0.0.1"]), &|_| true), None);
        assert_eq!(choose(&format!("{HEAD}eth0 zz\n"), "|-- x\n/32 host LOCAL\n", &|_| true), None);
    }
}
