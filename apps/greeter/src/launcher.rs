//! What greetd starts. It gives the login screen a window manager with nothing else in it, starts the screen anew if that
//! breaks, and ends both when greetd begins the desktop: until this has gone, the desktop has no screen.

use std::fs::{self, DirBuilder};
use std::io;
use std::os::fd::OwnedFd;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread;
use std::time::{Duration, Instant};

use plumora_base::manager::{ALL, CANNOT_DRAW, Places};
use plumora_base::{complain, place_of, prefix, write_whole};
use plumora_look::settings::{READER, SCREENS_OFF, Settings, chosen_lines, spoken};
use rustix::process::{Pid, PidfdFlags, Signal, pidfd_open, pidfd_send_signal};
use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
use signal_hook::iterator::Signals;

use crate::aloud::{self, Bus};
use crate::system::{self, Keyboard};

/// The same program, as the screen itself.
pub const SHOW: &str = "show";
/// What whoever sets up the computer wants, with the same names as in the settings of a person.
const SETTINGS: &str = "/etc/plumora/greeter.toml";
/// Before the screen is started again.
const PAUSE: Duration = Duration::from_millis(500);
/// greetd waits five seconds for all of this to end.
const PATIENCE: Duration = Duration::from_secs(3);
/// One that never gets far must not keep the computer busy.
const MOST: usize = 5;
const WITHIN: Duration = Duration::from_secs(60);

enum Event {
    /// Somebody wants all of it to end.
    Asked,
    Manager(ExitStatus),
    Screen(ExitStatus),
}

/// A program that runs, which this keeps apart from any other one that gets its number later.
struct Running(OwnedFd);

impl Running {
    /// `tell` hears how it ends.
    fn new(mut child: Child, events: &Sender<Event>, tell: fn(ExitStatus) -> Event) -> io::Result<Self> {
        let file = pidfd_open(Pid::from_child(&child), PidfdFlags::empty())?;
        let events = events.clone();
        thread::spawn(move || {
            if let Ok(ended) = child.wait() {
                let _ = events.send(tell(ended));
            }
        });
        Ok(Self(file))
    }

    fn end(&self, signal: Signal) {
        // It has ended already if this does not work.
        let _ = pidfd_send_signal(&self.0, signal);
    }
}

pub fn run() -> Result<(), String> {
    let (events, heard) = channel();
    let mut signals =
        Signals::new([SIGTERM, SIGINT, SIGHUP]).map_err(|error| format!("cannot hear signals: {error}"))?;
    let asks = events.clone();
    thread::spawn(move || signals.forever().all(|_| asks.send(Event::Asked).is_ok()));

    let folder = Folder::new().map_err(|error| format!("there is no place for its files: {error}"))?;
    let settings = Settings::load(Path::new(SETTINGS));
    let settings = settings.map_err(|error| complain!("plumora-greeter: {SETTINGS} does not count: {error}"));
    let settings = settings.unwrap_or_default();
    let mut surroundings = surroundings(&settings, &folder.0);
    let bus = if settings.get(&READER) { Bus::find(&surroundings, &folder.0) } else { None };
    surroundings.extend(bus.as_ref().map(Bus::place));
    let config = folder.0.join("luminus.conf");
    let lines = lines(&settings, system::keyboard().as_ref());
    write_whole(&config, lines.as_bytes()).map_err(|error| format!("{}: {error}", config.display()))?;
    if let Err(error) = give_settings(Path::new(SETTINGS), &folder.0) {
        complain!("plumora-greeter: {SETTINGS} does not count for the screen: {error}");
    }

    let (manager, places) = start_manager(&config, &surroundings, &events)?;
    let reader = bus.as_ref().map(|_| aloud::begin(&places, &surroundings));
    let done = keep_screen(&places, &surroundings, &events, &heard);
    if let Some(reader) = reader {
        reader.end();
    }
    if !matches!(done, Err(Over::Manager(_))) {
        manager.end(Signal::TERM);
        if !has_ended(&heard) {
            manager.end(Signal::KILL);
        }
    }
    done.or_else(|over| match over {
        Over::Asked => Ok(()),
        Over::Manager(ended) => Err(format!("the window manager has ended: {ended}")),
        Over::Screen => Err("the login screen ends again and again".to_string()),
        Over::NoScreen(error) => Err(format!("cannot start the login screen: {error}")),
    })
}

/// Why it ends without a desktop.
enum Over {
    Asked,
    Manager(ExitStatus),
    Screen,
    NoScreen(io::Error),
}

/// Until greetd has a desktop to begin. The screen ends well then.
fn keep_screen(
    places: &Places,
    surroundings: &[(String, String)],
    events: &Sender<Event>,
    heard: &Receiver<Event>,
) -> Result<(), Over> {
    let mut starts: Vec<Instant> = Vec::new();
    loop {
        starts.retain(|start| start.elapsed() < WITHIN);
        if starts.len() >= MOST {
            return Err(Over::Screen);
        }
        starts.push(Instant::now());
        let begun = std::env::current_exe().and_then(|own| {
            let mut command = Command::new(own);
            command.arg(SHOW).envs(surroundings.iter().cloned()).env("WAYLAND_DISPLAY", &places.wayland);
            Running::new(command.stdin(Stdio::null()).spawn()?, events, Event::Screen)
        });
        let screen = begun.map_err(Over::NoScreen)?;
        // This lives as long as both of them.
        match heard.recv() {
            Ok(Event::Screen(ended)) if ended.success() => return Ok(()),
            Ok(Event::Screen(ended)) => {
                complain!("plumora-greeter: the login screen has ended: {ended}");
                match heard.recv_timeout(PAUSE) {
                    Ok(Event::Manager(ended)) => return Err(Over::Manager(ended)),
                    Ok(Event::Asked) => return Err(Over::Asked),
                    Ok(Event::Screen(_)) | Err(_) => {}
                }
            }
            Ok(Event::Manager(ended)) => {
                screen.end(Signal::TERM);
                return Err(Over::Manager(ended));
            }
            Ok(Event::Asked) | Err(_) => {
                screen.end(Signal::TERM);
                return Err(Over::Asked);
            }
        }
    }
}

/// Waits for the window manager.
fn has_ended(heard: &Receiver<Event>) -> bool {
    let end = Instant::now() + PATIENCE;
    loop {
        match heard.recv_timeout(end.saturating_duration_since(Instant::now())) {
            Ok(Event::Manager(_)) => return true,
            Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => return false,
            Ok(_) => {}
        }
    }
}

/// Starts it and waits until the screen may come to it.
fn start_manager(
    config: &Path,
    surroundings: &[(String, String)],
    events: &Sender<Event>,
) -> Result<(Running, Places), String> {
    let mut how = String::new();
    for name in ALL {
        let program = place_of(name);
        let said = |error: io::Error| format!("cannot start {}: {error}", program.display());
        let mut command = Command::new(&program);
        command.args(["--ready", "1", "--config"]).arg(config).envs(surroundings.iter().cloned());
        // Nobody but the screen has something to say to greetd.
        command.env_remove("GREETD_SOCK").stdin(Stdio::null()).stdout(Stdio::piped());
        let mut child = command.spawn().map_err(said)?;
        let output = child.stdout.take().expect("it was asked for");
        if let Some(places) = Places::read(output) {
            return Ok((Running::new(child, events, Event::Manager).map_err(said)?, places));
        }
        // One that cannot draw ends by itself, and any other one is of no use.
        let _ = child.kill();
        let ended = child.wait().map_err(said)?;
        how = ended.to_string();
        if ended.code() != Some(CANNOT_DRAW) {
            break;
        }
    }
    Err(format!("the window manager did not start: {how}"))
}

/// What its programs have to know.
fn surroundings(settings: &Settings, folder: &Path) -> Vec<(String, String)> {
    let mut all = system::language();
    all.extend(spoken(settings).into_iter().map(|(name, value)| (name.to_string(), value)));
    let quirks = prefix().join("lib/plumora/libinput");
    let paths = [("XDG_CONFIG_HOME", folder.join("config")), ("LIBINPUT_QUIRKS_DIR", quirks)];
    let is_there = |(name, path): &(&str, PathBuf)| *name == "XDG_CONFIG_HOME" || path.is_dir();
    all.extend(
        paths.into_iter().filter(is_there).map(|(name, path)| (name.to_string(), path.to_string_lossy().into_owned())),
    );
    if let Some(runtime) = folder.parent() {
        all.push(("XDG_RUNTIME_DIR".to_string(), runtime.to_string_lossy().into_owned()));
    }
    all
}

/// The settings of the window manager: one program that covers every screen, and no key that opens anything else.
fn lines(settings: &Settings, keyboard: Option<&Keyboard>) -> String {
    let mut text = String::from(
        "# Written by plumora-greeter. A change in here does not stay.\n\
         usual keys = no\n\
         session = no\n\
         sharing = no\n\
         key super+space locked = layout next\n\
         key super+shift+space locked = layout previous\n\
         key brightness-up repeat locked = brightness up\n\
         key brightness-down repeat locked = brightness down\n",
    );
    // Orca does not start without a place for programs of X11.
    text += if settings.get(&READER) { "x11 = needed\n" } else { "x11 = no\n" };
    let minutes = settings.get(&SCREENS_OFF);
    if minutes > 0 {
        text += &format!("away {minutes} minutes = screens off\n");
    }
    if let Some(Keyboard { layout, variant, options }) = keyboard {
        text += &format!("keyboard layout = {layout}\nkeyboard variant = {variant}\nkeyboard options = {options}\n");
    }
    // The last one counts.
    text + &chosen_lines(settings)
}

/// Lays them where the screen looks for the settings of a person.
fn give_settings(from: &Path, folder: &Path) -> io::Result<()> {
    let place = folder.join("config/plumora/settings.toml");
    match fs::read(from) {
        Ok(text) => write_whole(&place, &text),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

/// Where its files lie as long as it runs.
struct Folder(PathBuf);

impl Folder {
    /// In that of whoever is logged in. Not every system makes one for the login screen, and then it makes its own.
    fn new() -> io::Result<Self> {
        let named = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from);
        let around = match named.filter(|folder| folder.is_absolute() && folder.is_dir()) {
            Some(folder) => folder,
            None => own_folder(&std::env::temp_dir())?,
        };
        let folder = around.join("plumora-greeter");
        fs::create_dir_all(&folder)?;
        Ok(Self(folder))
    }
}

/// Nobody else can have made it before, and nobody else gets in.
fn own_folder(around: &Path) -> io::Result<PathBuf> {
    let mut last = io::ErrorKind::AlreadyExists.into();
    for number in 0..100 {
        let folder = around.join(format!("plumora-login-{}-{number}", std::process::id()));
        match DirBuilder::new().mode(0o700).create(&folder) {
            Ok(()) => return Ok(folder),
            Err(error) => last = error,
        }
    }
    Err(last)
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
        let is_own =
            |around: &&Path| around.file_name().is_some_and(|it| it.to_string_lossy().starts_with("plumora-login-"));
        if let Some(around) = self.0.parent().filter(is_own) {
            let _ = fs::remove_dir_all(around);
        }
    }
}

#[cfg(test)]
mod tests {
    use plumora_look::settings::Settings;

    use super::{Keyboard, lines};

    #[test]
    fn no_key_opens_anything_and_the_keyboard_is_that_of_the_computer() {
        let keyboard = Keyboard { layout: "us,th".into(), variant: ",".into(), options: String::new() };
        let usual = lines(&Settings::default(), Some(&keyboard));
        assert!(usual.contains("\nusual keys = no\n") && usual.contains("\nx11 = no\n"));
        assert!(usual.contains("\nkeyboard layout = us,th\nkeyboard variant = ,\n"));
        assert!(!usual.contains("run ") && !usual.contains("ask "), "{usual}");
        assert!(!lines(&Settings::default(), None).contains("keyboard layout"));

        let chosen = Settings::read("[keyboard]\nlayouts = [\"de\"]\n[power]\nscreens_off = 0\n[mouse]\nspeed = 20\n");
        let text = lines(&chosen, Some(&keyboard));
        assert!(text.rfind("keyboard layout = de") > text.rfind("keyboard layout = us,th"), "{text}");
        assert!(
            text.contains("\nx11 = no\n")
                && lines(&Settings::read("[access]\nreader = true\n"), None).contains("\nx11 = needed\n")
        );
        assert!(text.contains("\nmouse speed = 20\n") && !text.contains("screens off"));
    }
}
