//! The distributions on which every stage of docs/PLAN.md has to work.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Distribution {
    pub name: &'static str,
    pub image: &'static str,
}

/// Has the oldest C library, so the programs that are built there run on all others: package/glibc.sh checks that. Its
/// package is an archive for every distribution with glibc.
pub const ANY: Distribution = Distribution { name: "any", image: "almalinux:9" };

/// Where the archive is tried: old and new, with and without systemd.
pub const OTHERS: [&str; 5] = [
    "almalinux:9",
    "debian:12",
    "opensuse/leap:16.0",
    "ghcr.io/void-linux/void-glibc-full:latest",
    "devuan/devuan:latest",
];

/// Those with a package of their own.
pub const ALL: [Distribution; 5] = [
    Distribution { name: "debian", image: "debian:trixie" },
    Distribution { name: "ubuntu", image: "ubuntu:26.04" },
    Distribution { name: "fedora", image: "registry.fedoraproject.org/fedora:45" },
    Distribution { name: "arch", image: "archlinux:base" },
    Distribution { name: "opensuse", image: "opensuse/tumbleweed" },
];

impl Distribution {
    pub fn called(name: &str) -> Result<Self, String> {
        ALL.into_iter()
            .chain([ANY])
            .find(|it| it.name == name)
            .ok_or_else(|| format!("there is no distribution called {name}"))
    }
}

pub fn called(names: &[&str]) -> Result<Vec<Distribution>, String> {
    if names == ["all"] { Ok(ALL.to_vec()) } else { names.iter().map(|name| Distribution::called(name)).collect() }
}

#[cfg(test)]
mod tests {
    use super::{ALL, ANY, called};

    #[test]
    fn names_are_known_or_refused() {
        assert_eq!(called(&["all"]).unwrap(), ALL);
        assert_eq!(called(&["arch", "debian"]).unwrap(), [ALL[3], ALL[0]]);
        assert_eq!(called(&["any"]).unwrap(), [ANY]);
        assert!(called(&["debian", "windows"]).is_err());
    }
}
