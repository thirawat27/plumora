//! The pictures of files, folders and answers.

use std::path::Path;

use plumora_look::{Picture, picture};

pub const ANSWER: Picture = picture!("icons", "calculator");
pub const FOLDER: Picture = picture!("icons", "folder");
pub const SET: Picture = picture!("icons", "program");
pub const HOME: Picture = picture!("icons", "home");

/// The folders that `user-dirs.dirs` names, by the words in it.
pub const FOLDERS: [(&str, &str, Picture); 8] = [
    ("DESKTOP", "Desktop", picture!("icons", "folder-desktop")),
    ("DOCUMENTS", "Documents", picture!("icons", "folder-documents")),
    ("DOWNLOAD", "Downloads", picture!("icons", "folder-download")),
    ("PICTURES", "Pictures", picture!("icons", "folder-pictures")),
    ("MUSIC", "Music", picture!("icons", "folder-music")),
    ("VIDEOS", "Videos", picture!("icons", "folder-videos")),
    ("PUBLICSHARE", "Public", picture!("icons", "folder-public")),
    ("TEMPLATES", "Templates", picture!("icons", "folder-templates")),
];

const FILES: [(&str, Picture); 14] = [
    ("txt log md rst org nfo", picture!("icons", "file-text")),
    ("pdf ps djvu", picture!("icons", "file-pdf")),
    ("png jpg jpeg gif webp svg bmp tiff tif heic avif ico xcf psd raw", picture!("icons", "file-picture")),
    ("mp3 ogg oga flac wav m4a aac opus mid wma", picture!("icons", "file-sound")),
    ("mp4 mkv webm avi mov m4v mpg mpeg wmv ogv", picture!("icons", "file-video")),
    ("doc docx odt rtf pages tex", picture!("icons", "file-document")),
    ("xls xlsx ods csv tsv numbers", picture!("icons", "file-sheet")),
    ("ppt pptx odp key", picture!("icons", "file-slides")),
    ("zip tar gz tgz xz bz2 zst 7z rar lz4", picture!("icons", "file-archive")),
    ("deb rpm apk flatpak appimage flatpakref snap", picture!("icons", "file-package")),
    ("html htm url webloc", picture!("icons", "file-web")),
    ("ttf otf woff woff2", picture!("icons", "file-font")),
    ("epub mobi azw3 fb2", picture!("icons", "file-book")),
    ("rs c h cpp hpp py js ts sh go java kt rb php lua css json toml yaml yml xml sql", picture!("icons", "file-code")),
];
const OTHER: Picture = picture!("icons", "file-unknown");

/// By the end of its name.
pub fn of_file(path: &Path) -> Picture {
    let end = path.extension().and_then(|end| end.to_str()).unwrap_or_default().to_lowercase();
    let known = FILES.iter().find(|(ends, _)| !end.is_empty() && ends.split(' ').any(|it| it == end));
    known.map_or(OTHER, |(_, picture)| *picture)
}
