//! The files that programs have used last, from the list that all programs share.

use crate::desk::{address_of, path_of};
use std::path::PathBuf;
use undora_shared::files::{text_of, write_whole};

/// More are in the list than anybody looks through.
const MOST: usize = 40;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Recent {
    pub path: PathBuf,
    pub is_folder: bool,
    /// The program that used it last: its name, and what opens a file with it.
    pub app: String,
    pub command: String,
    /// As the list writes it, which can be sorted as text.
    pub when: String,
}

const EMPTY: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<xbel version=\"1.0\"\n      \
    xmlns:bookmark=\"http://www.freedesktop.org/standards/desktop-bookmarks\"\n      \
    xmlns:mime=\"http://www.freedesktop.org/standards/shared-mime-info\"\n>\n</xbel>\n";

fn file() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from)?;
    let data = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|data| data.is_absolute());
    Some(data.unwrap_or_else(|| home.join(".local/share")).join("recently-used.xbel"))
}

/// Those that are still there, the newest first. A file on a server that does not answer lets this wait.
pub fn read() -> Vec<Recent> {
    let text = file().and_then(|file| text_of(&file).ok()).unwrap_or_default();
    let mut all = parse(&text);
    all.sort_by(|a, b| b.when.cmp(&a.when));
    let there = |recent: Recent| {
        let is_folder = recent.path.metadata().ok()?.is_dir();
        Some(Recent { is_folder, ..recent })
    };
    all.into_iter().filter_map(there).take(MOST).collect()
}

/// Takes one out of the list, or all.
pub fn forget(path: Option<PathBuf>) {
    let Some(file) = file().filter(|file| file.exists()) else { return };
    let new = match path {
        None => Ok(EMPTY.to_string()),
        Some(path) => text_of(&file).map(|text| without(&text, &path)),
    };
    if let Err(error) = new.and_then(|new| write_whole(&file, new.as_bytes())) {
        eprintln!("the list of the last files stays as it is: {error}");
    }
}

/// The parts of the list, each from its `<bookmark ` to behind its end, and where it begins. No part is looked
/// at twice, whatever is missing.
fn parts(text: &str) -> impl Iterator<Item = (usize, &str)> {
    const END: &str = "</bookmark>";
    let mut from = 0;
    std::iter::from_fn(move || {
        let start = from + text[from..].find("<bookmark ")?;
        from = start + text[start..].find(END)? + END.len();
        Some((start, &text[start..from]))
    })
}

fn parse(text: &str) -> Vec<Recent> {
    let read = |part: &str| {
        // A program that has a private window says so of what is opened there.
        if part.contains("<bookmark:private") {
            return None;
        }
        let head = tag(part, "<bookmark ")?;
        let used = |app: &&str| value(app, "modified").unwrap_or_default();
        let apps = part.match_indices("<bookmark:application ");
        // Nobody opens a file with more programs.
        let app =
            apps.take(100).filter_map(|(at, _)| tag(&part[at..], "<bookmark:application ")).max_by_key(used);
        Some(Recent {
            path: path_of(&value(head, "href")?)?,
            is_folder: false,
            app: app.and_then(|app| value(app, "name")).unwrap_or_default(),
            command: app.and_then(|app| value(app, "exec")).unwrap_or_default(),
            when: value(head, "modified").or_else(|| value(head, "added")).unwrap_or_default(),
        })
    };
    parts(text).filter_map(|(_, part)| read(part)).collect()
}

/// What stands in a tag that begins like this.
fn tag<'a>(text: &'a str, start: &str) -> Option<&'a str> {
    let rest = text.strip_prefix(start)?;
    Some(&rest[..rest.find('>')?])
}

fn value(tag: &str, name: &str) -> Option<String> {
    let start = format!("{name}=\"");
    let is_whole = |at: &usize| *at == 0 || tag[..*at].ends_with(|c: char| c.is_whitespace());
    let at = tag.match_indices(&start).map(|(at, _)| at).find(is_whole)? + start.len();
    let text = &tag[at..];
    let text = &text[..text.find('"')?];
    const SIGNS: [(&str, &str); 6] =
        [("&apos;", "'"), ("&#39;", "'"), ("&quot;", "\""), ("&lt;", "<"), ("&gt;", ">"), ("&amp;", "&")];
    Some(SIGNS.iter().fold(text.to_string(), |text, (sign, letter)| text.replace(sign, letter)))
}

/// The list without this file.
fn without(text: &str, path: &std::path::Path) -> String {
    let is_it = |part: &str| {
        let address = tag(part, "<bookmark ").and_then(|head| value(head, "href"));
        address
            .is_some_and(|address| address == address_of(path) || path_of(&address).as_deref() == Some(path))
    };
    let (mut new, mut from) = (String::new(), 0);
    for (at, part) in parts(text).filter(|(_, part)| is_it(part)) {
        new += &text[from..at];
        from = at + part.len();
    }
    new + &text[from..]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    const LIST: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<xbel version="1.0">
  <bookmark href="file:///home/a/Bericht%20&amp;%20Plan.odt" added="2026-01-01T10:00:00Z" modified="2026-03-01T10:00:00Z" visited="2026-03-01T10:00:00Z">
    <info><metadata owner="http://freedesktop.org"><mime:mime-type type="text/plain"/>
      <bookmark:applications>
        <bookmark:application name="Mousepad" exec="&apos;mousepad %u&apos;" modified="2026-01-01T10:00:00Z" count="1"/>
        <bookmark:application name="LibreOffice" exec="&apos;soffice %u&apos;" modified="2026-03-01T10:00:00Z" count="1"/>
      </bookmark:applications></metadata></info>
  </bookmark>
  <bookmark href="file:///home/a/secret.png" added="2026-04-01T10:00:00Z" modified="2026-04-01T10:00:00Z">
    <info><metadata owner="http://freedesktop.org"><bookmark:private/></metadata></info>
  </bookmark>
  <bookmark href="sftp://server/file" modified="2026-04-01T10:00:00Z"></bookmark>
  <bookmark href="file:///home/a/b.txt" added="2026-02-01T10:00:00Z"></bookmark>
</xbel>
"#;

    #[test]
    fn the_last_files_have_the_program_that_used_them() {
        let all = parse(LIST);
        let names: Vec<&Path> = all.iter().map(|recent| recent.path.as_path()).collect();
        // Nothing of a private window, and nothing that is not on this computer.
        assert_eq!(names, ["/home/a/Bericht & Plan.odt", "/home/a/b.txt"].map(Path::new));
        assert_eq!((all[0].app.as_str(), all[0].command.as_str()), ("LibreOffice", "'soffice %u'"));
        assert_eq!(all[1].when, "2026-02-01T10:00:00Z");
    }

    #[test]
    fn one_file_can_be_taken_out() {
        let new = without(LIST, Path::new("/home/a/Bericht & Plan.odt"));
        assert_eq!(parse(&new).len(), 1);
        assert!(new.contains("secret.png") && new.ends_with("</xbel>\n") && !new.contains("Bericht"));
        assert_eq!(without(LIST, Path::new("/home/a/c")), LIST);
        assert!(parse(EMPTY).is_empty());
    }

    #[test]
    fn a_broken_list_is_no_harm() {
        for text in ["", "<bookmark ", "<bookmark href=\"file:///a", "<bookmark href=\"file:///a\"", "\0<<>>"]
        {
            assert!(parse(text).is_empty(), "{text}");
        }
        // Neither does one without an end take long.
        let start = std::time::Instant::now();
        assert!(parse(&"<bookmark ".repeat(300_000)).is_empty());
        assert_eq!(parse(&format!("{}{LIST}", "<bookmark ".repeat(300_000))).len(), 1);
        assert!(start.elapsed().as_secs() < 5);
        for end in 0..LIST.len() {
            _ = parse(&LIST[..end]);
        }
    }
}
