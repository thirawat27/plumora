//! Work that waits for something else, such as another program, away from the thread that draws.

use crate::shell::Shell;
use std::collections::{HashMap, VecDeque};
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard};

/// What the shell does with an answer, when it draws nothing.
type News = Box<dyn FnOnce(&mut Shell) + Send>;
type Job = Box<dyn FnOnce() + Send>;

/// The work that is about the same thing, one after the other. What waits there while another one is
/// done gives way to what comes later: of a slider only the newest value counts. A change stays.
#[derive(Default)]
struct Lane {
    /// How often somebody has asked for something here.
    turn: u64,
    is_busy: bool,
    /// Each with whether it stays when something else comes.
    waiting: VecDeque<(bool, Job)>,
}

/// The lane and the turn of news that are always told.
const ALWAYS: (String, u64) = (String::new(), 0);

type Lanes = Arc<Mutex<HashMap<String, Lane>>>;

pub struct Worker {
    lanes: Lanes,
    sender: Sender<(String, u64, News)>,
    news: Receiver<(String, u64, News)>,
    /// One byte goes through it with every answer, because the desktop waits for files.
    bell: Option<(Arc<UnixStream>, UnixStream)>,
}

impl Default for Worker {
    fn default() -> Self {
        let bell = UnixStream::pair().and_then(|(button, bell)| {
            button.set_nonblocking(true)?;
            bell.set_nonblocking(true)?;
            Ok((Arc::new(button), bell))
        });
        let bell = bell.inspect_err(|error| eprintln!("answers of programs are seen late: {error}")).ok();
        let (sender, news) = channel();
        Self { lanes: Lanes::default(), sender, news, bell }
    }
}

/// For a service that goes on all the time, and tells the shell something whenever there is something new.
#[derive(Clone)]
pub struct Teller {
    sender: Sender<(String, u64, News)>,
    button: Option<Arc<UnixStream>>,
}

impl Teller {
    /// Says whether the desktop is still there.
    pub fn tell(&self, news: impl FnOnce(&mut Shell) + Send + 'static) -> bool {
        let (lane, turn) = ALWAYS;
        self.send(lane, turn, Box::new(news))
    }

    fn send(&self, lane: String, turn: u64, news: News) -> bool {
        let is_heard = self.sender.send((lane, turn, news)).is_ok();
        // A bell that is full rings already.
        _ = self.button.as_deref().map(|mut button| button.write(&[1]));
        is_heard
    }
}

fn open(lanes: &Lanes) -> MutexGuard<'_, HashMap<String, Lane>> {
    lanes.lock().unwrap_or_else(|error| error.into_inner())
}

impl Worker {
    /// Does something in its lane, and then tells the shell. An answer that is older than the last
    /// question in the lane is not told.
    pub fn ask<T: Send + 'static>(
        &self,
        lane: &str,
        work: impl FnOnce() -> T + Send + 'static,
        tell: impl FnOnce(&mut Shell, T) + Send + 'static,
    ) {
        let turn = {
            let mut lanes = open(&self.lanes);
            let known = lanes.entry(lane.to_string()).or_default();
            known.turn += 1;
            known.turn
        };
        self.begin(lane, false, self.job((lane.to_string(), turn), work, tell));
    }

    /// Changes something, in the same lane as the questions about it. Each of them is done and told, also if
    /// more was asked since then: they are not values of one thing.
    pub fn change<T: Send + 'static>(
        &self,
        lane: &str,
        work: impl FnOnce() -> T + Send + 'static,
        tell: impl FnOnce(&mut Shell, T) + Send + 'static,
    ) {
        self.begin(lane, true, self.job(ALWAYS, work, tell));
    }

    /// Work that tells its answer.
    fn job<T: Send + 'static>(
        &self,
        (lane, turn): (String, u64),
        work: impl FnOnce() -> T + Send + 'static,
        tell: impl FnOnce(&mut Shell, T) + Send + 'static,
    ) -> Job {
        let teller = self.teller();
        Box::new(move || {
            let answer = work();
            // The desktop has ended if nobody listens.
            teller.send(lane, turn, Box::new(move |shell| tell(shell, answer)));
        })
    }

    fn begin(&self, lane: &str, stays: bool, job: Job) {
        let mut lanes = open(&self.lanes);
        let known = lanes.entry(lane.to_string()).or_default();
        if known.is_busy {
            // Only what comes later of the same kind makes a question old, and not a change.
            if !stays {
                known.waiting.retain(|(stays, _)| *stays);
            }
            known.waiting.push_back((stays, job));
            return;
        }
        known.is_busy = true;
        let (lanes, lane) = (self.lanes.clone(), lane.to_string());
        std::thread::spawn(move || {
            let mut next = Some(job);
            while let Some(job) = next {
                // One that fails has said why. The lane is not closed because of it.
                _ = catch_unwind(AssertUnwindSafe(job));
                let mut lanes = open(&lanes);
                let known = lanes.entry(lane.clone()).or_default();
                next = known.waiting.pop_front().map(|(_, job)| job);
                known.is_busy = next.is_some();
            }
        });
    }

    /// Does something of which nobody needs to hear.
    pub fn tell(&self, lane: &str, work: impl FnOnce() + Send + 'static) {
        self.ask(lane, work, |_, ()| {});
    }

    /// Everything that is told with it arrives, in the same order.
    pub fn teller(&self) -> Teller {
        Teller { sender: self.sender.clone(), button: self.bell.as_ref().map(|(button, _)| button.clone()) }
    }

    /// Whether something is still done in a lane.
    pub fn is_busy(&self, lane: &str) -> bool {
        open(&self.lanes).get(lane).is_some_and(|lane| lane.is_busy)
    }

    /// What was asked in this lane is known better now.
    pub fn forget(&self, lane: &str) {
        if let Some(lane) = open(&self.lanes).get_mut(lane) {
            lane.turn += 1;
        }
    }

    /// The file that can be read when there is something new.
    pub fn bell(&self) -> Option<&UnixStream> {
        self.bell.as_ref().map(|(_, bell)| bell)
    }

    fn news(&self) -> Vec<News> {
        if let Some(mut bell) = self.bell() {
            let mut rung = [0; 64];
            while bell.read(&mut rung).is_ok_and(|count| count == rung.len()) {}
        }
        let lanes = open(&self.lanes);
        let is_new =
            |lane: &str, turn: u64| lane.is_empty() || lanes.get(lane).is_some_and(|lane| lane.turn == turn);
        self.news.try_iter().filter(|(lane, turn, _)| is_new(lane, *turn)).map(|(.., news)| news).collect()
    }
}

impl Shell {
    /// Takes over what the worker has found out. Whether there was something.
    pub fn hear(&mut self) -> bool {
        let news = self.worker.news();
        let is_new = !news.is_empty();
        news.into_iter().for_each(|news| news(self));
        is_new
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// Waits until nothing is done in a lane.
    fn wait(worker: &Worker, lane: &str) {
        for _ in 0..500 {
            if !worker.is_busy(lane) {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("{lane} never ends");
    }

    #[test]
    fn only_the_newest_value_of_a_slider_is_sent() {
        let worker = Worker::default();
        let done = Arc::new(Mutex::new(Vec::new()));
        let (open_gate, gate) = channel::<()>();
        let (begun, has_begun) = channel::<()>();
        let list = done.clone();
        worker.tell("volume", move || {
            begun.send(()).unwrap();
            gate.recv().unwrap();
            list.lock().unwrap().push(0);
        });
        has_begun.recv().unwrap();
        for value in 1..100 {
            let list = done.clone();
            worker.tell("volume", move || list.lock().unwrap().push(value));
        }
        // Another lane does not wait for this one.
        worker.tell("light", || {});
        wait(&worker, "light");
        open_gate.send(()).unwrap();
        wait(&worker, "volume");
        assert_eq!(*done.lock().unwrap(), [0, 99]);
    }

    #[test]
    fn a_job_that_fails_does_not_stop_the_others() {
        let mut shell = Shell::default();
        let (open_gate, gate) = channel::<()>();
        shell.worker.tell("look", move || {
            gate.recv().unwrap();
            panic!("this is a part of the test");
        });
        shell.worker.ask("look", || true, |shell, dark| shell.dark = dark);
        open_gate.send(()).unwrap();
        wait(&shell.worker, "look");
        assert!(shell.hear() && shell.dark);
    }

    #[test]
    fn an_old_answer_is_not_told() {
        let mut shell = Shell::default();
        let answer = |shell: &Shell, dark: bool| {
            shell.worker.ask("look", move || dark, |shell, dark| shell.dark = dark);
            wait(&shell.worker, "look");
        };
        answer(&shell, true);
        assert!(shell.hear() && shell.dark);
        assert!(!shell.hear());
        answer(&shell, false);
        shell.worker.forget("look");
        assert!(!shell.hear() && shell.dark);
    }

    #[test]
    fn a_service_is_heard_without_a_question() {
        let mut shell = Shell::default();
        let teller = shell.worker.teller();
        std::thread::spawn(move || teller.tell(|shell| shell.dark = true)).join().unwrap();
        let mut bell = shell.worker.bell().unwrap().try_clone().unwrap();
        assert!(bell.read(&mut [0; 1]).is_ok());
        assert!(shell.hear() && shell.dark);
        assert!(!shell.hear());
    }

    #[test]
    fn a_service_tells_everything_in_its_order() {
        let mut shell = Shell::default();
        let teller = shell.worker.teller();
        std::thread::spawn(move || {
            (1..=5).for_each(|here| _ = teller.tell(move |shell| shell.here += here * here))
        })
        .join()
        .unwrap();
        assert!(shell.worker.bell().unwrap().read(&mut [0; 1]).is_ok());
        assert!(shell.hear());
        assert_eq!(shell.here, 55);
    }

    #[test]
    fn a_thread_that_stays_can_tell_something_again_and_again() {
        let mut shell = Shell::default();
        let teller = shell.worker.teller();
        std::thread::spawn(move || (0..3).for_each(|_| _ = teller.tell(|shell| shell.here += 1)))
            .join()
            .unwrap();
        assert!(shell.hear() && shell.here == 3);
    }

    #[test]
    fn a_thread_hears_that_the_desktop_has_ended() {
        let mut shell = Shell::default();
        let teller = shell.worker.teller();
        assert!(teller.tell(|shell| shell.here += 1) && teller.tell(|shell| shell.here += 1));
        assert!(shell.hear() && shell.here == 2);
        drop(shell);
        assert!(!teller.tell(|_| {}));
    }

    #[test]
    fn the_bell_rings_for_an_answer() {
        let mut shell = Shell::default();
        shell.worker.tell("look", || {});
        wait(&shell.worker, "look");
        let mut bell = shell.worker.bell().unwrap().try_clone().unwrap();
        let mut rung = [0; 1];
        assert!(bell.read(&mut rung).is_ok());
        shell.worker.tell("look", || {});
        wait(&shell.worker, "look");
        shell.hear();
        assert!(bell.read(&mut rung).is_err());
    }

    #[test]
    fn a_change_does_not_give_way_to_the_next_one() {
        let mut shell = Shell::default();
        let done = Arc::new(Mutex::new(Vec::new()));
        let (open_gate, gate) = channel::<()>();
        shell.worker.tell("launcher", move || gate.recv().unwrap());
        for value in 1..=3 {
            let list = done.clone();
            let change = move || list.lock().unwrap().push(value);
            shell.worker.change("launcher", change, |shell, ()| shell.here += 1);
            // A question about it comes after it, and only the last one counts.
            let list = done.clone();
            shell.worker.tell("launcher", move || list.lock().unwrap().push(value * 10));
        }
        open_gate.send(()).unwrap();
        wait(&shell.worker, "launcher");
        assert_eq!(*done.lock().unwrap(), [1, 2, 3, 30]);
        assert!(shell.hear() && shell.here == 3);
    }

    #[test]
    fn a_change_does_not_push_out_a_question() {
        let mut shell = Shell::default();
        let (open_gate, gate) = channel::<()>();
        shell.worker.ask("look", move || gate.recv().unwrap(), |_, ()| {});
        shell.worker.ask("look", || true, |shell, dark| shell.dark = dark);
        shell.worker.change("look", || 7, |shell, here| shell.here = here);
        open_gate.send(()).unwrap();
        wait(&shell.worker, "look");
        assert!(shell.hear());
        // Nobody has asked anything else since then, so that its answer still counts.
        assert_eq!((shell.dark, shell.here), (true, 7));
    }
}
