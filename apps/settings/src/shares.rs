//! Printers that a computer with Windows shares. CUPS reaches them with the program `smbspool` of Samba. A name and a
//! password never come into a command, which everybody here could read: CUPS asks for them when somebody prints.

use std::fmt::Write;
use std::path::Path;

use crate::printers::{answers_at, keep};
use crate::service::Why;

/// Where CUPS has what it reaches printers with.
const FOLDERS: [&str; 3] = ["/usr/lib/cups/backend", "/usr/lib64/cups/backend", "/usr/libexec/cups/backend"];
/// The door of Windows for files and printers.
const DOOR: u16 = 445;

/// What the printer understands. The computer with Windows hands on what it gets, as it is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Speaks {
    #[default]
    Pcl,
    PostScript,
}

impl Speaks {
    /// Both come with CUPS.
    fn driver(self) -> &'static str {
        match self {
            Self::Pcl => "drv:///sample.drv/generpcl.ppd",
            Self::PostScript => "drv:///sample.drv/generic.ppd",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Share {
    pub computer: String,
    pub printer: String,
    pub speaks: Speaks,
    /// Windows wants to know who prints.
    pub asks: bool,
}

/// Whether CUPS can reach them. Where nobody knows its folder, it tells by itself.
pub fn is_ready() -> bool {
    is_ready_in(&FOLDERS.map(Path::new))
}

fn is_ready_in(folders: &[&Path]) -> bool {
    let mut there = folders.iter().filter(|folder| folder.is_dir()).peekable();
    there.peek().is_none() || there.any(|folder| folder.join("smb").exists())
}

/// The computer and its printer. Both can stand in one field, as Windows writes them: `\\office\Laser`.
fn parts(share: &Share) -> Option<(&str, &str)> {
    let (computer, printer) = (share.computer.trim(), share.printer.trim());
    let whole = computer.strip_prefix("smb://").or_else(|| computer.strip_prefix("\\\\"));
    let whole = whole.map(|whole| whole.trim_end_matches(['/', '\\']));
    let (computer, printer) = match whole.map(|whole| whole.split_once(['/', '\\']).unwrap_or((whole, printer))) {
        Some((computer, inside)) if printer.is_empty() || printer == inside => (computer, inside),
        Some(_) => return None,
        None => (computer, printer),
    };
    // No name or password in front of it, and nothing that would be another part of the address.
    let is_name = |sign: char| sign.is_alphanumeric() || ['.', '-', '_'].contains(&sign);
    let is_good = !computer.is_empty() && !computer.starts_with(['-', '.']) && computer.chars().all(is_name);
    let is_printer =
        !printer.is_empty() && !printer.contains(|sign: char| ['/', '\\'].contains(&sign) || sign.is_control());
    (is_good && is_printer).then_some((computer, printer))
}

pub fn is_good(share: &Share) -> bool {
    parts(share).is_some()
}

/// `smb://office/Front%20desk`
fn place_of(computer: &str, printer: &str) -> String {
    let mut place = format!("smb://{}/", quoted(computer));
    place += &quoted(printer);
    place
}

fn quoted(text: &str) -> String {
    let mut quoted = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b".-_".contains(&byte) {
            quoted.push(byte.into());
        } else {
            let _ = write!(quoted, "%{byte:02X}");
        }
    }
    quoted
}

pub fn add(name: &str, share: &Share) -> Result<(), Why> {
    let (computer, printer) = parts(share).ok_or_else(|| Why::Other(share.computer.clone()))?;
    if !answers_at(&format!("{computer}:{DOOR}")) {
        return Err(Why::Silent(computer.to_string()));
    }
    let who = if share.asks { "auth-info-required=username,password" } else { "auth-info-required=none" };
    keep(name, &["-v", &place_of(computer, printer), "-m", share.speaks.driver(), "-o", who])
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::{Share, is_ready_in, parts, place_of};

    fn share(computer: &str, printer: &str) -> Share {
        Share { computer: computer.into(), printer: printer.into(), ..Share::default() }
    }

    #[test]
    fn a_printer_is_found_as_windows_writes_it() {
        for (computer, printer) in [
            ("office", " Front desk "),
            ("\\\\office\\Front desk", ""),
            ("smb://office/Front desk/", ""),
            ("\\\\office", "Front desk"),
            ("\\\\office\\Front desk", "Front desk"),
        ] {
            assert_eq!(parts(&share(computer, printer)), Some(("office", "Front desk")), "{computer}");
        }
        for (computer, printer) in [
            ("", "Laser"),
            ("office", ""),
            ("\\\\office", ""),
            ("emma:secret@office", "Laser"),
            ("smb://emma:secret@office/Laser", ""),
            ("office", "a/b"),
            ("-x", "Laser"),
            ("of fice", "Laser"),
            ("\\\\office\\Laser", "Other"),
            ("\\\\office\\a\\b", ""),
        ] {
            assert_eq!(parts(&share(computer, printer)), None, "{computer} {printer}");
        }
    }

    #[test]
    fn nothing_in_a_name_becomes_another_part_of_the_address() {
        assert_eq!(place_of("192.168.1.9", "Front desk"), "smb://192.168.1.9/Front%20desk");
        assert_eq!(place_of("office", "50%?a#b@c"), "smb://office/50%25%3Fa%23b%40c");
        assert_eq!(place_of("office", "ชั้น"), "smb://office/%E0%B8%8A%E0%B8%B1%E0%B9%89%E0%B8%99");
    }

    #[test]
    fn it_says_when_samba_is_missing() {
        let folder = std::env::temp_dir().join(format!("plumora-shares-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let nowhere = folder.join("nowhere");
        assert!(is_ready_in(&[&nowhere]));
        assert!(!is_ready_in(&[&nowhere, &folder]));
        fs::write(folder.join("smb"), "").unwrap();
        assert!(is_ready_in(&[&nowhere, &folder]));
        fs::remove_dir_all(folder).unwrap();
    }
}
