//! The desktop as it is now: what somebody has chosen, what else the daemon tells, and the windows.

use std::collections::HashMap;
use std::os::fd::BorrowedFd;
use std::sync::Arc;
use std::time::{Duration, Instant};

use plumora_base::complain;
use plumora_link::{Act, Follower, Frame, NoticeAct, ScreenTimes, State, Topic};
use plumora_programs::Folders;
use plumora_settings::{BARS, Bar, HOURS, ICONS, SECOND_CALENDAR, SIMPLE, SecondCalendar, Settings, Simple};
use plumora_surface::{
    Board, Choosing, Client, Screen, ScreenId, Space, SpaceId, Stroke, Typing, Window, WindowId, WindowPicture, Wish,
};
use plumora_words::{Calendar, Hours, Language, Words};

use crate::backdrop::{WINDOWS_SMALLER, blur};
use crate::installed::{Programs, tell_crashes};

/// Whether somebody wants twelve hours or 24. If nobody has chosen, the language says it.
pub fn hours(settings: &Settings, words: &Words) -> Hours {
    match settings.get(&HOURS) {
        plumora_settings::Hours::Usual => words.language().hours(),
        plumora_settings::Hours::Twelve => Hours::Twelve,
        plumora_settings::Hours::TwentyFour => Hours::TwentyFour,
    }
}

/// The calendar that stands beside the usual one, if somebody wants that.
pub fn second_calendar(settings: &Settings) -> Option<Calendar> {
    match settings.get(&SECOND_CALENDAR) {
        SecondCalendar::Nothing => None,
        SecondCalendar::Chinese => Some(Calendar::Chinese),
        SecondCalendar::Thai => Some(Calendar::Thai),
        SecondCalendar::Islamic => Some(Calendar::Islamic),
    }
}

/// What a workspace is called: the name that somebody has given it, or its number.
pub fn space_name(space: &Space, words: &Words) -> String {
    let number = space.number.to_string();
    let is_named = !space.name.is_empty() && space.name != number;
    if is_named { space.name.clone() } else { words.fill("Workspace {number}", &[("number", &number)]) }
}

pub struct Desktop {
    /// Nothing when there is no place where a daemon could be.
    follower: Option<Follower>,
    pub settings: Settings,
    pub words: Words,
    pub programs: Programs,
    pub screens: Vec<Screen>,
    /// Only for a program that follows them, as the workspaces.
    pub windows: Vec<Window>,
    pub spaces: Vec<Space>,
    /// The windows from which somebody chooses while Alt is held.
    pub choosing: Option<Choosing>,
    /// How the keyboard writes, as far as this program has had it.
    pub typing: Typing,
    /// The last one of the keys F1 to F12 that was pressed. Whoever needs it takes it.
    pub function: Option<u8>,
    /// The same for the keys with 1 to 9 above the letters, on which many layouts have something else.
    pub number: Option<u8>,
    /// Whether the middle button was pressed since the last picture of the layer that is drawn now.
    pub middle: bool,
    /// It is used with fingers and without a keyboard.
    pub is_tablet: bool,
    wishes: Vec<Asked>,
    /// What the daemon hears together with a word that lets a window come to the front.
    passed: Vec<Passed>,
    is_traced: bool,
    /// When the window manager is asked again how long its pictures take.
    asks: Option<Instant>,
    glances: HashMap<ScreenId, WindowPicture>,
    /// The windows that somebody sees small now, with the size in pixels.
    watched: Vec<(WindowId, (u32, u32))>,
    is_other_watched: bool,
    pictures: HashMap<WindowId, Taken>,
    pub(crate) unlocks: bool,
}

/// A picture of a window.
pub(crate) struct Taken {
    pub(crate) picture: WindowPicture,
    /// Each new one has another number.
    pub(crate) number: u32,
    /// When the next one may come, if it was not asked for yet.
    again: Option<Instant>,
}

type Passed = Box<dyn FnOnce(Option<String>) -> Act>;

/// Between two pictures of a window. Seen small, nobody misses more of them.
const REST: Duration = Duration::from_millis(80);
/// Often enough for somebody who watches it.
const ASKS: Duration = Duration::from_secs(1);

/// What the window manager has to hear after a picture is drawn.
enum Asked {
    Window(WindowId, Wish),
    Space(SpaceId),
    Add(ScreenId),
    Remove(SpaceId),
    Board(Option<Arc<Board>>),
    Press(Stroke, bool),
    Writing(bool),
    Glance(ScreenId),
}

impl Desktop {
    /// Beside the settings and what everybody hears.
    fn topics(own: &[Topic]) -> Vec<Topic> {
        [&[Topic::Settings, Topic::Traced, Topic::Tablet], own].concat()
    }

    /// From now on it wants to hear of these.
    pub(crate) fn follow(&mut self, topics: &[Topic]) {
        if let Some(follower) = &mut self.follower {
            follower.follow(&Self::topics(topics));
        }
    }

    /// The settings are there at once, so that nothing shows a wrong color first. The `topics` come when the daemon has
    /// told them.
    pub fn new(topics: &[Topic]) -> Self {
        let settings = Settings::place().and_then(|place| Settings::load(&place).map_err(|error| error.to_string()));
        let told = |error: String| complain!("plumora: {error}");
        let settings = settings.map_err(told).unwrap_or_default();
        let words = Words::of(Language::of_session());
        tell_crashes();
        Self {
            follower: plumora_link::socket()
                .map(|place| Follower::new(place, &Self::topics(topics)))
                .map_err(told)
                .ok(),
            programs: Programs::new(Folders::of_session(), words.language(), settings.get(&ICONS)),
            settings,
            words,
            screens: Vec::new(),
            windows: Vec::new(),
            spaces: Vec::new(),
            choosing: None,
            typing: Typing::default(),
            function: None,
            number: None,
            middle: false,
            is_tablet: false,
            wishes: Vec::new(),
            passed: Vec::new(),
            is_traced: false,
            asks: None,
            glances: HashMap::new(),
            watched: Vec::new(),
            is_other_watched: false,
            pictures: HashMap::new(),
            unlocks: false,
        }
    }

    /// Those that somebody has chosen, but large enough for fingers when there is no mouse.
    pub fn bars(&self) -> Vec<Bar> {
        let bars = self.settings.get(&BARS);
        if self.is_tablet { bars.into_iter().map(Bar::for_fingers).collect() } else { bars }
    }

    /// The screen that somebody uses, as far as the windows say it. Only for a program that follows them.
    pub fn used_screen(&self) -> Option<&Screen> {
        let used = self.windows.iter().find(|window| window.active);
        let of_window = used.and_then(|window| self.screens.iter().find(|screen| screen.name == window.screen));
        of_window.or(if self.screens.len() == 1 { self.screens.first() } else { None })
    }

    /// One of them has something to read when `take` has something to tell.
    pub fn files(&self) -> Vec<BorrowedFd<'_>> {
        let link = self.follower.as_ref().and_then(Follower::file);
        link.into_iter().chain(self.programs.file()).collect()
    }

    /// When `take` should be called although there is nothing to read.
    pub fn due(&self) -> Option<Instant> {
        let pictures = self.pictures.values().filter_map(|taken| taken.again);
        self.follower.as_ref().and_then(Follower::due).into_iter().chain(pictures).chain(self.asks).min()
    }

    /// What has changed since the last time, and whether something is to be drawn again. The settings and the programs are
    /// already in their place.
    pub fn take(&mut self) -> (Vec<State>, bool) {
        let mut states = self.follower.as_mut().map(Follower::take).unwrap_or_default();
        // Nothing looks different after it.
        states.retain(|state| match state {
            State::Traced(is) => {
                self.is_traced = *is;
                false
            }
            _ => true,
        });
        for state in &states {
            match state {
                State::Settings(text) => self.settings = Settings::read(text),
                State::Tablet(is) => self.is_tablet = *is,
                _ => {}
            }
        }
        let is_new = self.programs.take(self.settings.get(&ICONS));
        let is_other = is_new || !states.is_empty();
        (states, is_other)
    }

    /// Tells the daemon something after a click, with a word that lets the window of another program come to the front.
    pub fn act_with_pass(&mut self, act: impl FnOnce(Option<String>) -> Act + 'static) {
        self.passed.push(Box::new(act));
    }

    /// Only for a program that [locks](crate::Program::locks) the screens, after somebody has shown who they are.
    pub fn unlock(&mut self) {
        self.unlocks = true;
    }

    pub fn wish(&mut self, window: WindowId, wish: Wish) {
        self.wishes.push(Asked::Window(window, wish));
    }

    pub fn go_to(&mut self, space: SpaceId) {
        self.wishes.push(Asked::Space(space));
    }

    /// Makes another workspace after the last one of this screen. A [`wish`](Self::wish) that comes later can count on it.
    pub fn add_space(&mut self, screen: ScreenId) {
        self.wishes.push(Asked::Add(screen));
    }

    /// Its windows go to the one before it.
    pub fn remove_space(&mut self, space: SpaceId) {
        self.wishes.push(Asked::Remove(space));
    }

    /// The keys that [`press`](Self::press) presses for other programs. Nobody presses any without them.
    pub(crate) fn take_board(&mut self, board: Option<Arc<Board>>) {
        self.wishes.push(Asked::Board(board));
    }

    pub(crate) fn press(&mut self, stroke: Stroke, down: bool) {
        self.wishes.push(Asked::Press(stroke, down));
    }

    /// Whether a program has to [hear](crate::Program::writes) when somebody begins to write anywhere.
    pub fn follow_writing(&mut self, is: bool) {
        self.wishes.push(Asked::Writing(is));
    }

    /// From now on there are pictures of these windows, and of no others. With each is how large it is shown, in pixels.
    /// Only for a program that [shows windows](crate::Program::shows_windows): a popup does it by itself.
    pub fn watch(&mut self, windows: Vec<(WindowId, (u32, u32))>) {
        if self.watched != windows {
            self.pictures.retain(|id, _| windows.iter().any(|(watched, _)| watched == id));
            (self.watched, self.is_other_watched) = (windows, true);
        }
    }

    pub(crate) fn picture(&self, window: WindowId) -> Option<&Taken> {
        self.pictures.get(&window)
    }

    pub(crate) fn come(&mut self, window: WindowId, picture: &WindowPicture) {
        if self.watched.iter().any(|(id, _)| *id == window) {
            let number = self.pictures.get(&window).map_or(0, |taken| taken.number.wrapping_add(1));
            let again = Some(Instant::now() + REST);
            self.pictures.insert(window, Taken { picture: picture.clone(), number, again });
        }
    }

    pub(crate) fn tell(&mut self, client: &mut Client) {
        for act in std::mem::take(&mut self.passed) {
            let act = act(client.pass());
            self.act(act);
        }
        if std::mem::take(&mut self.is_other_watched) {
            client.watch(&self.watched);
        }
        let now = Instant::now();
        for (id, taken) in &mut self.pictures {
            if taken.again.is_some_and(|again| again <= now) {
                taken.again = None;
                client.go_on(*id);
            }
        }
        for asked in self.wishes.drain(..) {
            match asked {
                Asked::Window(window, wish) => client.wish(window, wish),
                Asked::Space(space) => client.go_to(space),
                Asked::Add(screen) => client.add_space(screen),
                Asked::Remove(space) => client.remove_space(space),
                Asked::Board(board) => {
                    if let Err(error) = client.take_board(board.as_deref()) {
                        complain!("plumora: nobody can type on the screen: {error}");
                    }
                }
                Asked::Press(stroke, down) => client.press(stroke, down),
                Asked::Writing(is) => client.follow_writing(is),
                Asked::Glance(screen) => {
                    if let Some(mut seen) = client.glance(screen, WINDOWS_SMALLER) {
                        blur(&mut seen);
                        self.glances.insert(screen, seen);
                    }
                }
            }
        }
    }

    /// Looks at what is on this screen, right after this picture. The next one finds it in [`glance`](Self::glance).
    pub fn ask_for_glance(&mut self, screen: ScreenId) {
        self.glances.remove(&screen);
        self.wishes.push(Asked::Glance(screen));
    }

    /// The windows on a screen as through frosted glass, once. Nothing where nobody may have a picture of it.
    pub fn glance(&mut self, screen: ScreenId) -> Option<WindowPicture> {
        self.glances.remove(&screen)
    }

    /// Whether somebody wants to know how long each picture takes.
    pub fn is_traced(&self) -> bool {
        self.is_traced
    }

    /// While they do, the window manager is asked too, once in a while.
    pub(crate) fn ask_for_times(&mut self, client: &Client) {
        let now = Instant::now();
        if !self.is_traced {
            self.asks = None;
        } else if self.asks.is_none_or(|asks| asks <= now) {
            self.asks = Some(now + ASKS);
            client.ask_for_times();
        }
    }

    pub(crate) fn tell_times(&mut self, all: &[plumora_surface::ScreenTimes]) {
        let told = |it: &plumora_surface::ScreenTimes| ScreenTimes {
            screen: it.screen.clone(),
            room: it.room,
            mean: it.mean,
            longest: it.longest,
            late: it.late,
            why: it.why.clone(),
        };
        self.act(Act::Times(all.iter().map(told).collect()));
    }

    /// Tells them about one. The name of the program is not needed.
    pub fn trace(&mut self, frame: Frame) {
        let own = std::env::args().next().unwrap_or_default();
        let program = own.rsplit('/').next().unwrap_or_default().to_string();
        self.act(Act::Frame(Frame { program, ..frame }));
    }

    /// Somebody hears why it looks a little different, and may have it as before.
    pub(crate) fn draw_less(&mut self) {
        if self.settings.get(&SIMPLE) != Simple::Auto {
            return;
        }
        self.settings.set(&SIMPLE, &Simple::On);
        self.act(Act::Set { name: SIMPLE.name.into(), word: SIMPLE.kind.name(&Simple::On).into() });
        let title = self.words.say("Panels are not see-through any more").to_string();
        let text =
            self.words.say("This computer is faster like that. The settings can undo it on the page Personalize.");
        let (text, icon) = (text.to_string(), String::new());
        let show = NoticeAct::Show { title, text, is_urgent: false, icon, file: None };
        self.act(Act::Notice(show));
    }

    /// Says whether there is a daemon that hears it.
    pub fn act(&mut self, act: Act) -> bool {
        self.follower.as_mut().is_some_and(|follower| follower.act(act))
    }
}

#[cfg(test)]
mod tests {
    use plumora_surface::{ScreenId, Space, SpaceId};
    use plumora_words::{Language, Words};

    use super::space_name;

    #[test]
    fn a_workspace_is_called_by_its_name_if_it_has_one() {
        let words = Words::of(Language::from_locale("C"));
        let of = |name: &str| {
            let space = Space {
                id: SpaceId(9),
                screen: ScreenId::default(),
                number: 2,
                name: name.into(),
                active: false,
                calls: false,
            };
            space_name(&space, &words)
        };
        assert_eq!([of("2"), of(""), of("Mail")], ["Workspace 2", "Workspace 2", "Mail"]);
    }
}
