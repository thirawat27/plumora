//! The lock on the screens. It is the only part that can open them, in `open`, and it waits for nothing: whatever
//! asks another program does that elsewhere. See `docs/superpowers/specs/2026-12-28-lock-screen-design.md`.

use super::repeat::{Held, Rhythm};
use super::wake::Wake;
use super::{Kind, can_be_read, flush, way_out};
use crate::keys::{Accents, Keys};
use crate::lock::guard;
use crate::lock::secret::Secret;
use crate::lock::talk::{Failure, Talk};
use crate::lock::voice::{self, Voice};
use crate::shell::{self, Deed, Locked, Shell};
use crate::words::{Language, Word};
use alovira::prelude::*;
use alovira::wgpu::{Gpu, wgpu};
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::time::{ClockId, clock_gettime};
use std::error::Error;
use std::io::{Read, Write};
use std::os::fd::OwnedFd;
use std::os::unix::net::{UnixDatagram, UnixStream};
use std::time::{Duration, Instant};
use wayland_client::globals::registry_queue_init;
use wayland_client::protocol::{
    wl_compositor, wl_keyboard, wl_output, wl_pointer, wl_seat, wl_shm, wl_subcompositor, wl_touch,
};
use wayland_client::{Connection, EventQueue, Proxy};
use wayland_protocols::ext::session_lock::v1::client::{
    ext_session_lock_manager_v1::ExtSessionLockManagerV1, ext_session_lock_v1::ExtSessionLockV1,
};
use wayland_protocols::wp::cursor_shape::v1::client::{
    wp_cursor_shape_device_v1::{Shape, WpCursorShapeDeviceV1},
    wp_cursor_shape_manager_v1::WpCursorShapeManagerV1,
};
use wayland_protocols::xdg::xdg_output::zv1::client::zxdg_output_manager_v1::ZxdgOutputManagerV1;
use wayland_protocols_wlr::output_power_management::v1::client::zwlr_output_power_manager_v1::ZwlrOutputPowerManagerV1;

mod hands;
mod light;
mod rough;
mod saver;
mod screens;

use saver::Saver;
use screens::Screen;

/// After "locked" the compositor can still show the desktop for a moment. A screen that has not shown our picture
/// after this time may be off, which the compositor is asked then.
const MOMENT: Duration = Duration::from_millis(400);
/// One that is on and shows nothing for so long after that belongs to a session that is not in front.
const LATEST: Duration = Duration::from_secs(2);
/// A password that nobody goes on with goes away.
const FORGOTTEN: Duration = Duration::from_secs(30);
/// The programs that know how it should look have so much time.
const LOOKS: Duration = Duration::from_millis(1500);
/// If one turn of the loop takes so many seconds, it hangs, and the guard starts another lock.
const HANGS: u32 = 20;
/// A module that ends at once is not asked again with every step of the pointer.
const PAUSE: Duration = Duration::from_secs(3);

struct Lock {
    connection: Connection,
    compositor: wl_compositor::WlCompositor,
    parts: Option<wl_subcompositor::WlSubcompositor>,
    memory: wl_shm::WlShm,
    /// For where the screens stand beside each other.
    places: Option<ZxdgOutputManagerV1>,
    lock: ExtSessionLockV1,
    /// When this began, in seconds since 1970: what came later was missed.
    began: u64,
    /// Since when the compositor says that it is locked.
    locked: Option<Instant>,
    /// The compositor does not want this lock, or not any more.
    is_refused: bool,
    /// Whether the guard knows that nothing can be seen.
    is_told: bool,
    dark: light::Question,
    screens: Vec<Screen>,
    /// The screen with the card.
    used: Option<u32>,
    power: Option<ZwlrOutputPowerManagerV1>,
    /// When somebody has done something last.
    seen: Option<Instant>,

    /// Without it only the rough picture is there: at the start, and if the usual one does not work.
    shell: Option<Shell>,
    is_rough: bool,
    /// How much larger everything is than usual.
    factor: f32,
    instance: Option<wgpu::Instance>,
    gpu: Option<Gpu>,
    usual: Option<(wgpu::SurfaceConfiguration, Kind)>,

    /// Only for those who use a screen reader.
    voice: Option<Voice>,
    talk: Talk,
    secret: Secret,
    typed: Option<Instant>,
    /// When a conversation was begun last because somebody is there.
    woken: Option<Instant>,
    /// Whether everybody may open it: the account has no password.
    is_free: bool,
    /// Whether it opens without a password now.
    is_given: bool,
    saver: Option<Saver>,
    told: Told,

    pointer: Option<wl_pointer::WlPointer>,
    pointers: Option<WpCursorShapeManagerV1>,
    pointer_look: Option<WpCursorShapeDeviceV1>,
    pointer_now: (u32, Option<Shape>),
    pointed: Option<(u32, Vec2)>,
    /// Whether the button went down on the card, and not on the keyboard.
    pressed: bool,
    touch: Option<wl_touch::WlTouch>,
    touched: Option<(u32, i32, Vec2)>,
    keyboard: Option<wl_keyboard::WlKeyboard>,
    keys: Option<Keys>,
    /// The same for the keyboard on the screen, which has its own Shift.
    board_keys: Option<Keys>,
    accents: Option<Accents>,
    /// The modifiers and the layout of the compositor, and the layout that was chosen here.
    held: [u32; 4],
    layout: Option<u32>,
    again: Option<Held>,
    rhythm: Rhythm,

    ear: Option<UnixDatagram>,
    players: Option<UnixStream>,
    /// When the desktop is asked for messages, and the bus for what plays.
    news: Option<Instant>,
    music: Option<Instant>,
}

/// The whole life of a lock screen. Its link leads to the guard, which starts another one if this ends in any way
/// but `open`.
pub fn run(words: &[String], link: OwnedFd) -> Result<(), Box<dyn Error>> {
    let has = |name: &str| words.iter().any(|word| word == name);
    let mut link = Link { stream: Some(UnixStream::from(link)), again: Instant::now() };
    watch(HANGS);
    let connection = Connection::connect_to_env()?;
    let (globals, mut queue) = registry_queue_init::<Lock>(&connection)?;
    let handle = queue.handle();
    let manager: ExtSessionLockManagerV1 = match globals.bind(&handle, 1..=1, ()) {
        Ok(manager) => manager,
        Err(error) => {
            link.say(guard::IMPOSSIBLE);
            return Err(format!("the compositor cannot lock: {error}").into());
        }
    };
    let mut lock = Lock {
        connection: connection.clone(),
        compositor: globals.bind(&handle, 4..=6, ())?,
        parts: globals.bind(&handle, 1..=1, ()).ok(),
        memory: globals.bind(&handle, 1..=1, ())?,
        places: globals.bind(&handle, 2..=3, ()).ok(),
        lock: manager.lock(&handle, ()),
        began: crate::notices::now(),
        locked: None,
        is_refused: false,
        is_told: false,
        dark: light::Question::default(),
        screens: Vec::new(),
        used: None,
        power: globals.bind(&handle, 1..=1, ()).ok(),
        seen: None,
        shell: None,
        is_rough: has("--plain"),
        factor: 1.0,
        instance: None,
        gpu: None,
        usual: None,
        // The simple one asks nobody.
        voice: (has("--plain") && crate::reader::is_wanted())
            .then(|| Voice::new(Language::of_session().say(Word::LockPage).to_string())),
        talk: Talk::new()?,
        secret: Secret::new()?,
        typed: None,
        woken: None,
        is_free: has("--free"),
        is_given: false,
        saver: None,
        told: Told::default(),
        pointer: None,
        pointers: globals.bind(&handle, 1..=1, ()).ok(),
        pointer_look: None,
        pointer_now: (0, None),
        pointed: None,
        pressed: false,
        touch: None,
        touched: None,
        keyboard: None,
        keys: None,
        board_keys: None,
        accents: Accents::of_session(),
        held: [0; 4],
        layout: None,
        again: None,
        rhythm: Rhythm::default(),
        ear: None,
        players: None,
        news: None,
        music: None,
    };
    // It says by itself which devices it has.
    let _seat: Option<wl_seat::WlSeat> = globals.bind(&handle, 1..=5, ()).ok();
    for global in globals.contents().clone_list() {
        if global.interface == wl_output::WlOutput::interface().name {
            lock.add_screen(globals.registry(), global.name, &handle);
        }
    }
    connection.flush()?;
    if has("--saver") && !lock.is_rough {
        lock.saver = Saver::begin(&crate::style::Style::read());
    }
    lock.live(&mut queue, &mut link)
}

/// Ends this process if nobody calls it again in so many seconds. Zero is for ever.
fn watch(seconds: u32) {
    unsafe extern "C" {
        fn alarm(seconds: std::ffi::c_uint) -> std::ffi::c_uint;
    }
    // SAFETY: it only takes a number. Nothing here hears the signal, so that it ends the process.
    unsafe { alarm(seconds) };
}

/// The way to the guard.
struct Link {
    stream: Option<UnixStream>,
    /// When a new guard may be started, if there is none.
    again: Instant,
}

impl Link {
    fn say(&mut self, word: u8) {
        if let Some(stream) = &mut self.stream {
            _ = stream.write_all(&[word]);
        }
    }

    /// The guard says nothing, so whatever comes is its end. Then another one is needed.
    fn keep(&mut self, has_ended: bool, now: Instant) {
        if has_ended
            && self.stream.as_mut().is_some_and(|stream| !matches!(stream.read(&mut [0; 16]), Ok(1..)))
        {
            self.stream = None;
        }
        if self.stream.is_none() && self.again <= now {
            self.again = now + Duration::from_secs(1);
            match guard::adopt() {
                Ok(stream) => self.stream = Some(stream),
                Err(error) => eprintln!("nobody guards the lock: {error}"),
            }
        }
    }
}

/// What has something to say after a wait: the link to the guard, the programs that know the look, and the players.
#[derive(Default)]
struct Heard {
    link: bool,
    looks: bool,
    players: bool,
}

fn has_news(file: &PollFd) -> bool {
    !file.revents().is_empty()
}

/// Asks how everything should look. The answer comes through this.
fn ask_looks() -> Option<UnixStream> {
    let (mut own, its) = UnixStream::pair().ok()?;
    own.set_nonblocking(true).ok()?;
    std::thread::spawn(move || own.write_all(&shell::looks()));
    its.set_nonblocking(true).ok()?;
    Some(its)
}

/// One byte comes with every change of what plays. Without a bus, or once it is gone, this ends.
fn hear_players() -> Option<UnixStream> {
    let (button, bell) = UnixStream::pair().ok()?;
    button.set_nonblocking(true).ok()?;
    bell.set_nonblocking(true).ok()?;
    std::thread::spawn(move || {
        // A bell that is full rings already.
        if let Err(error) = shell::hear_changes(&|| _ = (&button).write(&[1])) {
            eprintln!("nobody says what plays: {error}");
        }
    });
    Some(bell)
}

impl Lock {
    fn live(&mut self, queue: &mut EventQueue<Self>, link: &mut Link) -> Result<(), Box<dyn Error>> {
        let handle = queue.handle();
        let start = Instant::now();
        let wake =
            Wake::new().inspect_err(|error| eprintln!("the clock can be late after sleep: {error}")).ok();
        let mut looks = if self.is_rough { None } else { ask_looks() };
        let mut heard = Heard::default();
        loop {
            watch(HANGS);
            queue.dispatch_pending(self)?;
            let now = Instant::now();
            link.keep(heard.link, now);
            if self.is_refused {
                if self.locked.is_none() {
                    link.say(guard::TAKEN);
                }
                return Err("something else has locked the screen".into());
            }
            self.ask_dark(&handle, now);
            if !self.is_told && self.is_covered(now) {
                self.is_told = true;
                // Whoever hears it may switch the screens, and as long as we ask about them nobody else can.
                flush(&self.connection)?;
                link.say(guard::LOCKED);
                self.listen();
            }
            // Fonts and the graphics card take a while. First the screen is locked, and somebody knows it.
            let is_bare = self.is_told && self.shell.is_none() && !self.is_rough;
            if is_bare && (heard.looks || looks.is_none() || start + LOOKS <= now) {
                self.dress(looks.take(), now);
            }
            self.talk.step(now);
            self.repeat(now);
            self.hear(wake.as_ref(), heard.players, now);
            self.follow_saver(now);
            self.do_deeds(now);
            if self.may_open() {
                return self.open(queue, link);
            }
            self.tell_view(now);
            self.draw(&handle, now)?;
            let is_sent = flush(&self.connection)?;
            heard = Heard::default();
            let Some(reading) = queue.prepare_read() else { continue };
            let bare = (self.is_told && self.shell.is_none() && !self.is_rough).then_some(start + LOOKS);
            let alone = link.stream.is_none().then_some(link.again);
            let due = self.due().into_iter().chain(bare).chain(alone).min();
            let wait = due.map(|due| due.saturating_duration_since(Instant::now()));
            let wait =
                wait.map(|wait| Timespec { tv_sec: wait.as_secs() as _, tv_nsec: wait.subsec_nanos() as _ });
            let ready;
            {
                let mut files = vec![way_out(&reading, is_sent)];
                let bell = self.shell.as_ref().and_then(|shell| shell.worker.bell());
                files.extend(bell.map(|bell| PollFd::new(bell, PollFlags::IN)));
                files.extend(wake.as_ref().map(|wake| PollFd::new(wake.file(), PollFlags::IN)));
                files.extend(self.ear.as_ref().map(|ear| PollFd::new(ear, PollFlags::IN)));
                files.extend(self.talk.files().map(|file| PollFd::from_borrowed_fd(file, PollFlags::IN)));
                let first = files.len();
                // What it looks like is only read once the screen is locked, and would ring until then.
                let looks = looks.as_ref().filter(|_| self.is_told);
                let special = [link.stream.as_ref(), looks, self.players.as_ref()];
                files.extend(special.iter().flatten().map(|file| PollFd::new(*file, PollFlags::IN)));
                watch(0);
                match poll(&mut files, wait.as_ref()) {
                    Ok(_) | Err(rustix::io::Errno::INTR) => {}
                    Err(error) => return Err(error.into()),
                }
                watch(HANGS);
                ready = can_be_read(&files[0]);
                let mut last = files[first..].iter();
                let [link, looks, players] =
                    special.map(|file| file.is_some() && last.next().is_some_and(has_news));
                heard = Heard { link, looks, players };
            }
            if ready {
                reading.read()?;
            } else {
                drop(reading);
            }
        }
    }

    /// Whether nothing of the desktop can be seen any more. "Locked" alone does not say that.
    fn is_covered(&self, now: Instant) -> bool {
        let screens = self.screens.iter().map(|screen| (screen.is_shown, screen.is_dark));
        self.locked.is_some() && is_covered(self.dark.answered.map(|since| now - since), screens)
    }

    /// Whether the person is back: PAM has said so, or a screensaver has ended soon enough.
    fn may_open(&self) -> bool {
        self.locked.is_some() && (self.talk.is_open() || self.is_given)
    }

    /// The only place where the screens are opened.
    fn open(&mut self, queue: &mut EventQueue<Self>, link: &mut Link) -> Result<(), Box<dyn Error>> {
        self.secret.clear();
        self.lock.unlock_and_destroy();
        // Only then has the compositor done it. If this fails, the guard locks again.
        queue.roundtrip(self)?;
        link.say(guard::OPENED);
        if let Some(ear) = self.ear.take().and(guard::ear()) {
            _ = std::fs::remove_file(ear);
        }
        // Nothing waits for a helper that still works.
        std::process::exit(0)
    }

    /// Begins to hear what can change while it is locked.
    fn listen(&mut self) {
        let Some(place) = guard::ear() else { return };
        // The last lock can have left it. There is only one lock at a time.
        _ = std::fs::remove_file(&place);
        let ear = UnixDatagram::bind(place).and_then(|ear| ear.set_nonblocking(true).map(|()| ear));
        self.ear = ear.inspect_err(|error| eprintln!("news are not heard: {error}")).ok();
        // The guard says when it is open again.
        let tell = |desktop| {
            let socket = UnixDatagram::unbound()?;
            socket.set_nonblocking(true)?;
            socket.send_to(b"locked\0yes", desktop)
        };
        if let Some(Err(error)) = crate::socket().map(tell) {
            eprintln!("the desktop does not know that the screen is locked: {error}");
        }
    }

    /// Takes the usual look in place of the rough one.
    fn dress(&mut self, looks: Option<UnixStream>, now: Instant) {
        let mut answer = [0; 5];
        let is_known = looks.is_some_and(|mut looks| looks.read_exact(&mut answer).is_ok());
        let unknown = || [1, 0, 100, 0, crate::reader::is_wanted().into()];
        let [dark, strong, low, high, is_read] = if is_known { answer } else { unknown() };
        let mut shell = Shell::for_lock([dark == 1, strong == 1]);
        shell.locked = Some(Locked::new(self.began));
        self.factor = f32::from(u16::from_le_bytes([low, high])) / 100.0;
        self.voice = (is_read == 1).then(|| Voice::new(shell.title_of_lock()));
        shell.ask_missed();
        shell.ask_player();
        shell.ask_switch();
        if shell.style.lock_music {
            self.players = hear_players();
        }
        self.shell = Some(shell);
        if self.saver.is_none() {
            self.wake(now);
        }
        self.screens.iter_mut().for_each(|screen| (screen.paper, screen.due) = (None, Some(now)));
    }

    /// Takes the rough look, because the usual one does not work.
    fn undress(&mut self, why: &str) {
        eprintln!("the lock is only drawn roughly: {why}");
        (self.is_rough, self.shell, self.saver, self.players) = (true, None, None, None);
        self.screens.iter_mut().for_each(|screen| {
            screen.lower();
            screen.paper = None;
            screen.events.clear();
        });
    }

    /// Hears the other programs.
    fn hear(&mut self, wake: Option<&Wake>, has_music: bool, now: Instant) {
        if wake.is_some_and(Wake::has_jumped) {
            self.talk.end();
            self.redraw(now);
        }
        let mut word = [0; 16];
        // Whoever talks without an end does not keep it from the keys.
        for _ in 0..16 {
            let Some(length) = self.ear.as_ref().and_then(|ear| ear.recv(&mut word).ok()) else { break };
            match &word[..length] {
                b"harden" => {
                    if let Some(saver) = &mut self.saver {
                        saver.harden();
                    }
                }
                b"news" => _ = self.news.get_or_insert(now + Duration::from_millis(500)),
                _ => {}
            }
        }
        if has_music && let Some(players) = &mut self.players {
            if matches!(players.read(&mut [0; 256]), Ok(0)) {
                self.players = None;
            }
            // Many changes come with every song.
            self.music.get_or_insert(now + Duration::from_millis(200));
        }
        // In the rough look too: a password never stays, and nothing that is due waits for an interface.
        if self.typed.is_some_and(|typed| typed + FORGOTTEN <= now) {
            (self.typed, self.again) = (None, None);
            self.secret.clear();
            self.forget_accent();
        }
        let has_news = self.news.take_if(|due| *due <= now).is_some();
        let has_music = self.music.take_if(|due| *due <= now).is_some();
        let Some(shell) = &mut self.shell else { return };
        if has_news {
            shell.ask_missed();
        }
        if has_music {
            shell.ask_player();
        }
        if shell.hear() {
            self.redraw(now);
        }
    }

    /// Somebody is there. A module of PAM can begin to wait for a finger.
    fn wake(&mut self, now: Instant) {
        if self.woken.is_none_or(|woken| woken + PAUSE <= now) {
            self.woken = Some(now);
            self.talk.wake();
        }
    }

    /// Tells the view what it shows, and draws it again if that is something else.
    fn tell_view(&mut self, now: Instant) {
        let question = self.talk.question();
        let failure = self.talk.failure.map(|failure| match failure {
            Failure::Wrong => Word::WrongPassword,
            Failure::Expired => Word::AccountExpired,
            Failure::Broken => Word::CannotCheck,
        });
        let is_open = question.is_some_and(|question| question.is_open);
        if is_open && self.told.open_text.is_none() {
            // What was typed so far is the start of a password, and now everybody could read it.
            self.secret.clear();
        }
        let told = Told {
            letters: self.secret.letters(),
            open_text: is_open.then(|| String::from_utf8_lossy(self.secret.bytes()).into_owned()),
            question: question.and_then(|question| question.text.clone()),
            is_busy: self.talk.is_busy(),
            failure,
            note: self.talk.note.clone(),
            // The second modifier is Caps Lock in every layout.
            capitals: self.held[2] & 2 != 0,
            layout: self.keys.as_ref().and_then(Keys::layout),
        };
        if self.told == told {
            return;
        }
        if let Some(locked) = self.shell.as_mut().and_then(|shell| shell.locked.as_mut()) {
            (locked.letters, locked.is_busy, locked.capitals) = (told.letters, told.is_busy, told.capitals);
            (locked.open_text, locked.question) = (told.open_text.clone(), told.question.clone());
            (locked.failure, locked.note) = (told.failure, told.note.clone());
            locked.layout = told.layout.clone();
        }
        self.told = told;
        self.redraw(now);
        if self.is_rough {
            self.screens.iter_mut().for_each(|screen| screen.paper = None);
        }
    }

    /// Does what was pressed on the card.
    fn do_deeds(&mut self, now: Instant) {
        let locked = |lock: &mut Self| Some(std::mem::take(&mut lock.shell.as_mut()?.locked.as_mut()?.deeds));
        for deed in locked(self).unwrap_or_default() {
            match deed {
                Deed::Enter => self.enter(now),
                Deed::NextLayout => self.next_layout(),
                Deed::Board => self.toggle_board(),
            }
        }
        self.follow_board(now);
    }

    /// When something has to be done although nothing happens.
    fn due(&self) -> Option<Instant> {
        let has_deeds = self.shell.as_ref().and_then(|shell| shell.locked.as_ref());
        let deeds = has_deeds.filter(|locked| !locked.deeds.is_empty()).map(|_| Instant::now());
        // Between the two the compositor has the word.
        let covered = match self.dark.answered {
            _ if self.is_told => None,
            Some(since) => Some(since + LATEST),
            None => self.locked.filter(|_| self.dark.asked.is_none()).map(|since| since + MOMENT),
        };
        let forgotten = self.typed.map(|typed| typed + FORGOTTEN);
        let all = [deeds, covered, forgotten, self.talk.due(), self.news, self.music];
        let again = self.again.map(|held| held.due);
        let saver = self.saver.as_ref().and_then(Saver::due);
        let screens = self.screens.iter().filter_map(Screen::next);
        all.into_iter().flatten().chain(again).chain(saver).chain(screens).min()
    }

    fn redraw(&mut self, now: Instant) {
        self.screens.iter_mut().for_each(|screen| screen.due = Some(now));
    }
}

/// Whether nothing of the desktop can be seen. Of each screen it is known whether our picture was there, and whether it
/// is off. As long as the compositor has not answered this question, it may still show the desktop.
fn is_covered(answered: Option<Duration>, mut screens: impl Iterator<Item = (bool, bool)>) -> bool {
    answered.is_some_and(|time| time >= LATEST)
        || screens.all(|(is_shown, is_dark)| is_shown || (answered.is_some() && is_dark))
}

/// What the view was told last.
#[derive(Debug, Default, PartialEq)]
struct Told {
    letters: usize,
    open_text: Option<String>,
    question: Option<String>,
    is_busy: bool,
    failure: Option<Word>,
    note: Option<(String, bool)>,
    capitals: bool,
    layout: Option<String>,
}

/// How long the computer runs, with the time in which it slept.
fn boot_time() -> Duration {
    let now = clock_gettime(ClockId::Boottime);
    Duration::new(now.tv_sec.max(0) as u64, now.tv_nsec.clamp(0, 999_999_999) as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_locked_only_when_nothing_can_be_seen() {
        let covered = |answered: Option<u64>, screens: &[(bool, bool)]| {
            is_covered(answered.map(Duration::from_millis), screens.iter().copied())
        };
        let (shown, dark, late) = ((true, false), (false, true), (false, false));
        assert!(covered(None, &[shown, shown]) && covered(None, &[]));
        // A compositor that hangs has perhaps not even begun to hide the desktop.
        assert!(!covered(None, &[shown, late]) && !covered(None, &[dark]));
        assert!(covered(Some(0), &[shown, dark]) && !covered(Some(0), &[dark, late]));
        assert!(covered(Some(2000), &[late]));
    }
}
