//! The pictures of files and folders.

use std::path::Path;

use crate::pictures::Picture;

macro_rules! drawn {
    ($name:literal) => {
        Picture { name: $name, svg: include_bytes!(concat!("../../../assets/icons/", $name, ".svg")) }
    };
}

pub const FOLDER: Picture = drawn!("folder");

/// The folders that `user-dirs.dirs` names, by the words in it.
pub const FOLDERS: [(&str, &str, Picture); 8] = [
    ("DESKTOP", "Desktop", drawn!("folder-desktop")),
    ("DOCUMENTS", "Documents", drawn!("folder-documents")),
    ("DOWNLOAD", "Downloads", drawn!("folder-download")),
    ("PICTURES", "Pictures", drawn!("folder-pictures")),
    ("MUSIC", "Music", drawn!("folder-music")),
    ("VIDEOS", "Videos", drawn!("folder-videos")),
    ("PUBLICSHARE", "Public", drawn!("folder-public")),
    ("TEMPLATES", "Templates", drawn!("folder-templates")),
];

const FILES: [(&str, Picture); 14] = [
    ("txt log md rst org nfo", drawn!("file-text")),
    ("pdf ps djvu", drawn!("file-pdf")),
    ("png jpg jpeg gif webp svg bmp tiff tif heic avif ico xpm xcf psd raw", drawn!("file-picture")),
    ("mp3 ogg oga flac wav m4a aac opus mid wma", drawn!("file-sound")),
    ("mp4 mkv webm avi mov m4v mpg mpeg wmv ogv", drawn!("file-video")),
    ("doc docx odt rtf pages tex", drawn!("file-document")),
    ("xls xlsx ods csv tsv numbers", drawn!("file-sheet")),
    ("ppt pptx odp key", drawn!("file-slides")),
    ("zip tar gz tgz xz bz2 zst 7z rar lz4", drawn!("file-archive")),
    ("deb rpm apk flatpak appimage flatpakref snap", drawn!("file-package")),
    ("html htm url webloc", drawn!("file-web")),
    ("ttf otf woff woff2", drawn!("file-font")),
    ("epub mobi azw3 fb2", drawn!("file-book")),
    ("rs c h cpp hpp py js ts sh go java kt rb php lua css json toml yaml yml xml sql", drawn!("file-code")),
];
const OTHER: Picture = drawn!("file-unknown");

/// By the end of its name.
pub fn of_file(path: &Path) -> Picture {
    let end = path.extension().and_then(|end| end.to_str()).unwrap_or_default().to_lowercase();
    let known = FILES.iter().find(|(ends, _)| !end.is_empty() && ends.split(' ').any(|it| it == end));
    known.map_or(OTHER, |(_, picture)| *picture)
}
