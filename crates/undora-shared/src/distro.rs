//! What is different from one distribution to the next. Everything else in Plumora asks here.

use crate::apt;
use crate::run::output;

/// Distributions that install programs in the same way, with the same names.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Family {
    /// Debian, Ubuntu, Mint
    Debian,
    /// Arch, Manjaro, EndeavourOS, CachyOS
    Arch,
    /// Fedora, Nobara
    Fedora,
    /// openSUSE
    Suse,
}

/// The family of this computer, or nothing if we do not know how programs are installed on it.
pub fn family() -> Option<Family> {
    of(&release()?)
}

/// The version of openSUSE Leap, such as `16.0`, which has fewer packages than Tumbleweed.
pub fn leap() -> Option<String> {
    leap_of(&release()?)
}

fn leap_of(text: &str) -> Option<String> {
    (value(text, "ID=") == Some("opensuse-leap")).then(|| value(text, "VERSION_ID=").map(str::to_string))?
}

fn release() -> Option<String> {
    ["/etc/os-release", "/usr/lib/os-release"].iter().find_map(|file| std::fs::read_to_string(file).ok())
}

fn value<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let value = text.lines().find_map(|line| line.trim().strip_prefix(name))?;
    Some(value.trim_matches(['"', '\'']))
}

/// The name of the distribution comes first, then those that it is like.
fn of(text: &str) -> Option<Family> {
    let names = ["ID=", "ID_LIKE="].into_iter().filter_map(|name| value(text, name));
    names.flat_map(str::split_whitespace).find_map(|name| match name {
        "debian" | "ubuntu" => Some(Family::Debian),
        "arch" => Some(Family::Arch),
        "fedora" => Some(Family::Fedora),
        "suse" | "opensuse" => Some(Family::Suse),
        _ => None,
    })
}

impl Family {
    /// What a person types to install a package.
    pub fn how(self) -> &'static str {
        match self {
            Self::Debian => "sudo apt install",
            Self::Arch => "sudo pacman -S",
            Self::Fedora => "sudo dnf install",
            Self::Suse => "sudo zypper install",
        }
    }

    /// Installs packages without a question, and nothing that they only recommend. It needs root.
    pub fn install(self, packages: &[&str]) -> Result<(), String> {
        let words: &[&str] = match self {
            Self::Debian => {
                if packages.iter().any(|package| package.ends_with(":i386")) {
                    output("dpkg", &["--add-architecture", "i386"])?;
                }
                apt::get(&[], "update", &[])?;
                return apt::add(packages);
            }
            // Not with `-y`: new lists without an update of everything can break an Arch.
            Self::Arch => &["pacman", "-S", "--needed", "--noconfirm"],
            Self::Fedora => &["dnf", "install", "--assumeyes", "--setopt=install_weak_deps=False"],
            Self::Suse => &["zypper", "--non-interactive", "install", "--no-recommends"],
        };
        output(words[0], &[&words[1..], &["--"], packages].concat()).map(|_| ())
    }

    /// Whether a package is installed. Debian also knows such as `wine32:i386`.
    pub fn has(self, package: &str) -> bool {
        match self {
            Self::Debian => apt::has(package),
            Self::Arch => output("pacman", &["-Q", "--", package]).is_ok(),
            Self::Fedora | Self::Suse => output("rpm", &["--query", "--", package]).is_ok(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leap_is_not_tumbleweed() {
        assert_eq!(leap_of("ID=\"opensuse-leap\"\nVERSION_ID=\"16.0\"\n").as_deref(), Some("16.0"));
        assert_eq!(leap_of("ID=\"opensuse-tumbleweed\"\nVERSION_ID=\"20261228\"\n"), None);
    }

    #[test]
    fn a_distribution_belongs_to_a_family() {
        for (text, family) in [
            ("PRETTY_NAME=\"Debian GNU/Linux 13 (trixie)\"\nID=debian\n", Some(Family::Debian)),
            ("ID=ubuntu\nID_LIKE=debian\n", Some(Family::Debian)),
            ("ID=linuxmint\nID_LIKE=\"ubuntu debian\"\n", Some(Family::Debian)),
            ("ID=undora\nID_LIKE=debian\n", Some(Family::Debian)),
            ("ID=arch\n", Some(Family::Arch)),
            ("ID=cachyos\nID_LIKE=arch\n", Some(Family::Arch)),
            ("ID=fedora\nVERSION_ID=44\n", Some(Family::Fedora)),
            ("ID=\"opensuse-tumbleweed\"\nID_LIKE=\"opensuse suse\"\n", Some(Family::Suse)),
            ("ID=nixos\n", None),
            ("", None),
        ] {
            assert_eq!(of(text), family, "{text}");
        }
    }
}
