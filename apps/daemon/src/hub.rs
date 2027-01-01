//! Everybody who talks with the daemon, and how everything is.

use std::collections::BTreeMap;
use std::io::{self, Write};
use std::net::Shutdown;
use std::os::unix::net::{UnixListener, UnixStream};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::thread;

use plumora_base::complain;
use plumora_link::{Act, Ask, Cast, Lines, State, Told, Topic, VERSION, line};

/// So many lines may wait for somebody. One who does not read is left behind, and the others do not notice.
const MOST: usize = 256;

#[derive(Default)]
pub struct Hub(Mutex<Inside>, OnceLock<Box<dyn Fn(bool) + Send + Sync>>);

#[derive(Default)]
struct Inside {
    states: BTreeMap<Topic, State>,
    /// By a number that is never used again.
    listeners: BTreeMap<u64, Listener>,
    last: u64,
    /// What is shown to others now, by whom.
    casts: BTreeMap<u64, Cast>,
}

struct Listener {
    topics: Vec<Topic>,
    lines: SyncSender<Arc<str>>,
    socket: UnixStream,
}

impl Listener {
    fn tell(&self, line: &Arc<str>) {
        if self.lines.try_send(Arc::clone(line)).is_err() {
            // Then its thread that reads ends, and takes it out of the list. If it has gone already, all the better.
            let _ = self.socket.shutdown(Shutdown::Both);
        }
    }
}

impl Hub {
    /// Hears whether anything is shown to others.
    pub fn on_casts(&self, hear: impl Fn(bool) + Send + Sync + 'static) {
        // There is only one who wants to know it.
        let _ = self.1.set(Box::new(hear));
    }

    fn inside(&self) -> MutexGuard<'_, Inside> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Tells everybody who wants to know, if it is new.
    pub fn tell(&self, state: State) {
        let mut inside = self.inside();
        let topic = state.topic();
        if inside.states.get(&topic) == Some(&state) {
            return;
        }
        // Some states are long, and often nobody follows them.
        let mut text: Option<Arc<str>> = None;
        for listener in inside.listeners.values().filter(|it| it.topics.contains(&topic)) {
            listener.tell(text.get_or_insert_with(|| line(&Told::State(state.clone())).into()));
        }
        inside.states.insert(topic, state);
    }

    /// Tells those who follow, and forgets it. Says whether there is anybody.
    pub fn pass(&self, state: &State) -> bool {
        let (inside, topic) = (self.inside(), state.topic());
        let text: Arc<str> = line(&Told::State(state.clone())).into();
        inside.listeners.values().filter(|it| it.topics.contains(&topic)).map(|it| it.tell(&text)).count() > 0
    }

    /// Runs as long as the daemon.
    pub fn serve(
        self: &Arc<Self>,
        listener: &UnixListener,
        act: impl Fn(Act) -> Result<(), String> + Send + Sync + 'static,
    ) -> io::Result<()> {
        self.look_for_casts();
        let act = Arc::new(act);
        for socket in listener.incoming() {
            let (hub, act) = (Arc::clone(self), Arc::clone(&act));
            let socket = match socket {
                Ok(socket) => socket,
                Err(error) => {
                    // Such as too many open files: somebody has to go first.
                    complain!("plumora-daemon: {error}");
                    thread::sleep(std::time::Duration::from_millis(100));
                    continue;
                }
            };
            thread::spawn(move || {
                // Whoever goes away is no news.
                let _ = hub.talk(&socket, &*act);
            });
        }
        Ok(())
    }

    fn talk(&self, socket: &UnixStream, act: &dyn Fn(Act) -> Result<(), String>) -> io::Result<()> {
        let (sender, receiver) = sync_channel(MOST);
        let (writer, other) = (socket.try_clone()?, socket.try_clone()?);
        thread::spawn(move || write(writer, &receiver));
        let own = {
            let mut inside = self.inside();
            inside.last += 1;
            let own = inside.last;
            inside.listeners.insert(own, Listener { topics: Vec::new(), lines: sender, socket: other });
            own
        };
        let ended = self.listen(own, socket, act);
        {
            let mut inside = self.inside();
            inside.listeners.remove(&own);
            inside.casts.remove(&own);
        }
        self.look_for_casts();
        self.look_for_tracers();
        ended
    }

    fn listen(&self, own: u64, socket: &UnixStream, act: &dyn Fn(Act) -> Result<(), String>) -> io::Result<()> {
        let mut lines = Lines::default();
        loop {
            for ask in lines.read(socket)? {
                match ask {
                    Ask::Hello(version) => {
                        self.answer(own, &Told::Hello(VERSION));
                        if version != VERSION {
                            // It hears the version and then the end.
                            return socket.shutdown(Shutdown::Read);
                        }
                    }
                    Ask::Follow(topics) => {
                        self.follow(own, topics);
                        self.look_for_tracers();
                    }
                    Ask::Cast(cast) => {
                        self.inside().casts.insert(own, cast);
                        self.look_for_casts();
                    }
                    Ask::Act(number, what) => self.answer(own, &Told::Answer(number, act(what))),
                }
            }
        }
    }

    fn answer(&self, own: u64, told: &Told) {
        if let Some(listener) = self.inside().listeners.get(&own) {
            listener.tell(&line(told).into());
        }
    }

    fn follow(&self, own: u64, topics: Vec<Topic>) {
        let mut inside = self.inside();
        let Inside { states, listeners, .. } = &mut *inside;
        let Some(listener) = listeners.get_mut(&own) else { return };
        // What it follows already it knows.
        let new = topics.iter().filter(|topic| !listener.topics.contains(topic));
        for state in new.filter_map(|topic| states.get(topic)) {
            listener.tell(&line(&Told::State(state.clone())).into());
        }
        listener.topics = topics;
    }

    /// What is shown to others ends with whoever shows it, also when that one crashes.
    fn look_for_casts(&self) {
        let all: Vec<Cast> = self.inside().casts.values().cloned().collect();
        if let Some(hear) = self.1.get() {
            hear(!all.is_empty());
        }
        self.tell(State::Casts(all));
    }

    /// The programs measure their pictures only while somebody follows them.
    fn look_for_tracers(&self) {
        let is_traced = self.inside().listeners.values().any(|it| it.topics.contains(&Topic::Frames));
        self.tell(State::Traced(is_traced));
    }
}

/// Ends when the listener is no longer in the list, after the last line.
fn write(mut socket: UnixStream, lines: &Receiver<Arc<str>>) {
    for line in lines {
        if socket.write_all(line.as_bytes()).is_err() {
            break;
        }
    }
    let _ = socket.shutdown(Shutdown::Both);
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::os::unix::net::UnixStream;
    use std::sync::Arc;
    use std::thread;
    use std::time::Duration;

    use plumora_link::{Ask, Cast, CastKind, Lines, State, Told, Topic, line};

    use super::{Hub, MOST};

    fn join(hub: &Arc<Hub>) -> UnixStream {
        let (mut ours, theirs) = UnixStream::pair().unwrap();
        let hub = Arc::clone(hub);
        thread::spawn(move || hub.talk(&theirs, &|_| Ok(())));
        ours.write_all(line(&Ask::Follow(vec![Topic::Settings])).as_bytes()).unwrap();
        // The first state says that it is in the list.
        assert_ne!(ours.read(&mut [0; 1024]).unwrap(), 0);
        ours
    }

    #[test]
    fn what_is_passed_on_says_whether_anybody_hears_it() {
        let hub = Arc::new(Hub::default());
        assert!(!hub.pass(&State::Settings(String::new())));
        hub.tell(State::Settings(String::new()));
        let _listener = join(&hub);
        assert!(hub.pass(&State::Settings("a = 1".into())));
        assert!(!hub.pass(&State::Page("sound".into())));
    }

    #[test]
    fn who_wants_to_know_more_hears_only_what_is_new() {
        let hub = Arc::new(Hub::default());
        hub.tell(State::Settings("a = 1".into()));
        hub.tell(State::Menu(None));
        let mut listener = join(&hub);
        let mut follow = |all: &[&[Topic]]| {
            let asks: String = all.iter().map(|topics| line(&Ask::Follow(topics.to_vec()))).collect();
            listener.write_all(asks.as_bytes()).unwrap();
            Lines::default().read::<Told>(&listener).unwrap()
        };
        let menu = [Told::State(State::Menu(None))];
        assert_eq!(follow(&[&[Topic::Settings, Topic::Menu]]), menu);
        assert_eq!(follow(&[&[Topic::Settings], &[Topic::Settings, Topic::Menu]]), menu);
    }

    #[test]
    fn what_is_shown_to_others_ends_with_whoever_shows_it() {
        let hub = Arc::new(Hub::default());
        hub.tell(State::Settings(String::new()));
        let mut shows = join(&hub);
        let cast = |what: &str| Cast {
            number: 7,
            kind: CastKind::Shows,
            who: "Meet".into(),
            what: vec![what.into()],
            since: 0,
        };
        let now = |wanted: &[Cast]| {
            for _ in 0..200 {
                let is = hub.inside().states.get(&Topic::Casts).cloned();
                if is == Some(State::Casts(wanted.to_vec())) {
                    return;
                }
                thread::sleep(Duration::from_millis(10));
            }
            panic!("it does not become {wanted:?}");
        };
        for what in ["DP-1", "Notes"] {
            shows.write_all(line(&Ask::Cast(cast(what))).as_bytes()).unwrap();
            now(&[cast(what)]);
        }
        drop(shows);
        now(&[]);
    }

    #[test]
    fn who_does_not_listen_is_left_behind() {
        let hub = Arc::new(Hub::default());
        hub.tell(State::Settings(String::new()));
        let (mut deaf, good) = (join(&hub), join(&hub));
        let count = 4 * MOST;
        let text = |number: usize| format!("{number:<40000}");
        let mut lines = Lines::default();
        for number in 0..count {
            hub.tell(State::Settings(text(number)));
            let mut heard: Vec<Told> = Vec::new();
            while heard.is_empty() {
                heard = lines.read(&good).unwrap();
            }
            assert_eq!(heard, [Told::State(State::Settings(text(number)))]);
        }
        let (mut all, mut part) = (0, [0; 65536]);
        while let Ok(more @ 1..) = deaf.read(&mut part) {
            all += more;
        }
        assert!(all < count * 40_000, "it was not left behind");
        assert_eq!(hub.inside().listeners.len(), 1);
    }
}
