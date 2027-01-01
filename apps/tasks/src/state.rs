//! What the window knows, and what it shows now.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use alovira::{Id, Ui};
use plumora_busy::{Look, Process, Wants, Watch};
use plumora_look::link::{Act, Spent};
use plumora_look::words::to_say;
use plumora_look::{Ask, Desktop};

use crate::about::About;
use crate::before::Before;
use crate::columns::Column;
use crate::ending::Ending;
use crate::gauges::Gauges;
use crate::kept::Kept;
use crate::menus::Open;
use crate::people::People;
use crate::places::Places;
use crate::rows::{Key, Row, arrange, processes, programs, sums};
use crate::tree::tree;

/// What the window shows below its gauges.
pub const TABS: [&str; 5] =
    [to_say("Programs"), to_say("Processes"), to_say("Since login"), to_say("Computer"), to_say("Sensors")];
pub const PROCESSES: usize = 1;
pub const SUMS: usize = 2;
pub const COMPUTER: usize = 3;
pub const SENSORS: usize = 4;

/// While somebody looks at it, the daemon adds up more often.
const ADD_UP: Duration = Duration::from_secs(10);
/// Somebody waits for something to end, also while everything else rests.
const WAITS: Duration = Duration::from_secs(1);

#[derive(Default)]
pub struct Tasks {
    pub watch: Option<Watch>,
    /// How many programs there were when it was told of them.
    pub installed: usize,
    pub look: Option<(u64, Arc<Look>)>,
    pub gauges: Gauges,
    pub before: Before,
    pub tab: usize,
    pub wanted: String,
    pub order: Column,
    pub is_turned: bool,
    pub chosen: Option<Key>,
    pub ending: Option<Ending>,
    /// Why something could not be done, and with which one.
    pub failed: Option<(Key, String)>,
    pub places: Places,
    pub menu: Option<Open>,
    /// What lies over everything else.
    pub about: Option<About>,
    pub people: People,
    /// Whether somebody sees how the users are called. It takes a while to ask for all of them.
    pub names_users: bool,
    pub folded: HashSet<Key>,
    /// The columns beside the names, as there was room for them in the last picture.
    pub shown: Vec<Column>,
    pub kept: Kept,
    /// Where that is kept. Nothing in a test.
    pub place: Option<PathBuf>,
    /// The numbers stay as they are.
    pub rests: bool,
    /// The row to which the keys have gone.
    pub shows: Option<Key>,
    /// The row that had the keyboard in the last picture, and where the chosen one was.
    pub focused: Option<Key>,
    pub chosen_at: Option<alovira::Vec2>,
    /// The field in which somebody looks for something, and whether it is to get the keyboard.
    pub field: Option<Id>,
    pub seeks: bool,
    pub ask: Option<Ask>,
    /// What the daemon has added up since the login, and when it was asked for it.
    pub spent: Option<Spent>,
    pub asked: Option<Instant>,
}

impl Tasks {
    /// As somebody has left it.
    pub fn load() -> Self {
        let place = crate::kept::place();
        Self { kept: place.as_deref().map(Kept::load).unwrap_or_default(), place, ..Self::default() }
    }

    pub fn keep(&mut self, change: impl FnOnce(&mut Kept)) {
        let before = self.kept.clone();
        change(&mut self.kept);
        if let Some(place) = self.place.as_ref().filter(|_| self.kept != before) {
            self.kept.save(place);
        }
    }

    pub fn is_tree(&self) -> bool {
        self.tab == PROCESSES && self.kept.is_tree
    }

    /// Whether there is a list with something that somebody can choose.
    pub fn has_list(&self) -> bool {
        self.tab < SUMS
    }

    /// Something was done, and somebody wants to see what came of it.
    pub fn look_again(&self) {
        if let Some(watch) = &self.watch {
            watch.look_again();
        }
    }

    /// Takes the newest look, and comes back when there is another one.
    pub fn follow(&mut self, ui: &mut Ui, desktop: &mut Desktop) {
        if self.tab == SUMS && self.asked.is_none_or(|asked| asked.elapsed() >= ADD_UP) {
            self.asked = Some(Instant::now());
            desktop.act(Act::Spend);
        }
        let installed = desktop.programs.all();
        let every = self.kept.every();
        let watch = self.watch.get_or_insert_with(|| {
            self.installed = installed.len();
            Watch::begin(installed.to_vec(), every)
        });
        if self.installed != installed.len() {
            self.installed = installed.len();
            watch.set_programs(installed.to_vec());
        }
        let waits = self.ending.as_ref().is_some_and(|ending| ending.failed.is_none());
        watch.set_every(match (self.rests, waits) {
            (true, false) => None,
            (true, true) => Some(WAITS),
            (false, _) => Some(every),
        });
        watch.want(Wants {
            disks: self.tab < SUMS,
            sensors: matches!(self.tab, COMPUTER | SENSORS),
            machine: self.tab == COMPUTER,
            about: self.about.as_ref().map(|about| about.process.clone()),
        });
        let (number, look) = watch.now();
        let due = watch.due();
        if let Some(look) = look
            && self.look.as_ref().is_none_or(|(known, _)| *known != number)
        {
            if number > 1 {
                self.gauges.add(look.at, &look.reading.whole);
                self.before.add(&look);
            }
            if self.ending.as_ref().is_some_and(|ending| ending.is_over(&look)) {
                self.ending = None;
            }
            self.look = Some((number, look));
        }
        let soon = Duration::from_millis(60);
        if let Some(due) = due {
            // It takes a moment until it has looked.
            ui.ctx.request_repaint_after(due.saturating_duration_since(Instant::now()) + soon);
        }
        if self.people.is_asking() {
            ui.ctx.request_repaint_after(soon);
        }
    }

    pub fn rows(&self, desktop: &Desktop) -> Vec<Row> {
        let Some((_, look)) = &self.look else { return Vec::new() };
        let called = |id: &str| desktop.programs.called(id).cloned();
        let mut rows = match self.tab {
            0 => programs(look, &called, &desktop.words),
            SUMS => self.spent.as_ref().map(|spent| sums(spent, &called, &desktop.words)).unwrap_or_default(),
            _ => processes(look, &called, &|user| {
                if self.names_users { self.people.name(user) } else { user.to_string() }
            }),
        };
        let order = (self.order, self.is_turned);
        if self.is_tree() {
            return tree(rows, &self.folded, order, &self.wanted);
        }
        arrange(&mut rows, order, &self.wanted);
        rows
    }

    /// The first one of a program is the one that has started the others.
    pub fn first_of(&self, key: &Key) -> Option<Process> {
        let (_, look) = self.look.as_ref()?;
        let all = crate::rows::processes_of(look, key);
        crate::ending::heads(&all).first().or(all.first()).map(|process| (*process).clone())
    }
}
