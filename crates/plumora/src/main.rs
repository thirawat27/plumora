//! The desktop of Undora OS: wallpaper, task bar, start menu and quick settings.
//!
//! Alovira draws everything. The windows of Alovira itself cannot stand at an edge of the
//! screen, so this program opens the surfaces and lets Alovira paint into them.
#![cfg(target_os = "linux")]

mod agenda;
mod apps;
mod awake;
mod bars;
mod bus;
mod commands;
mod dates;
mod desk;
mod door;
mod drives;
mod files;
mod find;
mod habits;
mod keys;
mod launchers;
mod letters;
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
mod recent;
mod resources;
mod setting;
mod shell;
mod style;
mod system;
mod themes;
mod units;
mod unpack;
mod wayland;
mod words;
mod worker;

use crate::words::Language;
use std::os::unix::net::UnixDatagram;
use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    // `plumora menu` opens or closes the start menu of the desktop that runs already;
    // labwc starts it for the Windows key.
    let words: Vec<String> = std::env::args().skip(1).collect();
    let result = match words.first().map(String::as_str) {
        None => {
            system::restore_screens();
            wayland::run(shell::Shell::new())
        }
        Some("login") => {
            system::restore_screens();
            login::run()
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
                | "shortcuts"
                | "keyboard"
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
    );
    if !known {
        return Err(
            "it can be: menu, panel, messages, overview, rebirth, settings [<page>], switch <setting>, tiling, languages, fix-typing, louder, quieter, mute, \
                    brighter, darker, keys-brighter, keys-darker, keys-light, touchpad [on | off], turning, play, pause, next, previous, emoji, shortcuts, keyboard, tray, run, drives, usual, read-again, lock-look <folder>, \
                    card <picture> <text>, wallpaper <picture> [<screen>], theme <archive>, look save | take <file>, start <program> [<action>], fast <program>, \
                    open <program> <file>, volume | brightness <percent>, \
                    arrange none | halves | main | row | one, dark on | off, timer <seconds>, leave log-out | restart | shut-down, \
                    window show | hide | close | maximize | fullscreen | restore <number>, workspace <number>, program <kind>, setting [<name> <value>], \
                    apps, actions <program>, windows, find <name>, ai"
                .into(),
        );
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
    send(words)
}

/// Prints the windows, which only the desktop knows: number, program and title.
fn windows() -> Result<(), Box<dyn std::error::Error>> {
    let place = socket().ok_or("there is no session")?;
    let place = place.with_file_name(format!("{ANSWER}{}", std::process::id()));
    let own = UnixDatagram::bind(&place)?;
    own.set_read_timeout(Some(std::time::Duration::from_secs(2)))?;
    let mut text = vec![0; 1 << 16];
    let length = send(&["windows".to_string(), place.to_string_lossy().into_owned()])
        .and_then(|()| own.recv(&mut text).map_err(|error| format!("no answer: {error}").into()));
    _ = std::fs::remove_file(&place);
    print!("{}", String::from_utf8_lossy(&text[..length?]));
    Ok(())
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
    UnixDatagram::unbound()?
        .send_to(word.as_bytes(), socket)
        .map_err(|error| format!("no desktop answers: {error}"))?;
    Ok(())
}
