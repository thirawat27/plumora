//! What the kernel and the files of the system tell of the network, and whether the next ones in it answer. Nothing leaves
//! the network of the person for that: only its own servers are asked, and for nothing of the person.

use std::fs;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, UdpSocket};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::Duration;

const PATIENCE: Duration = Duration::from_millis(1500);
/// A question for the servers of the root, which every server for names knows.
const QUESTION: [u8; 17] = [0x50, 0x4c, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 1];
/// The kernel has asked who has this address, and heard an answer.
const KNOWN: u32 = 2;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ground {
    /// Whether the computer has an address that others can answer to.
    pub has_address: bool,
    /// Whether anything is known that leads out of the network, and its address if it has one.
    pub has_way: bool,
    pub gateway: Option<IpAddr>,
    /// Somebody has looked for the gateway, and it did not answer.
    pub is_gateway_silent: bool,
    /// The servers that know the addresses of names.
    pub names: Vec<IpAddr>,
    /// They were asked, and none of them has answered.
    pub are_names_silent: bool,
}

impl Ground {
    /// `asks` the servers for names as well, which can take some seconds.
    pub fn read(asks: bool) -> Self {
        let text = |name: &str| fs::read_to_string(name).unwrap_or_default();
        let (routes, routes6) = (text("/proc/net/route"), text("/proc/net/ipv6_route"));
        let way = way(&routes).or_else(|| way6(&routes6));
        let gateway = way.flatten();
        let names = names(&text("/etc/resolv.conf"));
        // The question also makes the kernel look for the gateway, so its table comes after it.
        let are_names_silent = asks && !names.is_empty() && !names.iter().any(|name| answers(*name));
        Self {
            has_address: has_address(&text("/proc/net/fib_trie")) || has_address6(&text("/proc/net/if_inet6")),
            has_way: way.is_some(),
            gateway,
            is_gateway_silent: gateway.is_some_and(|gateway| is_silent(&text("/proc/net/arp"), gateway)),
            names,
            are_names_silent,
        }
    }
}

/// Whether anybody is there who plays sounds. One that only starts when it is asked starts now.
pub fn sound_answers() -> bool {
    // Somebody has chosen another one, which may be far away.
    if std::env::var_os("PULSE_SERVER").is_some() {
        return true;
    }
    let folder = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_default();
    UnixStream::connect(folder.join("pulse/native")).is_ok()
}

/// From `/proc/net/route`: whether there is a way to everywhere, and to whom it goes. A tunnel has nobody.
fn way(text: &str) -> Option<Option<IpAddr>> {
    let of = |line: &str| {
        let parts: Vec<&str> = line.split_whitespace().collect();
        let number = |place: usize| parts.get(place).and_then(|part| u32::from_str_radix(part, 16).ok());
        let is_everywhere = number(1)? == 0 && number(7)? == 0;
        let (gateway, cost) = (number(2)?, parts.get(6)?.parse::<u32>().ok()?);
        // The bytes lie as they are sent, and the number is how this processor reads them.
        let gateway = (gateway != 0).then(|| IpAddr::V4(Ipv4Addr::from(gateway.to_ne_bytes())));
        is_everywhere.then_some((cost, gateway))
    };
    text.lines().filter_map(of).min_by_key(|(cost, _)| *cost).map(|(_, gateway)| gateway)
}

/// The same from `/proc/net/ipv6_route`.
fn way6(text: &str) -> Option<Option<IpAddr>> {
    let of = |line: &str| {
        let parts: Vec<&str> = line.split_whitespace().collect();
        let [to, long, _, _, next, .., name] = parts[..] else { return None };
        let is_everywhere = long == "00" && to.bytes().all(|it| it == b'0') && name != "lo";
        let next = Ipv6Addr::from(u128::from_str_radix(next, 16).ok()?);
        is_everywhere.then(|| (!next.is_unspecified()).then_some(IpAddr::V6(next)))
    };
    text.lines().find_map(of)
}

/// From `/proc/net/fib_trie`, where each own address stands in a line before `/32 host LOCAL`.
fn has_address(text: &str) -> bool {
    let mut last = None;
    for line in text.lines().map(str::trim) {
        if let Some(address) = line.strip_prefix("|-- ") {
            last = address.parse::<Ipv4Addr>().ok();
        } else if line == "/32 host LOCAL" && last.is_some_and(|it| !it.is_loopback() && !it.is_link_local()) {
            return true;
        }
    }
    false
}

/// From `/proc/net/if_inet6`. The fourth word is 00 for an address that counts everywhere.
fn has_address6(text: &str) -> bool {
    text.lines().any(|line| line.split_whitespace().nth(3) == Some("00"))
}

/// From `/proc/net/arp`. Nobody has to have asked for it yet, and then it says nothing.
fn is_silent(text: &str, gateway: IpAddr) -> bool {
    let gateway = gateway.to_string();
    let mut flags = text.lines().skip(1).filter_map(|line| {
        let mut parts = line.split_whitespace();
        (parts.next()? == gateway).then(|| parts.nth(1)?.strip_prefix("0x").map(|it| u32::from_str_radix(it, 16)))?
    });
    flags.next().is_some_and(|flags| flags.is_ok_and(|flags| flags & KNOWN == 0))
}

/// From `/etc/resolv.conf`.
fn names(text: &str) -> Vec<IpAddr> {
    let of = |line: &str| {
        let mut parts = line.split_whitespace();
        let address = parts.next().filter(|word| *word == "nameserver").and_then(|_| parts.next())?;
        address.split('%').next()?.parse().ok()
    };
    text.lines().filter_map(of).collect()
}

fn answers(server: IpAddr) -> bool {
    let from = if server.is_ipv4() { IpAddr::V4(Ipv4Addr::UNSPECIFIED) } else { IpAddr::V6(Ipv6Addr::UNSPECIFIED) };
    let ask = || {
        let socket = UdpSocket::bind((from, 0))?;
        socket.set_read_timeout(Some(PATIENCE))?;
        socket.connect((server, 53))?;
        socket.send(&QUESTION)?;
        socket.recv(&mut [0; 512])
    };
    ask().is_ok()
}

#[cfg(test)]
mod tests {
    use std::net::IpAddr;

    use super::{has_address, has_address6, is_silent, names, way, way6};

    fn ip(text: &str) -> IpAddr {
        text.parse().unwrap()
    }

    #[test]
    fn the_way_out_is_read() {
        let gateway = u32::from_ne_bytes([192, 168, 1, 1]);
        let line =
            |name: &str, gateway: u32, cost: u32| format!("{name}\t00000000\t{gateway:08X}\t3\t0\t0\t{cost}\t00000000");
        let text = format!("Iface\tDestination\tGateway\n{}\n{}", line("wlan0", 1, 600), line("eth0", gateway, 100));
        assert_eq!(way(&text), Some(Some(ip("192.168.1.1"))));
        assert_eq!(way(&line("tun0", 0, 50)), Some(None));
        assert_eq!(way("eth0\t0001A8C0\t00000000\t1\t0\t0\t100\t00FFFFFF"), None);
        let zero = "0".repeat(32);
        let next = "fe800000000000000000000000000001";
        let text = format!("{zero} 00 {zero} 00 {next} 00000400 00000001 00000000 00000003 wlan0\n");
        assert_eq!(way6(&text), Some(Some(ip("fe80::1"))));
        let text = format!("{zero} 00 {zero} 00 {zero} ffffffff 00000001 00000000 00200200 lo\n");
        assert_eq!(way6(&text), None);
    }

    #[test]
    fn only_an_address_for_others_counts() {
        let of = |address: &str| format!("Local:\n  +-- 0.0.0.0/0 3 0 5\n     |-- {address}\n        /32 host LOCAL\n");
        assert!(has_address(&of("10.0.0.7")));
        assert!(!has_address(&of("127.0.0.1")) && !has_address(&of("169.254.3.4")));
        assert!(!has_address("     |-- 10.0.0.0\n        /24 link UNICAST\n"));
        assert!(!has_address6("fe80 03 40 20 80 wlan0\n") && has_address6("2001 03 40 00 80 wlan0\n"));
    }

    #[test]
    fn a_gateway_that_was_looked_for_in_vain_is_silent() {
        let text = "IP address HW type Flags HW address Mask Device\n10.0.0.1 0x1 0x0 00:00:00:00:00:00 * wlan0\n\
                    10.0.0.2 0x1 0x2 aa:00:00:00:00:00 * wlan0\n";
        assert!(is_silent(text, ip("10.0.0.1")));
        assert!(!is_silent(text, ip("10.0.0.2")) && !is_silent(text, ip("10.0.0.3")));
    }

    #[test]
    fn servers_for_names_are_read() {
        let text = "# by somebody\nsearch home\nnameserver 127.0.0.53\nnameserver fe80::1%wlan0\nnameserver\n";
        assert_eq!(names(text), [ip("127.0.0.53"), ip("fe80::1")]);
    }
}
