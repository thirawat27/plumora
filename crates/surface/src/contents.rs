//! What is copied or carried to other programs: a text or files, in the ways in which programs ask for them.

use std::fs::File;
use std::io::Write;
use std::os::fd::OwnedFd;
use std::path::PathBuf;
use std::sync::Arc;
use std::thread;

use plumora_base::{address_of, unescaped};

/// How programs call a text, with the best first. The others are from programs for X11.
pub(crate) const TEXTS: [&str; 5] = ["text/plain;charset=utf-8", "UTF8_STRING", "text/plain", "STRING", "TEXT"];
/// How they call files.
pub(crate) const FILES: &str = "text/uri-list";
/// Most file managers want to know as well whether the files are copied or moved.
pub(crate) const COPIED: &str = "x-special/gnome-copied-files";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Contents {
    Text(Arc<str>),
    /// Whether they go from where they are, once they have come to another place.
    Files(Arc<[PathBuf]>, bool),
}

/// Files that another program has copied, as it tells them in this way, and whether they are to go from there.
pub(crate) fn files_in(bytes: &[u8], way: &str) -> (Vec<PathBuf>, bool) {
    let text = String::from_utf8_lossy(bytes);
    let mut lines = text.lines().map(str::trim);
    let is_cut = way == COPIED && lines.next() == Some("cut");
    // The name of this computer can stand before the place, and what begins with `#` is a remark.
    let file = |line: &str| {
        let place = line.strip_prefix("file://")?;
        let place = PathBuf::from(unescaped(&place[place.find('/')?..]));
        // Nothing has such a name.
        let is_sound = !place.as_os_str().as_encoded_bytes().contains(&0);
        is_sound.then_some(place)
    };
    (lines.filter_map(file).collect(), is_cut)
}

impl Contents {
    pub(crate) fn ways(&self) -> impl Iterator<Item = &'static str> {
        let files = matches!(self, Self::Files(..)).then_some([FILES, COPIED]);
        files.into_iter().flatten().chain(TEXTS)
    }

    pub(crate) fn text(&self) -> String {
        match self {
            Self::Text(text) => text.to_string(),
            Self::Files(files, _) => {
                files.iter().map(|file| file.to_string_lossy().into_owned()).collect::<Vec<_>>().join("\n")
            }
        }
    }

    fn bytes(&self, way: &str) -> Vec<u8> {
        let Self::Files(files, is_cut) = self else { return self.text().into_bytes() };
        let addresses = files.iter().map(|file| address_of(file));
        match way {
            FILES => addresses.map(|address| address + "\r\n").collect::<String>().into_bytes(),
            COPIED => format!("{}\n{}", if *is_cut { "cut" } else { "copy" }, addresses.collect::<Vec<_>>().join("\n"))
                .into_bytes(),
            // A name can be more than a text.
            _ => files.iter().map(|file| file.as_os_str().as_encoded_bytes()).collect::<Vec<_>>().join(&b'\n'),
        }
    }

    pub(crate) fn send(&self, way: String, to: OwnedFd) {
        let contents = self.clone();
        // Whoever reads it may take its time.
        thread::spawn(move || File::from(to).write_all(&contents.bytes(&way)));
    }
}

#[cfg(test)]
mod tests {
    use super::{COPIED, Contents, FILES, TEXTS, files_in};

    #[test]
    fn files_are_told_as_every_program_wants_them() {
        let files = Contents::Files(["/a b", "/ก"].map(Into::into).into(), false);
        let told = |way| String::from_utf8(files.bytes(way)).unwrap();
        assert_eq!(told(FILES), "file:///a%20b\r\nfile:///%E0%B8%81\r\n");
        assert_eq!(told(COPIED), "copy\nfile:///a%20b\nfile:///%E0%B8%81");
        assert_eq!((told(TEXTS[0]), files.text()), ("/a b\n/ก".into(), "/a b\n/ก".into()));
        assert_eq!((files.ways().next(), files.ways().count()), (Some(FILES), 7));
        let cut = Contents::Files(["/a".into()].into(), true);
        assert_eq!(cut.bytes(COPIED), b"cut\nfile:///a");
        let text = Contents::Text("ก".into());
        assert_eq!((text.bytes(TEXTS[2]), text.ways().count()), ("ก".into(), 5));
    }

    #[test]
    fn files_of_others_are_found() {
        let files = |all: &[&str]| all.iter().map(Into::into).collect::<Vec<std::path::PathBuf>>();
        let of = |text: &str, way| files_in(text.as_bytes(), way);
        assert_eq!(
            of("# a list\r\nfile:///a%20b\r\nfile://host/c\r\nhttps://x/y\r\n", FILES).0,
            files(&["/a b", "/c"])
        );
        assert_eq!(of("cut\nfile:///a\nfile:///%E0%B8%81", COPIED), (files(&["/a", "/ก"]), true));
        assert_eq!(of("copy\nfile:///a\0", COPIED), (files(&["/a"][1..]), false));
        assert_eq!(of("file:///a%00b\ncut", FILES), (Vec::new(), false));
    }
}
