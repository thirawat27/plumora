//! `plumora-daemon`: keeps the settings, and tells the parts of the desktop how everything is. It shows nothing itself.

mod airplane;
mod alarms;
mod battery;
mod camera;
mod chimes;
mod cleaner;
mod clips;
mod crashes;
mod door;
mod hub;
mod keeper;
mod lasts;
mod login;
mod places;
mod reminders;
mod servers;
mod spent;
mod starter;
mod tablet;
mod timers;
mod usage;
mod ways;

use std::path::PathBuf;
use std::process::{self, ExitCode};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::{env, io, thread};

use airplane::Airplane;
use alarms::Alarms;
use battery::Warner;
use chimes::Chimes;
use cleaner::Cleaner;
use clips::Clips;
use crashes::{Crashes, Opens};
use hub::Hub;
use keeper::Keeper;
use lasts::Lasts;
use login::Login;
use places::Places;
use plumora_base::complain;
use plumora_base::reader::{ORCA, Reader};
use plumora_bluetooth::Bluetooth;
use plumora_calendar::Calendar;
use plumora_guests::Guests;
use plumora_leave::{Buttons, Leaving, Own, Reason};
use plumora_link::{Act, NoticeAct, SessionAct, State, ask_session};
use plumora_network::Network;
use plumora_notices::Notices;
use plumora_player::Player;
use plumora_power::Power;
use plumora_programs::own_folder;
use plumora_screen::Screen;
use plumora_settings::{CLIPS, LID, LOCK_SLEEP, READER, SLEEP_DEEP, SOUND_EVENTS, Settings, TABLET};
use plumora_signs::Signs;
use plumora_sound::Sound;
use plumora_words::{Language, Words, to_say};
use reminders::Says;
use servers::Servers;
use spent::Spends;
use tablet::Tablets;
use timers::Timers;
use usage::Usage;

/// Then it ends when nobody holds the other side of its input any more, which is how the session takes it along.
const WITH_INPUT: &str = "--with-input";

/// The page of the settings about programs that have ended by themselves.
const DETAILS: &str = "problems";

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            complain!("plumora-daemon: {error}");
            ExitCode::FAILURE
        }
    }
}

/// For what has to be there after a crash.
fn state_folder() -> PathBuf {
    let folder = own_folder(&|name| env::var_os(name), "XDG_STATE_HOME", ".local/state");
    folder.unwrap_or_else(env::temp_dir).join("plumora")
}

fn open_settings(page: &str) -> Result<(), String> {
    let words = [plumora_base::place_of("plumora-settings").into(), page.into()];
    plumora_programs::run(&words).map_err(|error| error.to_string())
}

/// Where other programs can find the calendars, and share them.
fn calendars() -> Option<PathBuf> {
    Some(own_folder(&|name| env::var_os(name), "XDG_DATA_HOME", ".local/share")?.join("plumora/calendars"))
}

/// Without a folder there is no calendar, and everything else goes on.
fn start_calendar(
    notices: &Arc<Notices>,
    says: &Arc<Says>,
    tell: impl Fn(State) + Clone + Send + Sync + 'static,
) -> Option<Arc<Servers>> {
    let (notices, says) = (Arc::clone(notices), Arc::clone(says));
    let remind = move |fresh: Vec<_>, missed: Vec<_>| reminders::remind(&notices, &says, &fresh, &missed);
    let Some(folder) = calendars() else {
        complain!("plumora-daemon: there is no calendar, because there is no home folder");
        return None;
    };
    let seen = state_folder().join("reminded");
    let ways =
        plumora_calendar::Ways { folder: folder.clone(), seen, zone: plumora_words::zone, tell: tell.clone(), remind };
    let calendar = Calendar::start(ways);
    let calendar = calendar.inspect_err(|error| complain!("plumora-daemon: there is no calendar: {error}")).ok()?;
    Some(Servers::start(calendar, folder, state_folder().join("accounts"), tell))
}

fn run() -> Result<(), String> {
    let place = plumora_link::socket()?;
    let listener = door::open(&place).map_err(|error| format!("{}: {error}", place.display()))?;
    let hub = Arc::new(Hub::default());
    let tell = || {
        let hub = Arc::clone(&hub);
        move |state| hub.tell(state)
    };
    let clock = || plumora_words::now().hour() as u8;
    let chimes = Arc::new(Chimes::start());
    let heard = Arc::clone(&chimes);
    let tells = tell();
    let popups = move |state| {
        heard.hear(&state);
        tells(state);
    };
    let notices = Arc::new(Notices::start(None, Box::new(clock), popups));
    let shows = Arc::clone(&notices);
    hub.on_casts(move |is| shows.set_shown(is));
    // Beside the socket, which is in the memory of the computer too.
    let known = place.with_extension("place");
    let clips = Arc::new(Clips::start(place.with_extension("clips"), 0, tell()));
    let sleep_locks = Arc::new(AtomicBool::new(true));
    let leaving = Arc::new(Leaving::start(None, tell()));
    let guests = Arc::new(Guests::start(None, state_folder().join("before")));
    let by = Arc::clone(&notices);
    let reader = Arc::new(Reader::start(ORCA, Vec::new(), move |why| {
        complain!("plumora-daemon: the screen is not read aloud: {why}");
        let words = Words::of(Language::of_session());
        let title = words.say(to_say("The screen is not read aloud")).to_string();
        let text = words.say(to_say("The program Orca is missing, or it does not start.")).to_string();
        let _ = by.act(NoticeAct::Show {
            title,
            text,
            is_urgent: false,
            icon: "preferences-desktop-accessibility".into(),
            file: None,
        });
    }));
    if env::args().any(|word| word == WITH_INPUT) {
        let (guests, reader) = (Arc::clone(&guests), Arc::clone(&reader));
        thread::spawn(move || {
            let _ = io::copy(&mut io::stdin(), &mut io::sink());
            reader.end();
            guests.end();
            process::exit(0);
        });
    }
    let says = Arc::new(Says::new());
    let alarms = Alarms::start(state_folder().join("alarms"), Arc::clone(&notices), Arc::clone(&says), tell());
    let alarms = alarms.map_err(|error| error.to_string())?;
    let passes = Arc::clone(&hub);
    let details = move || if passes.pass(&State::Page(DETAILS.into())) { Ok(()) } else { open_settings(DETAILS) };
    let opens = Opens { program: starter::start, details: Box::new(details) };
    let place = state_folder().join("crashes");
    let crashes = Crashes::start(place, Arc::clone(&notices), Arc::clone(&says), tell(), opens);
    let hears = Arc::clone(&crashes);
    plumora_programs::on_crash(move |crashed| hears.hear(crashed));
    let (rings, breaks) = (Arc::clone(&alarms), Arc::clone(&crashes));
    let login = Login::new(Arc::clone(&notices));
    let pages = Arc::clone(&login);
    let places = Places::new(Arc::clone(&notices), known);
    let back = Arc::clone(&places);
    notices.on_answer(move |tag, button| {
        if !breaks.answer(&tag, button.as_deref()) {
            rings.answer(&tag, button.as_deref());
            pages.answer(&tag, button.as_deref());
            back.answer(&tag, button.as_deref());
        }
    });
    let usage = Usage::start(state_folder().join("usage"), Arc::clone(&notices), Arc::clone(&says), tell());
    let usage = Arc::new(usage.map_err(|error| error.to_string())?);
    let counts = Arc::clone(&usage);
    let own = (Arc::clone(&notices), Arc::clone(&clips), Arc::clone(&sleep_locks), Arc::clone(&says));
    let rings = Arc::clone(&alarms);
    let (leaves, buttons, cleaner) = (Arc::clone(&leaving), Buttons::start(None), Cleaner::start());
    let sounds = Arc::clone(&chimes);
    let breaks = Arc::clone(&crashes);
    camera::start(tell());
    let tells = tell();
    let lasts = Arc::new(Lasts::new(Arc::clone(&notices), Arc::clone(&says)));
    let (before, rooms) = (Arc::clone(&lasts), Arc::clone(&places));
    let tablets = Tablets::start(move |is| tells(State::Tablet(is)));
    let follow = move |settings: &Settings| {
        own.2.store(settings.get(&LOCK_SLEEP), Ordering::Relaxed);
        own.0.set_ways(ways::ways(settings));
        own.3.follow(settings);
        rings.follow(settings);
        counts.follow(settings);
        breaks.follow(settings);
        before.follow(settings);
        rooms.follow(settings);
        own.1.set_most(settings.get(&CLIPS) as usize);
        leaves.sleep_deep(settings.get(&SLEEP_DEEP));
        cleaner.set(ways::old(settings));
        guests.set(ways::look(settings), settings.get(&READER));
        reader.set(settings.get(&READER));
        tablets.set(settings.get(&TABLET));
        sounds.set(settings.get(&SOUND_EVENTS));
        // The window manager hears the button, and the system the lid.
        buttons.set(Own { power: true, lid: !settings.get(&LID) });
    };
    let keeper = Keeper::start(Settings::place()?, Arc::clone(&hub), Box::new(follow));
    alarms.begin(Arc::clone(&keeper));
    let (comes, tells) = (Arc::clone(&lasts), tell());
    let calendar = start_calendar(&notices, &says, move |state| {
        comes.hear(&state);
        tells(state);
    });
    let signs = Signs::start(None, tell());
    let (warner, heard, tells) = (Warner::new(Arc::clone(&notices)), Arc::clone(&chimes), tell());
    let power = Power::start(None, move |state| {
        warner.hear(&state);
        lasts.hear(&state);
        heard.hear(&state);
        tells(state);
    });
    let (tells, rooms) = (tell(), Arc::clone(&places));
    let sound = Arc::new(Sound::start(None, move |state| {
        chimes.hear(&state);
        rooms.hear(&state);
        tells(state);
    }));
    let (sounds, keeps) = (Arc::clone(&sound), Arc::clone(&keeper));
    places.begin(move |act| if let Act::Sound(does) = act { sounds.act(does) } else { keeps.act(act) });
    let airplane = Arc::new(Airplane::new(state_folder().join("airplane"), tell()));
    let (tells, flies, servers) = (tell(), Arc::clone(&airplane), calendar.clone());
    let rooms = Arc::clone(&places);
    let network = Network::start(None, move |state| {
        servers.iter().for_each(|servers| servers.hear(&state));
        login.hear(&state);
        flies.hear(&state);
        rooms.hear(&state);
        tells(state);
    });
    let (tells, flies) = (tell(), Arc::clone(&airplane));
    let bluetooth = Bluetooth::start(None, move |state| {
        flies.hear(&state);
        tells(state);
    });
    let player = Player::start(None, tell());
    let screen = Screen::start(Default::default(), tell());
    let knows = Arc::clone(&sleep_locks);
    plumora_leave::guard(None, move |why| {
        if why == Reason::Asked || knows.load(Ordering::Relaxed) {
            let locked = plumora_link::own_session().and_then(|place| {
                ask_session(&place, SessionAct::Lock { away: false }).map_err(|error| error.to_string())
            });
            if let Err(error) = locked {
                complain!("plumora-daemon: the screens are not locked: {error}");
            }
        }
    });
    let by = Arc::clone(&notices);
    let ring = move |title, text| {
        let icon = "timer".into();
        if let Err(why) = by.act(NoticeAct::Show { title, text, is_urgent: true, icon, file: None }) {
            complain!("plumora-daemon: a timer is over, and nobody hears it: {why}");
        }
    };
    let spends = Spends::start(tell());
    let timers = Timers::start(ring, tell());
    let passes = Arc::clone(&hub);
    let heard = move |state: &State| if passes.pass(state) { Ok(()) } else { Err("nobody hears it".to_string()) };
    let own = Arc::clone(&hub);
    let act = move |act| match act {
        Act::Set { .. } | Act::Forget { .. } => keeper.act(act),
        Act::Try { name, word, seconds } => keeper.try_out(&name, &word, seconds),
        Act::Keep => keeper.keep(),
        Act::GoBack => keeper.go_back(None),
        Act::Sign { number, does } => signs.act(number, does),
        Act::Power(does) => power.act(does),
        Act::Sound(does) => sound.act(does),
        Act::Network(does) => network.act(does),
        Act::Bluetooth(does) => bluetooth.act(does),
        Act::Airplane(is) => airplane.turn(is)?.into_iter().try_for_each(|act| match act {
            Act::Network(does) => network.act(does),
            Act::Bluetooth(does) => bluetooth.act(does),
            _ => Ok(()),
        }),
        Act::Notice(does) => notices.act(does),
        Act::Clip(does) => clips.act(does),
        Act::Timer(does) => timers.act(does),
        Act::Calendar(does) => calendar.as_ref().ok_or("there is no calendar")?.act(does),
        Act::Alarm(does) => alarms.act(does),
        Act::Account(does) => calendar.as_ref().ok_or("there is no calendar")?.account(does),
        Act::Using(program) => {
            usage.using(program);
            Ok(())
        }
        Act::Music(does) => player.act(does),
        Act::Crash(does) => crashes.act(does),
        Act::Start(name) => starter::start(&name),
        Act::Startup => {
            starter::begin(&spends);
            places.ready();
            Ok(())
        }
        Act::Spend => {
            spends.look();
            Ok(())
        }
        Act::Screen(light) => screen.act(light),
        Act::Frame(frame) => {
            // They still come for a moment after the last one who followed them has gone.
            let _ = heard(&State::Frame(frame));
            Ok(())
        }
        Act::Times(times) => {
            let _ = heard(&State::Times(times));
            Ok(())
        }
        Act::Menu(screen) => {
            own.tell(State::Menu(screen));
            Ok(())
        }
        Act::Page(page) => heard(&State::Page(page)),
        Act::Raise(program) => heard(&State::Raise(program)),
        Act::Leave(leave) => heard(&State::Leave(leave)),
        Act::Leaving(does) => leaving.act(does),
        Act::Work(does) => heard(&State::Work(does)),
        Act::Cast(does) => heard(&State::CastAct(does)),
        Act::Reopen => heard(&State::Reopen),
        Act::Overview => heard(&State::Overview),
        Act::Shelf => heard(&State::Shelf),
        Act::Panel => heard(&State::Panel),
        Act::Keypad(is) => heard(&State::Keypad(is)),
    };
    hub.serve(&listener, act).map_err(|error| error.to_string())
}
