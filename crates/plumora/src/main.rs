//! The desktop of Undora OS: wallpaper, task bar, start menu and quick settings.
//!
//! Alovira draws everything. The windows of Alovira itself cannot stand at an edge of the
//! screen, so this program opens the surfaces and lets Alovira paint into them.
#![cfg(target_os = "linux")]

mod access;
mod afar;
mod agenda;
mod apps;
mod awake;
mod bars;
mod bus;
mod clips;
mod commands;
mod dates;
mod dbus;
mod desk;
mod door;
mod drives;
mod extensions;
mod files;
mod find;
mod folders;
mod habits;
mod keys;
mod launchers;
mod letters;
mod lines;
mod lock;
mod login;
mod look;
mod notice;
mod notices;
mod page;
mod pictures;
mod places;
mod power;
mod reactions;
mod reader;
mod recent;
mod resources;
mod setting;
mod shell;
mod style;
mod system;
mod themes;
mod things;
mod units;
mod unpack;
mod wayland;
mod words;
mod worker;

use crate::words::Language;
use std::ffi::OsString;
use std::os::unix::net::UnixDatagram;
use std::path::PathBuf;
use std::process::ExitCode;

/// What a person can ask for. The words that only other parts of the desktop use are not here.
const HELP: &str = "\
Plumora, the desktop. Without a command it begins; each command is for the desktop that runs.

To open
  menu                            the start menu
  panel                           the panel with the switches and the calendar
  messages                        the messages
  overview                        all windows
  settings [<page>]               the settings, such as: settings display
  clipboard                       what was copied before
  emoji                           the emoji
  run                             a line for a command
  shortcuts                       all keys
  drives                          the drives
  tray                            the signs of programs
  keyboard                        the keyboard on the screen
  card <picture> <text>           a picture with a text

To change
  setting                         prints all settings and what they are
  setting <name> <value>          changes one
  switch <setting>                turns one on or off
  dark on | off                   dark or light
  wallpaper <picture> [<screen>]  the wallpaper
  theme <archive>                 installs a theme
  look save | take <file>         keeps how everything looks, or takes it from a file
  usual                           makes everything as it was on the first day
  tiling                          windows side by side, or free
  languages                       the languages
  screen-reader                   turns the screen reader on or off
  turning                         lets the screen turn, or not
  touchpad [on | off]             the touchpad

Sound, light and media
  louder, quieter, mute           the sound
  volume <percent>
  brighter, darker                the screen
  brightness <percent>
  keys-brighter, keys-darker, keys-light
                                  the light of the keyboard
  play, pause, next, previous     what plays

Programs and windows
  apps                            prints the programs
  actions <program>               prints what a program offers beside opening it
  start <program> [<action>]      opens a program
  open <program> <file>           opens a file with it
  program <kind> [<folder>]       opens the chosen one for: web, files, terminal and others
  fast <program>                  opens it with the fast graphics card
  windows                         prints the windows with their numbers
  window show | hide | close | maximize | fullscreen | restore <number>
  workspace <number>              goes to a workspace
  arrange none | halves | main | row | one
                                  puts the windows side by side
  find <name>                     prints files with such a name

Extensions and things on the desktop
  extension list | install <path> | remove <name> | on <name> | off <name>
  extensions, things              opens their page
  things add <kind> [<what>]      kinds: clock, note, month, media, resources, photo, launcher, extension
  things remove <number>

The session
  lock [--saver]                  locks the screen
  leave log-out | restart | shut-down
  timer <seconds>                 a timer
  ai                              the page for AI programs
  fix-typing                      repairs selected text of the wrong keyboard layout
  read-again                      reads the files of the settings again
  rebirth                         begins the desktop anew; the windows stay

  help, version";

fn main() -> ExitCode {
    // `plumora menu` opens or closes the start menu of the desktop that runs already;
    // labwc starts it for the Windows key.
    let words = match texts(std::env::args_os().skip(1).collect()) {
        Ok(words) => words,
        Err(error) => {
            eprintln!("plumora: {error}");
            return ExitCode::FAILURE;
        }
    };
    let result = match words.first().map(String::as_str) {
        None => {
            system::restore_screens();
            wayland::run(shell::Shell::new())
        }
        Some("help" | "--help" | "-h") => {
            println!("{HELP}");
            Ok(())
        }
        Some("version" | "--version" | "-V") => {
            println!("plumora {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        Some("login") => {
            system::restore_screens();
            login::run()
        }
        Some("lock") => lock::guard::lock(&words[1..]),
        // The other parts of the lock, which only it starts.
        Some(part @ ("lock-guard" | "lock-screen" | "lock-check" | "lock-voice")) => {
            lock::part(part, &words[1..])
        }
        Some("lock-look") if words.len() == 2 => {
            lock::write_look(std::path::Path::new(&words[1])).map(|settings| println!("{settings}"))
        }
        // For the package.
        Some("lock-words") if words.len() == 2 => {
            // The package has to know them.
            let show =
                |files: Vec<std::path::PathBuf>| files.iter().for_each(|file| println!("{}", file.display()));
            lock::write_words(std::path::Path::new(&words[1])).map(show).map_err(Into::into)
        }
        // For `undora contain`.
        Some("door") if words.len() == 2 => door::keep(std::path::Path::new(&words[1])),
        // For the windows of the tools.
        Some("page") if words.len() == 1 => page::ask(false),
        Some("page") if words[1..] == ["?"] => page::ask(true),
        // For mako, which has a new message.
        Some("message") if words.len() == 2 || words.len() == 3 => {
            notice::arrive(&words[1], words.get(2).map(String::as_str)).map_err(Into::into)
        }
        // For `wl-paste`, which has something new that was copied.
        Some("copied") if words.len() == 1 => {
            let state = std::env::var("CLIPBOARD_STATE").ok();
            clips::remember(std::io::stdin().lock(), state.as_deref()).map_err(Into::into)
        }
        // For the tools of an AI.
        Some("apps") if words.len() == 1 => {
            for app in apps::installed(&Language::of_session()) {
                println!("{}\t{}", app.id, app.name);
            }
            Ok(())
        }
        Some("actions") if words.len() == 2 => {
            for (action, name, _) in apps::actions(&words[1], &Language::of_session()) {
                println!("{action}\t{name}");
            }
            Ok(())
        }
        Some("find") if words.len() == 2 => {
            find::named(&words[1], 20).iter().for_each(|path| println!("{}", path.display()));
            Ok(())
        }
        Some("windows") if words.len() == 1 => windows(),
        // Whatever program the person has chosen for the web, the folders and so on.
        Some("program") if words.len() == 2 || words.len() == 3 => {
            let tell =
                |words: &[&str]| send(&words.iter().map(|word| word.to_string()).collect::<Vec<_>>()).is_ok();
            let folder = words.get(2).map(std::path::Path::new);
            system::programs::start(&words[1], folder, tell).map_err(Into::into)
        }
        Some("extension") if words.len() == 3 && words[1] == "run" => extensions::ours::run(&words[2]),
        Some("extension") if words[1..] == ["list"] => {
            print!("{}", extensions::list(&Language::of_session()));
            Ok(())
        }
        Some("setting") if words.len() == 1 => {
            print!("{}", shell::changes::all());
            Ok(())
        }
        _ => ask(&words),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("plumora: {error}");
            ExitCode::FAILURE
        }
    }
}

/// The words of a command. A name can be other bytes, such as one from an old disk. Files are chosen for extensions in
/// a file manager, which does not show what a command says, so that the desktop tells it there.
fn texts(words: Vec<OsString>) -> Result<Vec<String>, String> {
    let Some(damaged) = words.iter().find(|word| word.to_str().is_none()) else {
        return Ok(words.iter().map(|word| word.to_string_lossy().into_owned()).collect());
    };
    let name = damaged.to_string_lossy().into_owned();
    if let [extension, files, id, _, _, ..] = &words[..]
        && extension == "extension"
        && files == "files"
    {
        return Ok(["extension", "damaged", &id.to_string_lossy(), &name].map(str::to_string).to_vec());
    }
    Err(format!("{name}: this name is not valid Unicode; rename it first"))
}

/// The longest word for the desktop, in bytes: a hundred files with long names.
const LONGEST: usize = 1 << 16;

/// Where the desktop listens. Only the person can write there.
fn socket() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?).join("plumora"))
}

fn ask(words: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    if let Some(answer) = shell::level::change(words) {
        // Without a desktop the key has worked all the same.
        _ = send(&answer);
        return Ok(());
    }
    if let Some(done) = shell::media::change(words) {
        return done;
    }
    let known = matches!(
        words.iter().map(String::as_str).collect::<Vec<_>>()[..],
        ["menu" | "panel" | "overview" | "rebirth" | "settings" | "tiling" | "languages" | "fix-typing"]
            | ["usual"
                | "read-again"
                | "emoji"
                | "clipboard"
                | "shortcuts"
                | "keyboard"
                | "bar"
                | "screen-reader"
                | "tray"
                | "turning"
                | "run"
                | "drives"
                | "messages"]
            | ["fast", _]
            | ["card", _, _]
            | ["wallpaper" | "start" | "theme" | "switch", _]
            | ["settings", _]
            | ["look", "save" | "take", _]
            | ["wallpaper", _, _]
            | ["arrange", "none" | "halves" | "main" | "row" | "one"]
            | ["dark", "on" | "off"]
            | ["leave", "log-out" | "restart" | "shut-down"]
            | ["timer", _]
            | ["start" | "open", _, _]
            | ["window", "show" | "hide" | "close" | "maximize" | "fullscreen" | "restore", _]
            | ["workspace", _]
            | ["setting", _, _]
            | ["ai"]
            | ["ai", "changed"]
            | ["stage", _, _]
            | ["idle", "dim" | "sleep" | "back"]
            | ["locked", "yes" | "no"]
            | ["extensions" | "things"]
            | ["extension", "install" | "remove" | "on" | "off", _]
            | ["extension", "files", _, _, _, ..]
            | ["extension", "damaged", _, _]
            | ["things", "add", "clock" | "note" | "month" | "media" | "resources"]
            | ["things", "add", "clock" | "photo" | "launcher" | "extension", _]
            | ["things", "remove", _]
            | ["things", "photo", _, _]
    );
    if !known {
        return Err(
            format!("there is no command “{}”. “plumora help” shows all of them", words.join(" ")).into()
        );
    }
    if shows_something(&words.iter().map(String::as_str).collect::<Vec<_>>()) && lock::guard::tell("") {
        return Err("the screen is locked".into());
    }
    if let [what, name] = words {
        let is_there = match what.as_str() {
            "settings" => shell::Page::named(name).is_some(),
            "switch" => shell::changes::is_switch(name),
            _ => true,
        };
        if !is_there {
            return Err(format!("there is no {what} {name}").into());
        }
    }
    if let [setting, name, value] = words
        && setting == "setting"
    {
        shell::changes::check(name, value)?;
    }
    if let [verb, id, what] = words {
        // The desktop cannot answer, so that what is not possible is said here.
        let is_possible = match verb.as_str() {
            "start" => apps::actions(id, &Language::of_session()).iter().any(|(action, ..)| action == what),
            "open" => apps::opening(id, what).is_some(),
            _ => true,
        };
        if !is_possible {
            return Err(format!("{id} cannot {verb} {what}").into());
        }
    }
    if words.len() == 3 && words[..2] == ["extension", "install"] {
        // The desktop is in another folder.
        let path = std::path::absolute(&words[2])?;
        path.metadata().map_err(|error| format!("{}: {error}", path.display()))?;
        return send(&[words[0].clone(), words[1].clone(), path.to_string_lossy().into_owned()]);
    }
    if words.len() == 3 && matches!(words[1].as_str(), "on" | "off" | "remove") && words[0] == "extension" {
        let all = extensions::installed(&Language::of_session());
        if all.iter().all(|one| one.id != words[2]) {
            return Err(format!("there is no extension {}", words[2]).into());
        }
    }
    send(words)
}

/// Whether a word opens something of the desktop. While the screen is locked that would only stand behind the lock.
fn shows_something(words: &[&str]) -> bool {
    matches!(
        words,
        ["menu" | "panel" | "messages" | "overview" | "settings" | "emoji" | "run" | "drives" | "shortcuts"]
            | ["clipboard"]
            | ["keyboard" | "tray" | "bar" | "languages" | "fix-typing" | "ai" | "extensions" | "things"]
            | ["settings", _]
            | ["card", _, _]
            | ["look", "take", _]
            | ["leave" | "theme", _]
            | ["extension", "install" | "damaged" | "files" | "on", ..]
    )
}

/// Prints the windows, which only the desktop knows: number, program and title.
fn windows() -> Result<(), Box<dyn std::error::Error>> {
    print!("{}", question(&["windows"])?);
    Ok(())
}

/// What the desktop answers to a word, behind which there can be more.
fn question(words: &[&str]) -> Result<String, Box<dyn std::error::Error>> {
    let place = socket().ok_or("there is no session")?;
    let place = place.with_file_name(format!("{ANSWER}{}", std::process::id()));
    // One that a process with the same number has left.
    _ = std::fs::remove_file(&place);
    let own = UnixDatagram::bind(&place)?;
    own.set_read_timeout(Some(std::time::Duration::from_secs(2)))?;
    let mut text = vec![0; 1 << 16];
    let mut words: Vec<String> = words.iter().map(|word| word.to_string()).collect();
    words.insert(1, place.to_string_lossy().into_owned());
    let length =
        send(&words).and_then(|()| own.recv(&mut text).map_err(|error| format!("no answer: {error}").into()));
    _ = std::fs::remove_file(&place);
    Ok(String::from_utf8_lossy(&text[..length?]).into_owned())
}

/// How the sockets that wait for an answer are called.
const ANSWER: &str = "undora-answer-";

/// Before the name of the screen on which something is wanted.
const ON_SCREEN: char = '\u{1}';

/// Tells the desktop that runs already.
fn send(words: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let socket = socket().ok_or("there is no session")?;
    let mut word = words.join("\0");
    // Our labwc tells the programs that a key starts on which screen the pointer is.
    if let Ok(screen) = std::env::var("UNDORA_SCREEN") {
        word += &format!("\0{ON_SCREEN}{screen}");
    }
    if word.len() > LONGEST {
        return Err("this is too much at once".into());
    }
    UnixDatagram::unbound()?
        .send_to(word.as_bytes(), socket)
        .map_err(|error| format!("no desktop answers: {error}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::ffi::OsStringExt;

    #[test]
    fn the_help_fits_into_a_terminal() {
        assert!(HELP.lines().all(|line| line.chars().count() <= 110));
        let is_told = |word: &str| HELP.split([' ', ',', '\n']).any(|told| told == word);
        for word in ["menu", "clipboard", "louder", "setting", "lock", "extension", "find", "version"] {
            assert!(is_told(word), "{word}");
        }
    }

    #[test]
    fn a_name_that_is_no_text_is_told_and_ends_nothing() {
        let words = |all: &[&[u8]]| texts(all.iter().map(|word| OsString::from_vec(word.to_vec())).collect());
        assert_eq!(words(&[b"menu", "ก".as_bytes()]).unwrap(), ["menu", "ก"]);
        let chosen =
            words(&[b"extension", b"files", b"org.a", b"count", b"/good", b"/lat\xe9n.txt"]).unwrap();
        assert_eq!(chosen, ["extension", "damaged", "org.a", "/lat\u{fffd}n.txt"]);
        assert!(words(&[b"wallpaper", b"/lat\xe9n.png"]).unwrap_err().contains("rename it"));
    }
}
