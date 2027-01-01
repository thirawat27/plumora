//! The kinds of files that the programs open, as `shared-mime-info` knows them.

use std::collections::{BTreeSet, HashMap};
use std::io::Read;
use std::path::Path;

use plumora_base::clean;

use crate::files::text_of;
use crate::folders::Folders;
use crate::program::Program;

const LARGEST: u64 = 1 << 22;
/// Nobody reads more endings.
const MOST_ENDINGS: usize = 4;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kind {
    /// Such as `image/png`.
    pub id: String,
    /// In the language of the person, or the id if nobody has named it.
    pub name: String,
    /// Such as `png`.
    pub endings: Vec<String>,
}

/// Those that a program in a menu opens, by their names.
pub fn kinds(folders: &Folders, programs: &[Program], languages: &[&str]) -> Vec<Kind> {
    let opens = programs.iter().filter(|program| program.is_for_people).flat_map(|program| &program.opens);
    let all: BTreeSet<&str> = opens.map(String::as_str).filter(|id| is_file(id)).collect();
    let mut endings: HashMap<String, Vec<String>> = HashMap::new();
    for file in folders.kinds("globs2") {
        for line in text_of(&file, LARGEST).unwrap_or_default().lines() {
            let mut parts = line.split(':');
            let (Some(_), Some(id), Some(ending)) = (parts.next(), parts.next(), parts.next()) else { continue };
            let Some(ending) = ending.strip_prefix("*.").filter(|it| !it.contains(['*', '[', '?'])) else { continue };
            let known = endings.entry(id.to_string()).or_default();
            if known.len() < MOST_ENDINGS && !known.iter().any(|it| it == ending) {
                known.push(ending.to_string());
            }
        }
    }
    let mut kinds: Vec<Kind> = all
        .into_iter()
        .map(|id| {
            let files = folders.kinds(&format!("{id}.xml"));
            let name = files.iter().filter_map(|file| text_of(file, LARGEST)).find_map(|text| name(&text, languages));
            let endings = endings.remove(id).unwrap_or_default();
            Kind { id: id.to_string(), name: name.unwrap_or_else(|| id.to_string()), endings }
        })
        .collect();
    kinds.sort_by_cached_key(|kind| kind.name.to_lowercase());
    kinds
}

/// What a file is by its name, or else by how it begins. The best pattern wins, and after it the longest.
pub fn kind_of(folders: &Folders, path: &Path, languages: &[&str]) -> Kind {
    let id = id_of(folders, path);
    let files = folders.kinds(&format!("{id}.xml"));
    let name = files.iter().filter_map(|file| text_of(file, LARGEST)).find_map(|text| name(&text, languages));
    Kind { name: name.unwrap_or_else(|| id.clone()), id, endings: Vec::new() }
}

fn id_of(folders: &Folders, path: &Path) -> String {
    let Ok(is) = path.metadata() else { return "application/octet-stream".into() };
    if is.is_dir() {
        return "inode/directory".into();
    }
    let own = path.file_name().unwrap_or_default().to_string_lossy();
    let small = own.to_lowercase();
    let mut best: Option<((u32, usize), String)> = None;
    for file in folders.kinds("globs2") {
        for line in text_of(&file, LARGEST).unwrap_or_default().lines() {
            let mut parts = line.split(':');
            let (Some(weight), Some(id), Some(glob)) = (parts.next(), parts.next(), parts.next()) else { continue };
            let is_strict = parts.next().is_some_and(|flags| flags.split(',').any(|flag| flag == "cs"));
            let Some(weight) = weight.parse().ok().filter(|_| is_file(id)) else { continue };
            let fits = fits(if is_strict { &own } else { &small }, glob);
            if fits && best.as_ref().is_none_or(|(known, _)| *known < (weight, glob.len())) {
                best = Some(((weight, glob.len()), id.to_string()));
            }
        }
    }
    best.map_or_else(|| by_content(path, is.is_file()), |(_, id)| id)
}

/// Only the forms of patterns that are in use: an end, a beginning, or the whole name.
fn fits(name: &str, glob: &str) -> bool {
    let has = |part: &str| part.contains(['*', '[', '?']);
    match (glob.strip_prefix('*'), glob.strip_suffix('*')) {
        (Some(end), _) if !has(end) => name.len() > end.len() && name.ends_with(end),
        (_, Some(begin)) if !has(begin) => name.starts_with(begin),
        _ => name == glob,
    }
}

fn by_content(path: &Path, is_plain: bool) -> String {
    let mut begin = Vec::new();
    let mut read = || std::fs::File::open(path)?.take(1024).read_to_end(&mut begin);
    let is_read = is_plain && read().is_ok();
    // The last letter can be cut in two.
    let is_text = match std::str::from_utf8(&begin) {
        Ok(_) => true,
        Err(error) => error.error_len().is_none(),
    };
    if is_read && is_text && !begin.contains(&0) { "text/plain".into() } else { "application/octet-stream".into() }
}

/// The others are addresses. Nothing in it may lead to another folder.
fn is_file(id: &str) -> bool {
    let is_plain = |sign: char| sign.is_ascii_alphanumeric() || "+-._".contains(sign);
    let is_part = |part: &str| !part.is_empty() && !part.starts_with('.') && part.chars().all(is_plain);
    id.split_once('/').is_some_and(|(kind, more)| kind != "x-scheme-handler" && is_part(kind) && is_part(more))
}

/// In the first language that there is, or in English.
fn name(text: &str, languages: &[&str]) -> Option<String> {
    let tag = |language: &str| format!("<comment xml:lang=\"{language}\">");
    let tags = languages.iter().map(|language| tag(language)).chain(["<comment>".to_string()]);
    let found = tags.into_iter().find_map(|tag| text.split_once(&tag))?.1.split_once("</comment>")?.0;
    let found = found.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'");
    Some(clean(&found.replace("&amp;", "&"))).filter(|name| !name.is_empty())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::{Kind, is_file, kind_of, kinds, name};
    use crate::{Folders, installed};

    #[test]
    fn kinds_have_names_and_endings() {
        let data = std::env::temp_dir().join(format!("plumora-kinds-{}", std::process::id()));
        fs::create_dir_all(data.join("applications")).unwrap();
        fs::create_dir_all(data.join("mime/image")).unwrap();
        let program = "[Desktop Entry]\nType=Application\nName=A\nExec=true\n\
                       MimeType=image/png;x-scheme-handler/https;text/odd;../../etc;\n";
        fs::write(data.join("applications/a.desktop"), program).unwrap();
        fs::write(data.join("mime/globs2"), "# x\n50:image/png:*.png\n50:image/png:*.png:cs\n50:a/b:[x]*.y\n").unwrap();
        let about = "<mime-type><comment>PNG image</comment><comment xml:lang=\"th\">ภาพ PNG</comment></mime-type>";
        fs::write(data.join("mime/image/png.xml"), about).unwrap();
        let folders = Folders::new(vec![data.clone()], None);
        let found = kinds(&folders, &installed(&folders, &[]), &["th_TH", "th"]);
        fs::remove_dir_all(&data).unwrap();
        let kind = |id: &str, name: &str, endings: &[&str]| {
            let endings = endings.iter().map(ToString::to_string).collect();
            Kind { id: id.into(), name: name.into(), endings }
        };
        assert_eq!(found, [kind("text/odd", "text/odd", &[]), kind("image/png", "ภาพ PNG", &["png"])]);
    }

    #[test]
    fn a_file_is_known_by_its_name_or_by_how_it_begins() {
        let data = std::env::temp_dir().join(format!("plumora-kind-of-{}", std::process::id()));
        fs::create_dir_all(data.join("mime/text")).unwrap();
        let globs =
            "50:a/gz:*.gz\n50:a/tar:*.tar.gz\n50:text/c:*.c\n50:text/cc:*.C:cs\n60:a/b:makefile\n50:a/d:read*\n";
        fs::write(data.join("mime/globs2"), globs).unwrap();
        fs::write(data.join("mime/text/plain.xml"), "<comment>plain text</comment>").unwrap();
        let folders = Folders::new(vec![data.clone()], None);
        let of = |name: &str, text: &[u8]| {
            let path = data.join(name);
            fs::write(&path, text).unwrap();
            kind_of(&folders, &path, &[])
        };
        let all = ["x.gz", "X.Tar.GZ", "a.c", "Makefile", "README"].map(|name| of(name, b"").id);
        assert_eq!(all, ["a/gz", "a/tar", "text/c", "a/b", "a/d"]);
        assert_eq!(of("odd", "ที่".as_bytes()).name, "plain text");
        assert_eq!(of("bytes", &[0, 1, 255]).id, "application/octet-stream");
        assert_eq!(kind_of(&folders, &data, &[]).id, "inode/directory");
        fs::remove_dir_all(&data).unwrap();
    }

    #[test]
    fn a_name_is_read_without_marks() {
        assert_eq!(name("<comment>C &amp; C++</comment>", &["th"]).as_deref(), Some("C & C++"));
        assert_eq!((name("<comment></comment>", &[]), name("", &[])), (None, None));
        assert!(is_file("image/svg+xml") && !is_file("a/../b") && !is_file("a/..") && !is_file("a"));
    }
}
