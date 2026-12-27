//! Which program does what: opens the web, the folders and every kind of file, by the lists that all desktops
//! share; and the terminal, by the list of `xdg-terminal-exec`.

use super::{ask, keep, kept, read_openers};
use crate::apps::{self, App};
use crate::words::Word;
use std::path::{Path, PathBuf};

/// Something that one program does for all others.
pub struct Kind {
    /// The name for the command line.
    pub name: &'static str,
    pub word: Word,
    pub picture: &'static str,
    /// The first of them says who does it now.
    types: &'static [&'static str],
    /// Programs of another kind open these files, too: an editor for code opens a whole folder.
    category: Option<&'static str>,
}

const fn kind(
    name: &'static str,
    word: Word,
    picture: &'static str,
    types: &'static [&'static str],
    category: Option<&'static str>,
) -> Kind {
    Kind { name, word, picture, types, category }
}

pub const KINDS: [Kind; 14] = [
    kind(
        "web",
        Word::Browser,
        "browser",
        &["x-scheme-handler/https", "x-scheme-handler/http", "text/html"],
        None,
    ),
    kind("mail", Word::Mail, "mail", &["x-scheme-handler/mailto"], None),
    kind("files", Word::Files, "files", &["inode/directory"], Some("FileManager")),
    kind("terminal", Word::Terminal, "terminal", &[], Some("TerminalEmulator")),
    kind("calculator", Word::Calculator, "calculator", &[], Some("Calculator")),
    kind("text", Word::TextFiles, "file-text", &["text/plain", "text/markdown", "text/x-log"], None),
    kind("documents", Word::Documents, "file-document", DOCUMENTS, None),
    kind("tables", Word::Tables, "file-sheet", TABLES, None),
    kind("slides", Word::Slides, "file-slides", SLIDES, None),
    kind("pdf", Word::Pdf, "file-pdf", &["application/pdf"], None),
    kind("pictures", Word::Pictures, "file-picture", PICTURES, None),
    kind("music", Word::Music, "file-sound", MUSIC, None),
    kind("video", Word::Video, "file-video", VIDEOS, None),
    kind("code", Word::SourceCode, "file-code", CODE, None),
];

/// So many of them are for the desktop itself; the others open files.
pub const OF_THE_DESKTOP: usize = 5;

const TERMINAL: usize = 3;

const DOCUMENTS: &[&str] = &[
    "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
    "application/vnd.oasis.opendocument.text",
    "application/msword",
    "application/rtf",
    "text/rtf",
];
const TABLES: &[&str] = &[
    "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
    "application/vnd.oasis.opendocument.spreadsheet",
    "application/vnd.ms-excel",
    "text/csv",
];
const SLIDES: &[&str] = &[
    "application/vnd.openxmlformats-officedocument.presentationml.presentation",
    "application/vnd.oasis.opendocument.presentation",
    "application/vnd.ms-powerpoint",
];
const PICTURES: &[&str] = &[
    "image/png",
    "image/jpeg",
    "image/gif",
    "image/webp",
    "image/bmp",
    "image/tiff",
    "image/svg+xml",
    "image/avif",
    "image/heif",
    "image/jxl",
];
const MUSIC: &[&str] = &[
    "audio/mpeg",
    "audio/flac",
    "audio/ogg",
    "audio/x-vorbis+ogg",
    "audio/x-opus+ogg",
    "audio/x-wav",
    "audio/mp4",
    "audio/aac",
];
const VIDEOS: &[&str] = &[
    "video/mp4",
    "video/x-matroska",
    "video/webm",
    "video/quicktime",
    "video/x-msvideo",
    "video/mpeg",
    "video/ogg",
];
const CODE: &[&str] = &[
    "text/x-csrc",
    "text/x-chdr",
    "text/x-c++src",
    "text/x-python",
    "text/x-java",
    "text/rust",
    "text/css",
    "text/javascript",
    "application/javascript",
    "application/json",
    "application/xml",
    "application/x-shellscript",
    "application/x-yaml",
];

/// Who does it, and who could.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Doers {
    pub now: Option<String>,
    pub all: Vec<String>,
}

/// The programs for each of the kinds. Asks other programs: not for the thread that draws.
pub fn doers() -> Vec<Doers> {
    KINDS.iter().map(doers_of).collect()
}

fn doers_of(kind: &Kind) -> Doers {
    let is_of = |id: &str, category: &str| {
        apps::value_of(id, "Categories").is_some_and(|all| all.split(';').any(|known| known == category))
    };
    let Some(first) = kind.types.first() else {
        let category = kind.category.unwrap_or_default();
        let all: Vec<String> = apps::ids().into_iter().filter(|id| is_of(id, category)).collect();
        let is_there = |id: &String| all.contains(id);
        let now = match kind.name {
            "terminal" => preferred_terminals().into_iter().find(is_there),
            _ => kept(kind.name).map(|text| text.trim().to_string()).filter(is_there),
        };
        let usual = || all.iter().find(|id| USUAL.contains(&id.as_str())).or(all.first()).cloned();
        return Doers { now: now.or_else(usual), all };
    };
    let (now, all) = ask(&["gio", "mime", first]).map(|text| read_openers(&text)).unwrap_or_default();
    let id = |name: String| name.trim_end_matches(".desktop").to_string();
    let (now, mut all) = (now.map(id), all.into_iter().map(id).collect::<Vec<_>>());
    if let Some(category) = kind.category {
        all.retain(|id| Some(id) == now.as_ref() || is_of(id, category));
    }
    // One that no menu shows is a helper of another program.
    all.retain(|id| Some(id) == now.as_ref() || apps::value_of(id, "Exec").is_some());
    Doers { now, all }
}

/// What the desktop brings along itself, before any others.
const USUAL: [&str; 2] = ["foot", "galculator"];

/// Makes a program the one for this. It gets only the files that it says it can open; for the others
/// everything stays as it is. Says who does it then: a list of somebody else can come before ours.
pub fn set_doer(kind: usize, id: &str) -> Doers {
    let Some(kind) = KINDS.get(kind) else { return Doers::default() };
    if kind.name == "terminal" {
        keep_terminal(id);
    } else if kind.types.is_empty() {
        keep(kind.name, &format!("{id}\n"));
    } else {
        let opens = apps::value_of(id, "MimeType").unwrap_or_default();
        let opens: Vec<&str> = opens.split(';').collect();
        for (place, name) in kind.types.iter().enumerate() {
            if place == 0 || opens.contains(name) {
                _ = ask(&["gio", "mime", name, &format!("{id}.desktop")]);
            }
        }
    }
    doers_of(kind)
}

/// The number of a kind by its name for the command line.
pub fn named(name: &str) -> Option<usize> {
    KINDS.iter().position(|kind| kind.name == name)
}

/// The program that does this now.
pub fn doer(kind: usize) -> Option<String> {
    doers_of(KINDS.get(kind)?).now
}

// ---- The terminal

/// The list of this desktop alone: whoever uses another desktop beside it can like another terminal there.
const TERMINALS: &str = "plumora-xdg-terminals.list";

fn lists_of_terminals() -> Vec<PathBuf> {
    let folders = std::iter::once(super::config()).chain(super::config_dirs());
    let names = [TERMINALS, "xdg-terminals.list"];
    folders.flat_map(|folder| names.map(|name| folder.join(name))).collect()
}

/// The names of terminals by the lists, the most wanted first.
fn preferred_terminals() -> Vec<String> {
    let texts = lists_of_terminals().into_iter().filter_map(|file| std::fs::read_to_string(file).ok());
    texts.flat_map(|text| read_terminals(&text)).collect()
}

/// The lines of such a list: `id.desktop`, some with the name of an action. One that begins with `-` or `/`
/// says something else.
fn read_terminals(text: &str) -> Vec<String> {
    let names = text.lines().map(str::trim).filter(|line| !line.starts_with(['#', '-', '+', '/']));
    names.filter_map(|line| line.split(':').next()?.strip_suffix(".desktop")).map(str::to_string).collect()
}

fn keep_terminal(id: &str) {
    let file = super::config().join(TERMINALS);
    if let Err(error) = std::fs::create_dir_all(super::config()).and_then(|()| put_first(&file, id)) {
        eprintln!("{}: {error}", file.display());
    }
}

/// What else is in the list stays, after the new one.
fn put_first(file: &Path, id: &str) -> std::io::Result<()> {
    let before = undora_shared::files::text_of(file)?;
    let name = format!("{id}.desktop");
    let others = before.lines().filter(|line| line.trim() != name);
    let text: String = std::iter::once(name.as_str()).chain(others).map(|line| format!("{line}\n")).collect();
    undora_shared::files::write_whole(file, text.as_bytes())
}

/// A program that needs a terminal, with the words that open one before its own. Reads only files.
pub fn in_terminal(words: &[String]) -> Vec<String> {
    opened(words, false)
}

/// The same for one that only says something and ends: the terminal stays, if it can.
pub fn in_open_terminal(words: &[String]) -> Vec<String> {
    opened(words, true)
}

fn opened(words: &[String], stays: bool) -> Vec<String> {
    let terminal = doers_of(&KINDS[TERMINAL]).now;
    let mut before = terminal.and_then(|id| before_words(&id)).unwrap_or_else(|| vec!["foot".to_string()]);
    let program = before[0].rsplit('/').next().unwrap_or_default();
    let hold = match program {
        "foot" | "footclient" | "kitty" | "konsole" | "alacritty" | "xfce4-terminal" => Some("--hold"),
        "xterm" | "uxterm" => Some("-hold"),
        _ => None,
    };
    if let Some(hold) = hold.filter(|_| stays) {
        before.insert(1, hold.to_string());
    }
    before.into_iter().chain(words.iter().cloned()).collect()
}

fn before_words(id: &str) -> Option<Vec<String>> {
    let mut words = apps::command_of(id)?;
    let own = ["TerminalArgExec", "X-TerminalArgExec"].iter().find_map(|key| apps::value_of(id, key));
    let program = Path::new(words.first()?).file_name()?.to_str()?.to_string();
    let way = own.unwrap_or_else(|| way_of(&program).to_string());
    words.extend((!way.is_empty()).then_some(way));
    Some(words)
}

/// The option after which a terminal takes a program with its words, where its file does not say it.
fn way_of(program: &str) -> &'static str {
    match program {
        "foot" | "footclient" | "kitty" => "",
        "gnome-terminal" | "kgx" | "gnome-console" | "ptyxis" => "--",
        "xfce4-terminal" | "mate-terminal" | "terminator" => "-x",
        "wezterm" | "wezterm-gui" => "start",
        _ => "-e",
    }
}

/// A terminal that begins in a folder.
pub fn terminal_in(folder: &Path) -> Option<Vec<String>> {
    let id = doers_of(&KINDS[TERMINAL]).now?;
    let mut words = apps::command_of(&id)?;
    // All others begin where they are started; these ask a copy of themselves that runs already.
    let program = Path::new(words.first()?).file_name()?.to_str()?;
    if matches!(program, "gnome-terminal" | "xfce4-terminal" | "mate-terminal" | "footclient") {
        words.push(format!("--working-directory={}", folder.display()));
    }
    Some(words)
}

/// Starts the program for this from the command line: the desktop does it, so that the icon of the program
/// moves; without the desktop it starts alone.
pub fn start(name: &str, folder: Option<&Path>, tell: impl Fn(&[&str]) -> bool) -> Result<(), String> {
    let names = || KINDS.map(|kind| kind.name).join(", ");
    let kind = named(name).ok_or_else(|| format!("{name} is not one of: {}", names()))?;
    if let (TERMINAL, Some(folder)) = (kind, folder) {
        let words = terminal_in(folder).ok_or("there is no terminal")?;
        let started = std::process::Command::new(&words[0]).args(&words[1..]).current_dir(folder).spawn();
        return started.map(drop).map_err(|error| format!("{}: {error}", words[0]));
    }
    let Some(id) = doer(kind) else {
        // There one sees what is missing, and what could do it.
        tell(&["settings", if kind < OF_THE_DESKTOP { "apps" } else { "openswith" }]);
        return Err(format!("no program for {name}"));
    };
    if tell(&["start", &id]) {
        return Ok(());
    }
    let app: Option<App> = apps::by_id(&id);
    app.map(|app| app.start()).ok_or_else(|| format!("there is no {id}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_of_terminals_is_read() {
        let text = "# mine\n/execarg_default:a.desktop:-e\n-no.desktop\norg.kde.konsole.desktop:new\nfoot.desktop\nnonsense\n\n";
        assert_eq!(read_terminals(text), ["org.kde.konsole", "foot"]);
    }

    #[test]
    fn a_list_that_cannot_be_read_stays() {
        let file = std::env::temp_dir().join(format!("undora-terminals-{}", std::process::id()));
        std::fs::write(&file, "# mine\na.desktop\nfoot.desktop\n").unwrap();
        put_first(&file, "foot").unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "foot.desktop\n# mine\na.desktop\n");
        std::fs::write(&file, b"# caf\xe9\na.desktop\n").unwrap();
        assert!(put_first(&file, "foot").is_err());
        assert_eq!(std::fs::read(&file).unwrap(), b"# caf\xe9\na.desktop\n");
        std::fs::remove_file(&file).unwrap();
    }

    #[test]
    fn every_kind_has_a_name_of_its_own() {
        for (place, kind) in KINDS.iter().enumerate() {
            assert_eq!(named(kind.name), Some(place));
            assert!(kind.category.is_some() || !kind.types.is_empty());
        }
        assert_eq!(KINDS[TERMINAL].name, "terminal");
        assert_eq!(named("nothing"), None);
        assert_eq!([way_of("foot"), way_of("gnome-terminal"), way_of("xterm")], ["", "--", "-e"]);
    }
}
