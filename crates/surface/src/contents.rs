//! What is copied or carried to other programs: a text or files, in the ways in which programs ask for them.

use std::fs::File;
use std::io::Write;
use std::os::fd::OwnedFd;
use std::path::PathBuf;
use std::sync::Arc;
use std::thread;

use plumora_base::address_of;

/// How programs call a text, with the best first. The others are from programs for X11.
pub(crate) const TEXTS: [&str; 5] = ["text/plain;charset=utf-8", "UTF8_STRING", "text/plain", "STRING", "TEXT"];
/// How they call files.
pub(crate) const FILES: &str = "text/uri-list";
/// Most file managers want to know as well whether the files are copied or moved.
const COPIED: &str = "x-special/gnome-copied-files";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Contents {
    Text(Arc<str>),
    Files(Arc<[PathBuf]>),
}

impl Contents {
    pub(crate) fn ways(&self) -> impl Iterator<Item = &'static str> {
        let files = matches!(self, Self::Files(_)).then_some([FILES, COPIED]);
        files.into_iter().flatten().chain(TEXTS)
    }

    pub(crate) fn text(&self) -> String {
        match self {
            Self::Text(text) => text.to_string(),
            Self::Files(files) => {
                files.iter().map(|file| file.to_string_lossy().into_owned()).collect::<Vec<_>>().join("\n")
            }
        }
    }

    fn bytes(&self, way: &str) -> Vec<u8> {
        let Self::Files(files) = self else { return self.text().into_bytes() };
        let addresses = files.iter().map(|file| address_of(file));
        match way {
            FILES => addresses.map(|address| address + "\r\n").collect::<String>().into_bytes(),
            COPIED => format!("copy\n{}", addresses.collect::<Vec<_>>().join("\n")).into_bytes(),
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
    use super::{COPIED, Contents, FILES, TEXTS};

    #[test]
    fn files_are_told_as_every_program_wants_them() {
        let files = Contents::Files(["/a b", "/ก"].map(Into::into).into());
        let told = |way| String::from_utf8(files.bytes(way)).unwrap();
        assert_eq!(told(FILES), "file:///a%20b\r\nfile:///%E0%B8%81\r\n");
        assert_eq!(told(COPIED), "copy\nfile:///a%20b\nfile:///%E0%B8%81");
        assert_eq!((told(TEXTS[0]), files.text()), ("/a b\n/ก".into(), "/a b\n/ก".into()));
        assert_eq!((files.ways().next(), files.ways().count()), (Some(FILES), 7));
        let text = Contents::Text("ก".into());
        assert_eq!((text.bytes(TEXTS[2]), text.ways().count()), ("ก".into(), 5));
    }
}
