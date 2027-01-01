//! The distributions on which every stage of docs/PLAN.md has to work.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Distribution {
    pub name: &'static str,
    pub image: &'static str,
}

/// Has the oldest C library, so the programs that are built there run on all others: package/glibc.sh checks that. Its
/// package is an archive for every distribution with glibc.
pub const ANY: Distribution = Distribution { name: "any", image: "almalinux:9" };

/// Has another C library than all others, so the programs in Rust are built there once more.
pub const ALPINE: Distribution = Distribution { name: "alpine", image: "alpine:3.25" };

/// Where the archive is tried: old and new, with and without systemd.
const OTHERS: [&str; 3] = ["debian:12", "opensuse/leap:16.0", "ghcr.io/void-linux/void-glibc-full:latest"];
/// These have no image for ARM, or as AlmaLinux 9 no driver for Vulkan there.
const ON_INTEL: [&str; 5] = [
    "almalinux:9",
    "devuan/devuan:latest",
    "linuxmintd/mint22-amd64:latest",
    "manjarolinux/base:latest",
    "cachyos/cachyos:latest",
];

pub fn others() -> Vec<&'static str> {
    let more = if cfg!(target_arch = "x86_64") { &ON_INTEL[..] } else { &[] };
    [&OTHERS[..], more].concat()
}

/// Those with a package of their own.
pub const ALL: [Distribution; 5] = [
    Distribution { name: "debian", image: "debian:trixie" },
    Distribution { name: "ubuntu", image: "ubuntu:26.04" },
    Distribution { name: "fedora", image: "registry.fedoraproject.org/fedora:45" },
    Distribution { name: "arch", image: "archlinux:base" },
    Distribution { name: "opensuse", image: "opensuse/tumbleweed" },
];

impl Distribution {
    /// Where the programs in Rust are built for this one.
    pub fn base(self) -> Self {
        if self == ALPINE { ALPINE } else { ANY }
    }

    pub fn called(name: &str) -> Result<Self, String> {
        ALL.into_iter()
            .chain([ANY, ALPINE])
            .find(|it| it.name == name)
            .ok_or_else(|| format!("there is no distribution called {name}"))
    }
}

pub fn called(names: &[&str]) -> Result<Vec<Distribution>, String> {
    if names == ["all"] { Ok(ALL.to_vec()) } else { names.iter().map(|name| Distribution::called(name)).collect() }
}

#[cfg(test)]
mod tests {
    use super::{ALL, ALPINE, ANY, called};

    #[test]
    fn names_are_known_or_refused() {
        assert_eq!(called(&["all"]).unwrap(), ALL);
        assert_eq!(called(&["arch", "debian"]).unwrap(), [ALL[3], ALL[0]]);
        assert_eq!(called(&["any"]).unwrap(), [ANY]);
        assert_eq!(called(&["alpine"]).unwrap(), [ALPINE]);
        assert_eq!([ALL[3], ANY, ALPINE].map(|it| it.base()), [ANY, ANY, ALPINE]);
        assert!(called(&["debian", "windows"]).is_err());
    }
}
