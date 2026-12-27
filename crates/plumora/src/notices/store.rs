//! The messages that there are, what may happen to them, and what their programs have to hear of it.

use super::marks::{self, Marked};
use super::picture::Small;
use super::rules::Sender;
use super::wire::Note;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// So many messages wait in the list, and so many of one program.
const MOST: usize = 100;
const MOST_OF_ONE: usize = 20;

const MOST_ACTIONS: usize = 6;
const LONGEST_NAME: usize = 100;
/// The word that a program gives its button is sent back to it as it came, so a longer one is no button.
const LONGEST_KEY: usize = 500;

/// The word for a click on the message itself, and that of a line to answer.
pub const DEFAULT: &str = "default";
pub const REPLY: &str = "inline-reply";

/// How the times of the specification begin: nobody has closed it, the person has, the program has.
const EXPIRED: u32 = 1;
const DISMISSED: u32 = 2;
const CLOSED: u32 = 3;
const OTHER: u32 = 4;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Message {
    pub id: u32,
    /// Another one with every change, for all messages together.
    pub turn: u64,
    /// Who has sent it, on the bus.
    pub from: String,
    /// What the program calls itself, and the name of its file.
    pub program: String,
    pub entry: String,
    /// Who that is. It is empty until somebody has looked.
    pub sender: Sender,
    pub title: String,
    pub text: Marked,
    /// The words for the program and those for people, without that for a click on the message itself.
    pub actions: Vec<(String, String)>,
    pub has_default: bool,
    pub has_icons: bool,
    /// The words of the line for an answer and of its button.
    pub reply: Option<(String, String)>,
    pub urgency: u8,
    pub level: Option<u8>,
    pub stays: bool,
    pub passes: bool,
    /// How long it is shown. Nothing is as long as usual, and 0 is until somebody closes it.
    pub lasts: Option<Duration>,
    pub mark: String,
    /// What the program names as a picture: names of icons, or files.
    pub icons: [String; 2],
    pub picture: Option<Arc<Small>>,
    pub icon: Option<PathBuf>,
    pub sound: String,
    pub is_silent: bool,
    /// When it came, in seconds since 1970.
    pub when: u64,
    /// Whether its program can still hear of it.
    pub is_open: bool,
    /// Whether it can be seen, and whether somebody has to look for its picture first or again.
    pub is_ready: bool,
    pub is_undressed: bool,
    pub pops_up: bool,
    pub is_new: bool,
    /// Whether another program has shown it already.
    pub was_shown: bool,
}

/// What the programs have to hear.
#[derive(Clone, Debug, PartialEq)]
pub enum Say {
    Closed(u32, u32),
    Action(u32, String),
    /// Only for the one who asked.
    Reply(u32, String, String),
}

#[derive(Default)]
pub struct Store {
    /// The oldest first.
    list: Vec<Arc<Message>>,
    last_id: u32,
    /// Counts the changes.
    pub turn: u64,
    pub is_quiet: bool,
    limit: Limit,
}

impl Store {
    pub fn all(&self) -> &[Arc<Message>] {
        &self.list
    }

    fn place(&self, id: u32) -> Option<usize> {
        self.list.iter().position(|message| message.id == id)
    }

    pub fn get(&self, id: u32) -> Option<&Arc<Message>> {
        self.place(id).map(|place| &self.list[place])
    }

    /// Changes a message, and remembers that it is another one now.
    fn change(&mut self, id: u32, change: impl FnOnce(&mut Message)) {
        if let Some(place) = self.place(id) {
            change(Arc::make_mut(&mut self.list[place]));
            self.turn += 1;
        }
    }

    fn next_id(&mut self) -> u32 {
        loop {
            self.last_id = self.last_id.checked_add(1).unwrap_or(1);
            if self.place(self.last_id).is_none() {
                return self.last_id;
            }
        }
    }

    /// Takes a message. Returns its number, and what has to be said about others that went for it.
    pub fn take(&mut self, note: &Note, picture: Option<Small>, from: &str, when: u64) -> (u32, Vec<Say>) {
        let mut new = Message::new(note, picture, from, when);
        let is_marked =
            |old: &&Arc<Message>| !new.mark.is_empty() && old.mark == new.mark && old.program == new.program;
        let marked = self.list.iter().find(is_marked).map(|old| old.id);
        let id = if note.replaces != 0 { Some(note.replaces) } else { marked };
        new.id = id.unwrap_or_else(|| self.next_id());
        self.turn += 1;
        new.turn = self.turn;
        let id = new.id;
        let old = self.place(id).filter(|place| self.list[*place].is_ready);
        if let Some(old) = old.map(|place| &self.list[place]) {
            // Until somebody has looked again it looks as before, and does not go away for that.
            (new.sender, new.icon, new.is_ready) = (old.sender.clone(), old.icon.clone(), true);
            let looks =
                |message: &Message| (message.program.clone(), message.entry.clone(), message.icons.clone());
            let is_alike = looks(old) == looks(&new);
            if new.picture.is_none() && is_alike {
                new.picture = old.picture.clone();
            }
            // A bar that only grows does not come again.
            let goes_on = old.level.is_some() && new.level.is_some() && old.title == new.title;
            (new.pops_up, new.is_new) = (old.pops_up, old.is_new || !goes_on);
            new.is_undressed = !(is_alike && goes_on);
        }
        match self.place(id) {
            Some(place) if new.pops_up || !new.is_undressed => self.list[place] = Arc::new(new),
            Some(place) => {
                self.list.remove(place);
                self.list.push(Arc::new(new));
            }
            None => self.list.push(Arc::new(new)),
        }
        (id, self.make_room())
    }

    /// Lets the oldest ones go when there are too many.
    fn make_room(&mut self) -> Vec<Say> {
        let mut said = Vec::new();
        let count = |list: &[Arc<Message>], program: &str| {
            list.iter().filter(|message| message.program == program).count()
        };
        let newest = self.list.last().map(|message| message.program.clone()).unwrap_or_default();
        while count(&self.list, &newest) > MOST_OF_ONE || self.list.len() > MOST {
            let program = if count(&self.list, &newest) > MOST_OF_ONE {
                newest.clone()
            } else {
                let most = self.list.iter().max_by_key(|message| count(&self.list, &message.program));
                most.map(|message| message.program.clone()).unwrap_or_default()
            };
            // One that somebody sees now stays, and one that waits for the person goes last.
            let is_of = |message: &Arc<Message>| message.program == program;
            let is_calm = |message: &Arc<Message>| is_of(message) && message.urgency < 2;
            let find = |wanted: &dyn Fn(&Arc<Message>) -> bool| self.list.iter().position(wanted);
            let place = find(&|message| is_calm(message) && !message.pops_up);
            let Some(place) = place.or_else(|| find(&is_calm)).or_else(|| find(&is_of)) else { break };
            let old = self.list.remove(place);
            if old.is_open {
                said.push(Say::Closed(old.id, OTHER));
            }
        }
        said
    }

    /// The next message for which somebody has to look for a picture, and that does not wait for one.
    pub fn undressed_but(&self, waits: impl Fn(&Message) -> bool) -> Option<Arc<Message>> {
        let all = self.list.iter().filter(|message| message.is_undressed && !waits(message));
        // One that changes again and again does not keep the others waiting.
        all.min_by_key(|message| message.turn).cloned()
    }

    /// Its picture is there, and it can be seen. Not if the program has changed it meanwhile.
    pub fn dress(&mut self, dressed: Message) -> bool {
        let (id, turn) = (dressed.id, dressed.turn);
        if self.get(id).is_none_or(|message| message.turn != turn) {
            return false;
        }
        self.change(id, |message| {
            let (is_open, is_new) = (message.is_open, message.is_new);
            *message = Message { is_open, is_new, is_ready: true, is_undressed: false, ..dressed };
        });
        true
    }

    /// The program or a click has closed it: it is gone from everywhere. Says nothing if there is none.
    fn remove(&mut self, id: u32, why: u32) -> Option<Vec<Say>> {
        let old = self.list.remove(self.place(id)?);
        self.turn += 1;
        Some(if old.is_open { vec![Say::Closed(id, why)] } else { Vec::new() })
    }

    pub fn close(&mut self, id: u32) -> Option<Vec<Say>> {
        self.remove(id, CLOSED)
    }

    pub fn dismiss(&mut self, id: u32) -> Vec<Say> {
        self.remove(id, DISMISSED).unwrap_or_default()
    }

    /// The person does not want to hear from this program.
    pub fn refuse(&mut self, id: u32) -> Vec<Say> {
        self.remove(id, OTHER).unwrap_or_default()
    }

    /// It was shown long enough, or was never to pop up. In the list its buttons go on working.
    pub fn rest(&mut self, id: u32) -> Vec<Say> {
        let Some(message) = self.get(id).cloned() else { return Vec::new() };
        if message.passes {
            return self.remove(id, EXPIRED).unwrap_or_default();
        }
        let is_over =
            message.is_open && !(message.can_answer() && message.lasts.is_none_or(|time| time.is_zero()));
        self.change(id, |message| {
            message.pops_up = false;
            message.is_open &= !is_over;
        });
        if is_over { vec![Say::Closed(id, EXPIRED)] } else { Vec::new() }
    }

    /// Somebody has clicked on a button, or on the message itself.
    pub fn act(&mut self, id: u32, key: &str) -> Vec<Say> {
        let Some(message) = self.get(id).cloned() else { return Vec::new() };
        let is_known = if key == DEFAULT {
            message.has_default
        } else {
            message.actions.iter().any(|(known, _)| known == key)
        };
        let mut said = Vec::new();
        if is_known && message.is_open {
            said.push(Say::Action(id, key.to_string()));
        }
        if !message.stays {
            said.extend(self.dismiss(id));
        }
        said
    }

    pub fn answer(&mut self, id: u32, text: &str) -> Vec<Say> {
        let Some(message) =
            self.get(id).filter(|message| message.is_open && message.reply.is_some()).cloned()
        else {
            return Vec::new();
        };
        let mut said = vec![Say::Reply(id, text.to_string(), message.from.clone())];
        if !message.stays {
            said.extend(self.dismiss(id));
        }
        said
    }

    /// All messages of a program go, or all that there are.
    pub fn clear(&mut self, key: Option<&str>) -> Vec<Say> {
        let is_one = |message: &&Arc<Message>| key.is_none_or(|key| message.sender.key == key);
        let gone: Vec<u32> = self.list.iter().filter(is_one).map(|message| message.id).collect();
        gone.into_iter().flat_map(|id| self.dismiss(id)).collect()
    }

    /// A program has left the bus. What it has said stays, but nobody can answer it.
    pub fn left(&mut self, from: &str) -> bool {
        let is_its = |message: &&Arc<Message>| message.is_open && message.from == from;
        let ids: Vec<u32> = self.list.iter().filter(is_its).map(|message| message.id).collect();
        for id in &ids {
            self.change(*id, |message| message.is_open = false);
        }
        !ids.is_empty()
    }

    /// The person has seen those of a program, or all.
    pub fn see(&mut self, key: Option<&str>) {
        for message in &mut self.list {
            if message.is_new && message.is_ready && key.is_none_or(|key| message.sender.key == key) {
                Arc::make_mut(message).is_new = false;
                self.turn += 1;
            }
        }
    }

    /// Whether another one may pop up and make a sound now.
    pub fn may_pop_up(&mut self, program: &str, now: Instant) -> bool {
        self.limit.may(program, now)
    }

    /// A message that another program has shown before this one was there.
    pub fn take_over(&mut self, id: u32, is_open: bool) {
        self.change(id, |message| (message.is_open, message.was_shown) = (is_open, !is_open));
    }

    /// Puts back what was there before the desktop started again.
    pub fn put_back(&mut self, list: Vec<Message>, last_id: u32) {
        for mut message in list {
            if self.place(message.id).is_none() {
                self.turn += 1;
                message.turn = self.turn;
                self.list.push(Arc::new(message));
            }
        }
        self.list.sort_by_key(|message| message.when);
        self.last_id = self.last_id.max(last_id);
    }

    pub fn last_id(&self) -> u32 {
        self.last_id
    }
}

impl Message {
    fn new(note: &Note, picture: Option<Small>, from: &str, when: u64) -> Self {
        let name = |text: &str| marks::line(text, LONGEST_NAME);
        let has_key = |key: &str| note.actions.iter().any(|(known, _)| *known == key);
        let is_button = |(key, name): &&(&str, &str)| {
            *key != DEFAULT && *key != REPLY && key.len() <= LONGEST_KEY && !name.is_empty()
        };
        let actions = note.actions.iter().filter(is_button).take(MOST_ACTIONS);
        let words = note.actions.iter().find(|(key, _)| *key == REPLY).map(|(_, name)| *name);
        let button = if note.reply_button.is_empty() { words.unwrap_or_default() } else { note.reply_button };
        // The name of an icon or a file is as it is, or it is none.
        let named = |text: &str| if text.len() <= 4_096 { text.to_string() } else { String::new() };
        Self {
            from: from.to_string(),
            program: name(note.program),
            entry: name(note.entry.strip_suffix(".desktop").unwrap_or(note.entry)),
            title: marks::title(note.title),
            text: marks::read(note.text),
            actions: actions.map(|(key, text)| (key.to_string(), name(text))).collect(),
            has_default: has_key(DEFAULT),
            has_icons: note.has_icons,
            reply: words.map(|_| (name(note.reply_hint), name(button))),
            urgency: note.urgency.unwrap_or(1),
            level: note.level.map(|level| level.clamp(0, 100) as u8),
            stays: note.stays,
            passes: note.passes,
            lasts: u64::try_from(note.expires).ok().map(Duration::from_millis),
            mark: name(note.mark),
            icons: [named(note.picture_file), named(note.icon)],
            picture: picture.map(Arc::new),
            sound: name(note.sound),
            is_silent: note.is_silent,
            when,
            is_open: true,
            is_new: true,
            is_undressed: true,
            ..Default::default()
        }
    }

    /// Whether the desktop itself wants an answer, such as whether a device may come in.
    pub fn is_question(&self) -> bool {
        self.sender.key == super::dress::OUR_KEY && !self.actions.is_empty()
    }

    /// Whether there is anything that its program wants to hear.
    pub fn can_answer(&self) -> bool {
        self.has_default || !self.actions.is_empty() || self.reply.is_some()
    }

    /// How long it is shown when that is usually so many seconds. Nothing is until somebody closes it.
    pub fn time(&self, usual: u32) -> Option<Duration> {
        /// To read a few words takes as long as this, whatever the program thinks.
        const SHORTEST: Duration = Duration::from_secs(2);
        match self.lasts {
            _ if self.urgency == 2 && self.lasts.is_none_or(|time| time.is_zero()) => None,
            Some(time) if time.is_zero() => None,
            Some(time) => Some(time.max(SHORTEST)),
            None => Some(Duration::from_secs(usual.into())),
        }
    }
}

/// Lets a few messages pop up at once, and after them one from time to time. The others wait in the list.
#[derive(Default)]
pub(super) struct Limit {
    all: Pail,
    programs: Vec<(String, Pail)>,
}

/// Becomes full with every message, and empty with the time.
#[derive(Clone, Copy, Default)]
struct Pail {
    filled: f32,
    since: Option<Instant>,
}

impl Pail {
    fn sink(&mut self, now: Instant, every_second: f32) {
        let time =
            self.since.replace(now).map_or(0.0, |since| now.saturating_duration_since(since).as_secs_f32());
        self.filled = (self.filled - time * every_second).max(0.0);
    }
}

impl Limit {
    pub(super) fn may(&mut self, program: &str, now: Instant) -> bool {
        const AT_ONCE: f32 = 12.0;
        const OF_ONE: f32 = 6.0;
        self.all.sink(now, 2.0);
        self.programs.iter_mut().for_each(|(_, pail)| pail.sink(now, 1.0));
        self.programs.retain(|(_, pail)| pail.filled > 0.0);
        let of_one = self.programs.iter().position(|(name, _)| name == program);
        let filled = of_one.map_or(0.0, |place| self.programs[place].1.filled);
        if self.all.filled + 1.0 > AT_ONCE || filled + 1.0 > OF_ONE {
            return false;
        }
        self.all.filled += 1.0;
        match of_one {
            Some(place) => self.programs[place].1.filled += 1.0,
            None => self.programs.push((program.to_string(), Pail { filled: 1.0, since: Some(now) })),
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(title: &'static str) -> Note<'static> {
        Note { program: "Mail", title, expires: -1, ..Default::default() }
    }

    impl Store {
        fn undressed(&self) -> Option<Arc<Message>> {
            self.undressed_but(|_| false)
        }

        /// Takes a message and makes it pop up, as the thread for the pictures does.
        fn show(&mut self, note: &Note) -> u32 {
            let (id, _) = self.take(note, None, ":1.5", 100);
            while let Some(message) = self.undressed() {
                let sender = Sender { key: message.program.to_lowercase(), ..Default::default() };
                assert!(self.dress(Message { sender, pops_up: true, ..(*message).clone() }));
            }
            id
        }
    }

    #[test]
    fn a_message_without_buttons_is_over_when_it_was_shown() {
        let mut store = Store::default();
        let id = store.show(&note("a"));
        assert_eq!(store.rest(id), [Say::Closed(id, EXPIRED)]);
        // It is still in the list, and says nothing twice.
        let message = store.get(id).unwrap();
        assert!(!message.pops_up && !message.is_open && message.is_new);
        assert!(store.rest(id).is_empty() && store.dismiss(id).is_empty() && store.all().is_empty());
        let id = store.show(&Note { passes: true, ..note("a") });
        assert_eq!(store.rest(id), [Say::Closed(id, EXPIRED)]);
        assert!(store.all().is_empty());
    }

    #[test]
    fn buttons_work_in_the_list() {
        let mut store = Store::default();
        let actions = || vec![(DEFAULT, "Open"), ("later", "Later")];
        let id = store.show(&Note { actions: actions(), ..note("a") });
        assert!(store.rest(id).is_empty() && store.get(id).unwrap().is_open);
        assert_eq!(store.act(id, "later"), [Say::Action(id, "later".into()), Say::Closed(id, DISMISSED)]);
        // One that stays can be used again, and one whose program is gone tells nobody.
        let id = store.show(&Note { actions: actions(), stays: true, ..note("a") });
        assert_eq!(store.act(id, "nothing"), []);
        assert_eq!(store.act(id, DEFAULT), [Say::Action(id, DEFAULT.into())]);
        assert!(store.left(":1.5") && !store.left(":1.5"));
        assert_eq!(store.act(id, DEFAULT), []);
        // The program has said how long.
        let id = store.show(&Note { actions: actions(), expires: 5_000, ..note("a") });
        assert_eq!(store.rest(id), [Say::Closed(id, EXPIRED)]);
        assert!(store.act(id, "later").is_empty() && store.get(id).is_none());
    }

    #[test]
    fn an_answer_goes_to_the_one_who_asked() {
        let mut store = Store::default();
        let id = store.show(&Note { actions: vec![(REPLY, "Answer")], reply_hint: "Write", ..note("a") });
        assert_eq!(store.get(id).unwrap().reply, Some(("Write".into(), "Answer".into())));
        let said = store.answer(id, "yes");
        assert_eq!(said, [Say::Reply(id, "yes".into(), ":1.5".into()), Say::Closed(id, DISMISSED)]);
        let id = store.show(&note("a"));
        assert!(store.answer(id, "yes").is_empty() && store.get(id).is_some());
    }

    #[test]
    fn one_message_takes_the_place_of_another() {
        let mut store = Store::default();
        let bar = |level| Note { level: Some(level), ..note("Copying") };
        let id = store.show(&bar(1));
        let again = |level| Note { replaces: id, ..bar(level) };
        assert_eq!(store.take(&again(2), None, ":1.5", 100).0, id);
        assert!(store.undressed().is_none() && store.get(id).unwrap().level == Some(2));
        // It was shown long enough: that it goes on is no news, but another title is.
        store.rest(id);
        store.take(&again(3), None, ":1.5", 100);
        assert!(store.undressed().is_none() && !store.get(id).unwrap().pops_up);
        store.take(&Note { title: "Done", ..again(100) }, None, ":1.5", 100);
        assert!(store.undressed().is_some() && store.get(id).unwrap().is_ready);
        assert_eq!((store.all().len(), store.get(id).unwrap().level), (1, Some(100)));
        // The same mark, and a number that nobody knows.
        let first = store.show(&Note { mark: "volume", ..note("a") });
        assert_eq!(store.show(&Note { mark: "volume", ..note("b") }), first);
        assert_ne!(store.show(&Note { mark: "volume", program: "Other", ..note("b") }), first);
        assert_eq!(store.show(&Note { replaces: 9_000, ..note("c") }), 9_000);
        assert_eq!(store.close(9_000), Some(vec![Say::Closed(9_000, CLOSED)]));
        assert_eq!(store.close(9_000), None);
    }

    #[test]
    fn a_picture_that_comes_late_is_not_for_another_message() {
        let mut store = Store::default();
        let (id, _) = store.take(&note("a"), None, ":1.5", 100);
        let old = store.undressed().unwrap();
        store.take(&Note { replaces: id, ..note("b") }, None, ":1.5", 100);
        assert!(!store.dress((*old).clone()));
        assert_eq!(store.undressed().unwrap().title, "b");
    }

    #[test]
    fn a_flood_leaves_room_for_the_others() {
        let mut store = Store::default();
        let id = store.show(&note("important"));
        let mut said = 0;
        for number in 0..10_000_u32 {
            let program = ["Flood", "Other"][(number % 100 == 0) as usize];
            said += store.take(&Note { program, ..note("a") }, None, ":1.9", 100).1.len();
        }
        assert!(store.get(id).is_some());
        assert_eq!(store.all().len(), 1 + 2 * MOST_OF_ONE);
        assert_eq!(said, 10_000 - 2 * MOST_OF_ONE);
        for number in 0..1_000 {
            store.take(&Note { program: &number.to_string(), ..note("a") }, None, ":1.9", 100);
        }
        assert_eq!(store.all().len(), MOST);
        // What somebody sees now does not vanish below more of the same.
        let id = store.show(&Note { program: "Flood", ..note("seen") });
        store.change(id, |message| message.pops_up = true);
        for _ in 0..1_000 {
            store.take(&Note { program: "Flood", ..note("a") }, None, ":1.9", 100);
        }
        assert!(store.get(id).is_some());
        // Numbers begin again after the last one.
        store.last_id = u32::MAX;
        assert!(store.show(&note("a")) > 0);
    }

    #[test]
    fn only_a_few_pop_up_at_once() {
        let (mut store, now) = (Store::default(), Instant::now());
        let mut count =
            |program: &str, at: Instant| (0..100).filter(|_| store.may_pop_up(program, at)).count();
        assert_eq!([count("a", now), count("b", now), count("c", now)], [6, 6, 0]);
        assert_eq!(count("a", now + Duration::from_secs(1)), 1);
        assert_eq!(count("c", now + Duration::from_secs(60)), 6);
    }

    #[test]
    fn each_message_has_its_time() {
        let time = |urgency: Option<u8>, expires: i32| {
            Message::new(&Note { urgency, expires, ..note("a") }, None, "", 0)
                .time(6)
                .map(|time| time.as_secs())
        };
        assert_eq!(
            [time(None, -1), time(None, 0), time(None, 9_000), time(None, 1)],
            [Some(6), None, Some(9), Some(2)]
        );
        assert_eq!([time(Some(2), -1), time(Some(2), 0), time(Some(2), 9_000)], [None, None, Some(9)]);
    }

    #[test]
    fn a_program_and_all_are_cleared_and_seen() {
        let mut store = Store::default();
        let (mail, game) = (store.show(&note("a")), store.show(&Note { program: "Game", ..note("a") }));
        store.see(Some("mail"));
        assert!(!store.get(mail).unwrap().is_new && store.get(game).unwrap().is_new);
        assert_eq!(store.clear(Some("mail")), [Say::Closed(mail, DISMISSED)]);
        assert_eq!(store.clear(None), [Say::Closed(game, DISMISSED)]);
        assert!(store.all().is_empty());
    }
}
