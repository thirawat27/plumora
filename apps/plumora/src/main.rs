//! `plumora`, for the terminal, for scripts and for keys.

mod accounts;
mod alarms;
mod busy;
mod calendar;
mod clean;
mod clips;
mod crashes;
mod daemon;
mod events;
mod failure;
mod leave;
mod looks;
mod moving;
mod notices;
mod programs;
mod record;
mod screens;
mod sets;
mod setting;
mod shots;
mod timers;
mod trace;
mod why;

use std::io::{self, Write};
use std::os::unix::process::CommandExt;
use std::process::{Command, ExitCode};

use plumora_base::complain;
use plumora_link::{AccountAct, Act, AlarmAct, ClipAct, CrashAct, MusicAct, SoundAct, TimerAct};
use plumora_settings::{AWAKE, READER, TABLET};

use failure::Failure;

const HELP: &str = "\
plumora <command>

  setting                  shows all settings
  setting <name>           shows this one
  setting <name> <value>   changes it, and the desktop follows at once. `usual` sets it back
  settings [page]          opens the settings, at this page
  welcome                  asks again what it asked at the first login: language, keyboard, network and look
  program <name>           starts a program: the name of its .desktop file, or a word such as `browser`
  startup                  shows the programs that start with the login
  startup run              starts them, which the session does by itself
  notice <title> [text]    shows a notification
  notices                  shows those that nobody has closed yet, the newest first
  notices clear            closes them all
  clips                    shows what has been copied, the newest first
  clips <number>           takes that one again, to paste it
  clips clear              forgets it all
  files [folder...]        opens the folders, each in a tab. `--select <file>` shows it in its folder
  tasks                    opens the task manager: what runs, how much it needs, and a way to end it
  shot                     takes a picture of the screen: choose a part, draw on it, then save or copy it
  shot <screen|window>     takes one of the whole screen or of the window that is used, at once
  shot ... --copy          only puts it on the clipboard. `--save <file>` only makes this file
  shot ... --after 5       waits so many seconds first. `--pointer` shows the pointer in it
  record                   makes a video of a screen or a window that you choose. The same again ends it
  record <screen|window>   makes one of the whole screen or of the window that is used, at once
  record ... --microphone  with the microphone. `--silent` is without sound. `--save <file>` only makes this file
  record ... --fps 60 --quality 90 --size 50 --kind webm --after 3
                           only for this one. Without them it is as the settings say
  record stop              ends it
  screens                  shows the screens: size, rate, scale, place, and which are on
  screens <name>           shows this one, with all sizes that it has
  screens <name> size <size>      such as 1920x1080 or 1920x1080@60, or `best`
  screens <name> scale <number>   how large everything is, from 1 to 4, such as 1.5
  screens <name> turn <way>       left, right, upside-down or usual
  screens <name> place <side> <other>   left-of, right-of, above or below the other one
  screens <name> <on|off>  uses it or not. The last one stays on
  draw                     draws on the screen while everything goes on. The same again ends it
  color                    copies the color of a point on the screen that you choose
  busy                     lists the programs that run, and what each of them needs now
  busy all                 what the programs have needed since the login: processor, most memory and disk
  busy login               how long the programs of the login took until their window was there
  busy sensors             temperatures, fans and watts, as far as the computer tells them
  why                      says what is wrong: a slow computer, no internet, no sound, or a battery that empties fast
  why <what>               looks only for this one: slow, network, sound or battery
  crashes                  shows the programs that have ended by themselves, the newest first
  crashes <number>         shows all that is known of this one, to copy it into a report
  crashes forget <number>  takes this one out of the list. `crashes clear` forgets them all
  clean                    shows what is old in the trash, the downloads and what programs keep
  clean now                takes it away. Downloads go into the trash
  timer <time> [name]      tells you after this time: `10 min`, or `1:30` for minutes and seconds
  timer stop <number>      ends this one before
  timers                   shows those that run, the next one first
  timers clear             ends them all
  alarm <time> [name]      rings the next time that it is so late, such as `7:30`
  alarm <time> <day>... [name]    rings on these days: mon, tue, wed, thu, fri, sat, sun
  alarm later, alarm stop  does this with the alarm that rings
  alarm forget <number>    takes this one out of the list
  alarms                   shows all of them
  calendar                 shows the next events
  calendar open <file>     puts the events of an .ics file into the calendar
  calendar accounts        shows the calendars on servers, and how it goes with them
  calendar add <email>     adds those of this account. The password is read from the input, or a window asks for it
  calendar add <address> <name>
                           adds those of a server with CalDAV that is not found by an email address
  calendar remove <number> takes the calendars of this account away from here. On the server they stay
  calendar sync            looks at once whether a server has something new
  send <file>...           shows a code with which a phone in the same network gets these files. Not encrypted
  receive                  the same the other way round: files of the phone come into the folder for downloads
  shortcut [file]          makes a shortcut on the desktop, or changes this one
  page ask <title> [text]  asks yes or no in a window, and ends with 0 or 1. For scripts
  page tell <title> [text]     only tells it
  page write <title> [text]    asks for a line, and writes it. `page secret` does not show it
  page choose <title> [one]... asks which of these, or of the lines that it reads, and writes it
  page wait <title>        shows how far a script is, which writes a number up to 100 or what it does now
  look save <file>         writes how the desktop looks into one file, with the wallpaper
  look open <file>         makes the desktop look like that
  move save <file>         writes all that you have chosen into one file, for another computer. No password is in it
  move show <file>         shows what such a file would change here
  move open <file>         changes it. `--commands` also takes the keys that run a command
  move back                makes it as it was before
  sets                     shows the sets of programs that are opened together
  sets open <name>         opens all programs of this one
  sets keep <name> <program>...   makes one, or changes it
  sets choose              shows all of them, to switch to one
  sets save <name>         keeps how it is now: programs, workspaces, wallpaper and do not disturb
  sets switch <name>       closes what does not belong to it, and brings all that back
  sets forget <name>       forgets it. The programs stay
  reopen                   opens the window again that was closed last, where it was
  overview                 shows all windows and workspaces at once, and no longer the next time
  shelf                    opens the shelf for files, pictures and texts on their way, or closes it
  panel                    opens the control panel, or closes it
  play                     goes on with the music or the film, or stops it for a while
  pause                    stops it for a while
  microphone               turns all microphones off, or on again
  microphone <on|off>      only does this one of both, for a key that you hold to talk
  airplane [on|off]        turns all radios off, or on again as they were before
  awake [on|off]           does not lock, darken or sleep by itself while nobody is there, or does it again
  reader [on|off]          reads the screen aloud, or stops that
  keyboard [on|off]        opens the keyboard on the screen, or closes it
  tablet <on|off|auto>     larger buttons, and a keyboard that comes by itself. `auto` is so without a real one
  next, back               goes to what is played after it, or before it
  check                    looks for mistakes in the file with the settings
  leave                    asks how you want to leave: log out, shut down and so on
  leave <how>              begins with it at once: lock, log-out, off, restart, sleep or hibernate
  leave sleep --on-battery     sleeps only when the battery is used, for when nobody is there
  leave sleep --plugged-in     the same for when it is not
  lock                     locks the screens until you have shown who you are
  restart                  starts the desktop anew. Your windows stay as they are
  events                   says what changes, as long as it runs
  trace [seconds]          looks whether the desktop draws in time, and what takes the longest

  --json      in front of a command: shows it for a program. `events` always does
  --help      shows this
  --version   shows the version";

fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let (code, why) = match run(&words) {
        Ok(()) | Err(Failure::Unheard) => return ExitCode::SUCCESS,
        Err(Failure::Failed(why)) => (1, why),
        Err(Failure::Asked(why)) => (2, why),
    };
    complain!("plumora: {why}");
    ExitCode::from(code)
}

/// Becomes the program with the window, so that its word about a wrong page is the word of the command.
fn window(name: &str, words: &[&str]) -> Result<(), Failure> {
    let program = plumora_base::place_of(name);
    let error = Command::new(&program).args(words).exec();
    Err(Failure::Failed(format!("cannot start {}: {error}", program.display())))
}

fn run(words: &[&str]) -> Result<(), Failure> {
    let (json, words) = match words {
        ["--json", rest @ ..] => (true, rest),
        _ => (false, words),
    };
    let mut out = io::stdout().lock();
    match words {
        [] | ["--help" | "-h" | "help"] => writeln!(out, "{HELP}")?,
        ["--version"] => writeln!(out, "plumora {}", env!("CARGO_PKG_VERSION"))?,
        ["setting"] => setting::all(&mut out, json)?,
        ["setting", name] => setting::one(&mut out, name, json)?,
        ["setting", name, value] => setting::change(name, value)?,
        ["settings"] => window("plumora-settings", &[])?,
        ["settings", page] => window("plumora-settings", &[page])?,
        ["welcome"] => window("plumora-settings", &["--welcome"])?,
        ["files", rest @ ..] => window("plumora-files", rest)?,
        ["tasks"] => window("plumora-tasks", &[])?,
        ["send", files @ ..] => window("plumora-send", &[&["give"], files].concat())?,
        ["shortcut", file @ ..] if file.len() < 2 => window("plumora-shortcut", file)?,
        ["receive"] => window("plumora-send", &["take"])?,
        ["page", rest @ ..] => window("plumora-page", rest)?,
        ["shot", how @ ..] => shots::take(&mut out, how)?,
        ["record", how @ ..] => record::take(&mut out, how)?,
        ["screens"] => screens::list(&mut out, json)?,
        ["screens", name] => screens::one(&mut out, name, json)?,
        ["screens", name, how @ ..] => screens::change(&mut out, name, how)?,
        ["draw"] => shots::draw()?,
        ["color"] => shots::color(&mut out)?,
        ["busy"] => busy::list(&mut out, json)?,
        ["busy", "all"] => busy::sums(&mut out, json)?,
        ["busy", "login"] => busy::login(&mut out, json)?,
        ["busy", "sensors"] => busy::sensors(&mut out, json)?,
        ["why"] => why::show(&mut out, None, json)?,
        ["why", about] => why::show(&mut out, Some(about), json)?,
        ["program", name] => programs::start(name)?,
        ["startup"] => programs::startup_list(&mut out, json)?,
        ["startup", "run"] => programs::startup_run(),
        ["notice", title] => notices::show(title, "")?,
        ["notice", title, text] => notices::show(title, text)?,
        ["notices"] => notices::list(&mut out, json)?,
        ["notices", "clear"] => notices::clear()?,
        ["clips"] => clips::list(&mut out, json)?,
        ["clips", "clear"] => clips::act(ClipAct::ForgetAll)?,
        ["clips", number] => clips::take(number)?,
        ["crashes"] => crashes::list(&mut out, json)?,
        ["crashes", "clear"] => daemon::act(Act::Crash(CrashAct::ForgetAll))?,
        ["crashes", "forget", number] => crashes::forget(number)?,
        ["crashes", number] => crashes::one(&mut out, number)?,
        ["clean"] => clean::list(&mut out, json)?,
        ["clean", "now"] => clean::now(&mut out)?,
        ["timer", "stop", number] => timers::stop(number)?,
        ["timer", long] => timers::begin(long, None)?,
        ["timer", long, name] => timers::begin(long, Some(name))?,
        ["timers"] => timers::list(&mut out, json)?,
        ["timers", "clear"] => timers::act(TimerAct::StopAll)?,
        ["alarm", "later"] => daemon::act(Act::Alarm(AlarmAct::Later))?,
        ["alarm", "stop"] => daemon::act(Act::Alarm(AlarmAct::Stop))?,
        ["alarm", "forget", number] => alarms::forget(number)?,
        ["alarm", time, words @ ..] => alarms::add(time, words)?,
        ["alarms"] => alarms::list(&mut out, json)?,
        ["calendar"] => calendar::list(&mut out, json)?,
        ["calendar", "open", file] => calendar::open(file)?,
        ["calendar", "accounts"] => accounts::list(&mut out, json)?,
        ["calendar", "add", email] => accounts::add("", email)?,
        ["calendar", "add", address, name] => accounts::add(address, name)?,
        ["calendar", "remove", number] => accounts::remove(number)?,
        ["calendar", "sync"] => accounts::act(AccountAct::Now)?,
        ["reopen"] => daemon::act(Act::Reopen)?,
        ["overview"] => daemon::act(Act::Overview)?,
        ["shelf"] => daemon::act(Act::Shelf)?,
        ["panel"] => daemon::act(Act::Panel)?,
        ["play"] => daemon::act(Act::Music(MusicAct::Play))?,
        ["pause"] => daemon::act(Act::Music(MusicAct::Pause))?,
        ["airplane"] => daemon::act(Act::Airplane(None))?,
        ["airplane", "on"] => daemon::act(Act::Airplane(Some(true)))?,
        ["airplane", "off"] => daemon::act(Act::Airplane(Some(false)))?,
        ["microphone"] => daemon::act(Act::Sound(SoundAct::Hear(None)))?,
        ["microphone", "on"] => daemon::act(Act::Sound(SoundAct::Hear(Some(true))))?,
        ["microphone", "off"] => daemon::act(Act::Sound(SoundAct::Hear(Some(false))))?,
        ["reader"] => setting::turn(&READER)?,
        ["reader", is @ ("on" | "off")] => setting::change(READER.name, is)?,
        ["awake"] => setting::turn(&AWAKE)?,
        ["awake", is @ ("on" | "off")] => setting::change(AWAKE.name, is)?,
        ["keyboard"] => daemon::act(Act::Keypad(None))?,
        ["keyboard", is @ ("on" | "off")] => daemon::act(Act::Keypad(Some(*is == "on")))?,
        ["tablet", is @ ("on" | "off" | "auto")] => setting::change(TABLET.name, is)?,
        ["next"] => daemon::act(Act::Music(MusicAct::Next))?,
        ["back"] => daemon::act(Act::Music(MusicAct::Back))?,
        ["look", "save", file] => looks::save(file)?,
        ["look", "open", file] => looks::open(file)?,
        ["move", "save", file] => moving::save(file)?,
        ["move", "show", file] => moving::show(&mut out, file, json)?,
        ["move", "open", file] => moving::open(&mut out, file, false)?,
        ["move", "open", file, "--commands"] => moving::open(&mut out, file, true)?,
        ["move", "back"] => moving::back()?,
        ["sets"] => sets::list(&mut out, json)?,
        ["sets", "open", name] => sets::open(name)?,
        ["sets", "choose"] => sets::choose()?,
        ["sets", "switch", name] => sets::switch(name)?,
        ["sets", "save", name] => sets::save(name)?,
        ["sets", "keep", name, programs @ ..] => sets::keep(name, programs)?,
        ["sets", "forget", name] => sets::forget(name)?,
        ["check"] => setting::check(&mut out)?,
        ["leave"] => leave::begin(None)?,
        ["leave", "sleep", "--on-battery"] => leave::sleep_alone(true)?,
        ["leave", "sleep", "--plugged-in"] => leave::sleep_alone(false)?,
        ["leave", how] => leave::begin(Some(how))?,
        ["lock"] => leave::lock(false)?,
        // For when nobody was there. Whoever comes back soon may need no password.
        ["lock", "--away"] => leave::lock(true)?,
        ["restart"] => leave::restart()?,
        ["events"] => events::show(&mut out)?,
        ["trace"] => trace::show(&mut out, trace::USUAL, json)?,
        ["trace", seconds] => trace::show(&mut out, seconds, json)?,
        [word, ..] => {
            return Err(Failure::Asked(format!("cannot do `{word}` like that: `plumora --help` shows what it can do")));
        }
    }
    Ok(())
}
