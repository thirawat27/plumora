//! Who starts and ends the services of the computer. That is not systemd everywhere.

use std::path::Path;

use crate::command::{is_there, with_rights};
use crate::service::Why;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keeper {
    Systemd,
    OpenRc,
    /// Where the services are, and where those that run are linked.
    Runit(&'static str, &'static str),
    SystemV,
}

/// Void, Artix, and Debian with runit.
const RUNIT: [(&str, &str); 3] =
    [("etc/sv", "var/service"), ("etc/runit/sv", "run/runit/service"), ("etc/sv", "etc/service")];
const UNITS: [&str; 3] = ["etc/systemd/system", "usr/lib/systemd/system", "lib/systemd/system"];

impl Keeper {
    pub fn here() -> Option<Self> {
        Self::in_folder(Path::new("/"), is_there("update-rc.d"))
    }

    fn in_folder(root: &Path, has_links: bool) -> Option<Self> {
        let is = |folder: &str| root.join(folder).is_dir();
        if is("run/systemd/system") {
            return Some(Self::Systemd);
        }
        if is("run/openrc") {
            return Some(Self::OpenRc);
        }
        if is("run/runit")
            && let Some((all, running)) = RUNIT.into_iter().find(|(all, running)| is(all) && is(running))
        {
            return Some(Self::Runit(all, running));
        }
        (has_links && is("etc/init.d")).then_some(Self::SystemV)
    }

    pub fn has(self, service: &str) -> bool {
        self.has_in(Path::new("/"), service)
    }

    fn has_in(self, root: &Path, service: &str) -> bool {
        match self {
            Self::Systemd => UNITS.iter().any(|folder| root.join(folder).join(format!("{service}.service")).is_file()),
            Self::OpenRc | Self::SystemV => root.join("etc/init.d").join(service).is_file(),
            Self::Runit(all, _) => root.join(all).join(service).is_dir(),
        }
    }

    /// Now, and each time the computer starts. Nobody is asked twice: it is one command.
    pub fn switch(self, service: &str, is: bool) -> Result<(), Why> {
        let told = self.line(service, is);
        match self {
            Self::Systemd => with_rights("systemctl", &told.split(' ').skip(1).collect::<Vec<_>>()),
            _ => with_rights("sh", &["-c", &told]),
        }
    }

    /// `service` is one of our own words, and never what somebody has typed.
    fn line(self, service: &str, is: bool) -> String {
        match (self, is) {
            (Self::Systemd, true) => format!("systemctl enable --now {service}.service"),
            (Self::Systemd, false) => format!("systemctl disable --now {service}.service"),
            (Self::OpenRc, true) => format!("rc-update add {service} default && rc-service {service} start"),
            (Self::OpenRc, false) => format!("rc-service {service} stop && rc-update del {service} default"),
            (Self::Runit(all, running), true) => format!("ln -sfn /{all}/{service} /{running}/{service}"),
            (Self::Runit(_, running), false) => format!("sv down {service}; rm -f /{running}/{service}"),
            (Self::SystemV, true) => {
                format!("update-rc.d {service} defaults && update-rc.d {service} enable && service {service} start")
            }
            (Self::SystemV, false) => format!("service {service} stop && update-rc.d {service} disable"),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use super::Keeper;

    #[test]
    fn each_distribution_has_its_own_keeper() {
        let root = std::env::temp_dir().join(format!("plumora-keeper-{}", std::process::id()));
        let computer = |name: &str, folders: &[&str], files: &[&str]| -> PathBuf {
            let root = root.join(name);
            folders.iter().for_each(|folder| fs::create_dir_all(root.join(folder)).unwrap());
            files.iter().for_each(|file| fs::write(root.join(file), "").unwrap());
            root
        };
        let usual = computer("a", &["run/systemd/system", "lib/systemd/system"], &["lib/systemd/system/a.service"]);
        let gentoo = computer("b", &["run/openrc", "etc/init.d"], &["etc/init.d/a"]);
        let void = computer("c", &["run/runit", "etc/sv/a", "var/service"], &[]);
        let artix = computer("d", &["run/runit/service", "etc/runit/sv/a"], &[]);
        let devuan = computer("e", &["etc/init.d"], &["etc/init.d/a"]);
        for (root, is) in [
            (&usual, Keeper::Systemd),
            (&gentoo, Keeper::OpenRc),
            (&void, Keeper::Runit("etc/sv", "var/service")),
            (&artix, Keeper::Runit("etc/runit/sv", "run/runit/service")),
            (&devuan, Keeper::SystemV),
        ] {
            assert_eq!(Keeper::in_folder(root, true), Some(is));
            assert!(is.has_in(root, "a") && !is.has_in(root, "b"), "{is:?}");
        }
        assert_eq!(Keeper::in_folder(&devuan, false), None);
        fs::remove_dir_all(root).unwrap();
        assert_eq!(Keeper::OpenRc.line("a", true), "rc-update add a default && rc-service a start");
        assert_eq!(Keeper::Runit("etc/sv", "var/service").line("a", true), "ln -sfn /etc/sv/a /var/service/a");
        assert_eq!(Keeper::Systemd.line("a", false), "systemctl disable --now a.service");
    }
}
