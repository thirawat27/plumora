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

/// How they call pictures, with the end of the name that such a file has. The best comes first.
pub(crate) const PICTURES: [(&str, &str); 6] = [
    ("image/png", "png"),
    ("image/jpeg", "jpg"),
    ("image/webp", "webp"),
    ("image/gif", "gif"),
    ("image/svg+xml", "svg"),
    ("image/bmp", "bmp"),
];

/// How good a way is for a picture, less is better, and the end of the name for its file. Browsers only tell a name.
pub(crate) fn picture_in(way: &str) -> Option<(usize, &'static str)> {
    if let Some(at) = PICTURES.iter().position(|(known, _)| *known == way) {
        return Some((at, PICTURES[at].1));
    }
    let name = way.strip_prefix("application/octet-stream;name=")?.trim_matches('"').to_lowercase();
    let end = name.rsplit_once('.')?.1;
    let end = if end == "jpeg" { "jpg" } else { end };
    PICTURES.iter().find(|(_, known)| *known == end).map(|(_, known)| (PICTURES.len(), *known))
}

/// Something that no file has to be for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Thing {
    Text(Arc<str>),
    /// As it lies in a file, with the end of the name of such a file.
    Picture(Arc<[u8]>, &'static str),
}

impl Thing {
    fn ways(&self) -> impl Iterator<Item = &'static str> {
        let texts = matches!(self, Self::Text(_)).then_some(TEXTS);
        let picture = PICTURES.iter().find(|(_, end)| matches!(self, Self::Picture(_, own) if own == end));
        texts.into_iter().flatten().chain(picture.map(|(way, _)| *way))
    }

    fn bytes(&self) -> Vec<u8> {
        match self {
            Self::Text(text) => text.as_bytes().to_vec(),
            Self::Picture(bytes, _) => bytes.to_vec(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Contents {
    Text(Arc<str>),
    /// Whether they go from where they are, once they have come to another place.
    Files(Arc<[PathBuf]>, bool),
    /// One that also lies in these files. Programs that only know files get a picture as its file.
    Thing(Thing, Arc<[PathBuf]>),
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
        let (thing, files, texts) = match self {
            Self::Text(_) => (None, None, Some(TEXTS)),
            Self::Files(..) => (None, Some([FILES, COPIED]), Some(TEXTS)),
            // A browser would open the file of a text, and not write the text where somebody lets go.
            Self::Thing(thing @ Thing::Text(_), _) => (Some(thing.ways()), None, None),
            Self::Thing(thing, _) => (Some(thing.ways()), Some([FILES, COPIED]), None),
        };
        thing.into_iter().flatten().chain(files.into_iter().flatten()).chain(texts.into_iter().flatten())
    }

    pub(crate) fn text(&self) -> String {
        match self {
            Self::Text(text) => text.to_string(),
            Self::Thing(Thing::Text(text), _) => text.to_string(),
            Self::Files(files, _) | Self::Thing(_, files) => {
                files.iter().map(|file| file.to_string_lossy().into_owned()).collect::<Vec<_>>().join("\n")
            }
        }
    }

    fn bytes(&self, way: &str) -> Vec<u8> {
        let (files, is_cut) = match self {
            Self::Text(text) => return text.as_bytes().to_vec(),
            Self::Thing(thing, _) if ![FILES, COPIED].contains(&way) => return thing.bytes(),
            Self::Thing(_, files) => (files, &false),
            Self::Files(files, is_cut) => (files, is_cut),
        };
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
    use super::{COPIED, Contents, FILES, TEXTS, Thing, files_in, picture_in};

    #[test]
    fn pictures_are_known_by_their_kind_or_their_name() {
        assert_eq!(picture_in("image/jpeg"), Some((1, "jpg")));
        assert_eq!(picture_in("application/octet-stream;name=\"a b.JPEG\""), Some((6, "jpg")));
        assert_eq!(picture_in("application/octet-stream;name=\"a.exe\""), None);
        assert_eq!((picture_in("application/octet-stream"), picture_in("text/plain")), (None, None));
    }

    #[test]
    fn a_text_is_told_as_itself_and_a_picture_as_a_file_too() {
        let text = Contents::Thing(Thing::Text("ก".into()), ["/a".into()].into());
        assert_eq!((text.ways().collect::<Vec<_>>(), text.bytes("TEXT")), (TEXTS.to_vec(), "ก".into()));
        let picture = Contents::Thing(Thing::Picture([1, 2].into(), "jpg"), ["/a".into()].into());
        assert_eq!(picture.ways().collect::<Vec<_>>(), ["image/jpeg", FILES, COPIED]);
        assert_eq!(picture.bytes("image/jpeg"), [1, 2]);
    }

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
