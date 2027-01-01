//! The windows that were closed last, so that one that went by mistake comes back. Of each only its program and how it
//! was are kept, and no title, because that can be something private.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use plumora_base::{complain, write_whole};
use plumora_look::link::{Act, NoticeAct, socket};
use plumora_look::programs::{Program, Start, text_of};
use plumora_look::surface::{Window, WindowId, Wish};
use plumora_look::{Desktop, start};

use crate::work::place::make_spaces;

const MOST: usize = 10;
/// What was there for a shorter time was no window in which somebody has done something, such as the picture of a program
/// that begins.
const SHORTEST: Duration = Duration::from_secs(3);
/// A program that takes longer has its window wherever it likes.
const PATIENCE: Duration = Duration::from_secs(30);
const LARGEST: u64 = 1 << 16;
/// What many programs call it in their files. Without it some only show the window that they have.
const NEW_WINDOW: &str = "new-window";

/// One that was closed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Gone {
    /// By its id.
    pub program: String,
    pub screen: String,
    pub space: u32,
    filled: bool,
    fullscreen: bool,
    everywhere: bool,
    on_top: bool,
}

impl Gone {
    fn new(window: &Window, program: &str) -> Self {
        Self {
            program: program.into(),
            screen: window.screen.clone(),
            space: window.space,
            filled: window.filled,
            fullscreen: window.fullscreen,
            everywhere: window.everywhere,
            on_top: window.on_top,
        }
    }

    fn line(&self) -> String {
        let is = [(self.filled, 'f'), (self.fullscreen, 's'), (self.everywhere, 'e'), (self.on_top, 't')];
        let is: String = is.iter().filter(|(is, _)| *is).map(|(_, sign)| sign).collect();
        format!("{}\t{}\t{is}\t{}\n", self.program, self.space, self.screen)
    }

    fn read(line: &str) -> Option<Self> {
        let mut parts = line.split('\t');
        let program = parts.next().filter(|program| !program.is_empty())?.to_string();
        let (space, is, screen) = (parts.next()?.parse().ok()?, parts.next()?, parts.next()?.to_string());
        let has = |sign| is.contains(sign);
        let (filled, fullscreen, everywhere, on_top) = (has('f'), has('s'), has('e'), has('t'));
        Some(Self { program, screen, space, filled, fullscreen, everywhere, on_top })
    }

    /// What its new window has to hear beside where it goes.
    fn wishes(&self) -> Vec<Wish> {
        let all = [
            (self.filled, Wish::Fill(true)),
            (self.everywhere, Wish::Everywhere(true)),
            (self.on_top, Wish::OnTop(true)),
            (self.fullscreen, Wish::Fullscreen(true)),
        ];
        all.into_iter().filter(|(is, _)| *is).map(|(_, wish)| wish).collect()
    }
}

/// One whose program is starting.
struct Comes {
    gone: Gone,
    /// These were there before.
    known: Vec<WindowId>,
    until: Instant,
}

pub struct Closed {
    /// The last one comes first.
    all: Vec<Gone>,
    seen: Vec<(Window, Instant)>,
    comes: Vec<Comes>,
    /// In the memory of the computer, because this program ends when nobody needs it. Nothing if there is no place.
    file: Option<PathBuf>,
    closed: Option<Instant>,
}

impl Closed {
    pub fn of_session() -> Self {
        // Beside the socket, so that somebody who is logged in twice has two of them.
        Self::from(socket().ok().map(|place| place.with_extension("closed")))
    }

    fn from(file: Option<PathBuf>) -> Self {
        let text = file.as_ref().and_then(|file| text_of(file, LARGEST)).unwrap_or_default();
        let all = text.lines().filter_map(Gone::read).take(MOST).collect();
        Self { all, seen: Vec::new(), comes: Vec::new(), file, closed: None }
    }

    /// The last one first.
    pub fn all(&self) -> &[Gone] {
        &self.all
    }

    /// Whether a program is still on its way.
    pub fn is_busy(&self) -> bool {
        self.comes.iter().any(|comes| Instant::now() < comes.until)
    }

    /// When the last one had its window, or nobody waited for it any more.
    pub fn done(&self) -> Option<Instant> {
        self.comes.iter().map(|comes| comes.until).chain(self.closed).max()
    }

    /// Something about the windows is new.
    pub fn see(&mut self, desktop: &mut Desktop) {
        let id = |window: &Window| {
            let program = desktop.programs.of_window(&window.program)?;
            program.is_for_people.then(|| program.id.clone())
        };
        let fresh = went(&mut self.seen, &desktop.windows, Instant::now(), id);
        if !fresh.is_empty() {
            self.keep(fresh);
        }
        self.place(desktop);
    }

    fn keep(&mut self, fresh: Vec<Gone>) {
        for gone in fresh {
            self.all.insert(0, gone);
        }
        self.all.truncate(MOST);
        self.write();
    }

    fn write(&mut self) {
        let text: String = self.all.iter().map(Gone::line).collect();
        if let Some(Err(error)) = self.file.as_ref().map(|file| write_whole(file, text.as_bytes())) {
            complain!("plumora-menu: what was closed is not kept: {error}");
            self.file = None;
        }
    }

    /// Opens the last one again. Somebody hears it when there is none.
    pub fn open_last(&mut self, desktop: &mut Desktop) {
        match self.all.first().cloned() {
            Some(gone) => self.open(&gone, desktop),
            None => {
                let title = desktop.words.say("No window was closed yet").to_string();
                let (text, icon) = (String::new(), "window-restore".into());
                desktop.act(Act::Notice(NoticeAct::Show { title, text, icon, is_urgent: false, file: None }));
            }
        }
    }

    pub fn open(&mut self, gone: &Gone, desktop: &mut Desktop) {
        let Some(place) = self.all.iter().position(|one| one == gone) else { return };
        let gone = self.all.remove(place);
        self.write();
        let Some(program) = desktop.programs.all().iter().find(|program| program.id == gone.program) else {
            complain!("plumora-menu: {} is not installed any more", gone.program);
            return;
        };
        let own = desktop.windows.iter().filter(|window| is_of(window, program, desktop));
        let known: Vec<WindowId> = own.map(|window| window.id).collect();
        let action = program.actions.iter().map(|action| action.id.as_str()).find(|id| *id == NEW_WINDOW);
        start(program, &Start { action: action.filter(|_| !known.is_empty()), ..Start::default() });
        self.comes.push(Comes { gone, known, until: Instant::now() + PATIENCE });
    }

    /// Brings the windows that have come to where they were.
    fn place(&mut self, desktop: &mut Desktop) {
        let now = Instant::now();
        self.comes.retain(|comes| now < comes.until);
        let mut at = 0;
        while at < self.comes.len() {
            let Comes { gone, known, .. } = &self.comes[at];
            // Its screen comes a moment after it.
            let is_it = |window: &&Window| {
                let program = desktop.programs.of_window(&window.program);
                !known.contains(&window.id)
                    && !window.screen.is_empty()
                    && program.is_some_and(|program| program.id == gone.program)
            };
            let Some(window) = desktop.windows.iter().find(is_it).cloned() else {
                at += 1;
                continue;
            };
            let gone = self.comes.remove(at).gone;
            put(&window, &gone, desktop);
            // Another one of the same program has to wait for the next window.
            self.comes.iter_mut().filter(|comes| comes.gone.program == gone.program).for_each(|comes| {
                comes.known.push(window.id);
            });
            self.closed = Some(now);
        }
    }
}

fn is_of(window: &Window, program: &Program, desktop: &Desktop) -> bool {
    desktop.programs.of_window(&window.program).is_some_and(|it| it.id == program.id)
}

fn put(window: &Window, gone: &Gone, desktop: &mut Desktop) {
    let screen = desktop.screens.iter().find(|screen| screen.name == gone.screen);
    if let Some(screen) = screen.map(|screen| screen.id) {
        if window.screen != gone.screen {
            desktop.wish(window.id, Wish::ToScreen(screen));
        }
        if gone.space > 0 && (window.space != gone.space || window.screen != gone.screen) {
            make_spaces(screen, gone.space, 0, desktop);
            desktop.wish(window.id, Wish::ToSpace(gone.space));
        }
    }
    gone.wishes().into_iter().for_each(|wish| desktop.wish(window.id, wish));
    // It is seen where it is, also on another workspace.
    desktop.wish(window.id, Wish::Use);
}

/// Those that are not there any more, in the order in which they came. `id` says whose window it is, if somebody can open
/// it again.
fn went(
    seen: &mut Vec<(Window, Instant)>,
    windows: &[Window],
    now: Instant,
    id: impl Fn(&Window) -> Option<String>,
) -> Vec<Gone> {
    let is_there = |window: &Window| windows.iter().any(|it| it.id == window.id);
    let mut gone = Vec::new();
    for (window, since) in seen.iter().filter(|(window, _)| !is_there(window)) {
        // One beside the others of its program that has only one size asks or tells something.
        let has_others = windows.iter().any(|it| it.program == window.program);
        if now.duration_since(*since) < SHORTEST || (has_others && !window.can.resize) {
            continue;
        }
        gone.extend(id(window).map(|program| Gone::new(window, &program)));
    }
    let since = |id| seen.iter().find(|(known, _)| known.id == id).map_or(now, |(_, since)| *since);
    *seen = windows.iter().map(|window| (window.clone(), since(window.id))).collect();
    gone
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};
    use std::{env, fs, process};

    use plumora_look::surface::{Can, Window, WindowId, Wish};

    use super::{Closed, Gone, MOST, SHORTEST, went};

    fn window(id: u32, program: &str) -> Window {
        let can = Can { resize: true, ..Can::default() };
        Window { id: WindowId(id), program: program.into(), screen: "DP-1".into(), space: id, can, ..Window::default() }
    }

    fn id(window: &Window) -> Option<String> {
        (window.program != "unknown").then(|| window.program.clone())
    }

    #[test]
    fn a_window_that_goes_is_known_with_all_that_it_was() {
        let (mut seen, now) = (Vec::new(), Instant::now());
        let mail = Window { filled: true, on_top: true, ..window(2, "mail") };
        let all = [window(1, "files"), mail, window(3, "unknown")];
        assert_eq!(went(&mut seen, &all, now, id), []);
        let later = now + SHORTEST;
        let gone = went(&mut seen, &all[..1], later, id);
        assert_eq!(gone.len(), 1);
        assert_eq!((gone[0].program.as_str(), gone[0].space, gone[0].screen.as_str()), ("mail", 2, "DP-1"));
        assert_eq!(gone[0].wishes(), [Wish::Fill(true), Wish::OnTop(true)]);
        assert_eq!(went(&mut seen, &all[..1], later, id), []);
    }

    #[test]
    fn what_only_asked_or_began_does_not_count() {
        let (mut seen, now) = (Vec::new(), Instant::now());
        let question = Window { can: Can::default(), ..window(2, "mail") };
        let all = [window(1, "mail"), question];
        went(&mut seen, &all, now, id);
        assert_eq!(went(&mut seen, &all[..1], now + SHORTEST, id), []);
        // Alone, a window with one size is the program itself, such as a calculator.
        let alone = [Window { can: Can::default(), ..window(3, "sum") }];
        went(&mut seen, &alone, now, id);
        assert_eq!(went(&mut seen, &[], now + Duration::from_secs(1), id).len(), 0);
        went(&mut seen, &alone, now, id);
        assert_eq!(went(&mut seen, &[], now + SHORTEST, id).len(), 1);
    }

    #[test]
    fn the_last_ones_are_there_when_this_program_begins_again() {
        let file = env::temp_dir().join(format!("plumora-closed-{}", process::id()));
        let mut closed = Closed::from(Some(file.clone()));
        let gone = |space| Gone { program: format!("org.a {space}"), space, fullscreen: true, ..Gone::default() };
        closed.keep((1..=MOST as u32 + 2).map(gone).collect());
        let again = Closed::from(Some(file.clone()));
        fs::write(&file, "\t1\t\tDP-1\nfiles\tx\t\t\nfiles\t2\te\t\nshort\n").unwrap();
        let broken = Closed::from(Some(file.clone()));
        fs::remove_file(&file).unwrap();
        assert_eq!((again.all.len(), &again.all[0]), (MOST, &gone(MOST as u32 + 2)));
        assert_eq!(again.all, closed.all);
        assert_eq!(broken.all.len(), 1);
        assert!(broken.all[0].everywhere);
    }
}
