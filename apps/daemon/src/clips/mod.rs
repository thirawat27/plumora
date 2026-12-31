//! What people have copied, so that they can paste it again later. It is kept in the memory of the computer as long as
//! the daemon runs, and nowhere else. What is in it is private, so nothing of it goes into the log. Passwords are not
//! kept, and not even read, if their program says that they are ones.

mod history;
mod shelf;

use std::io::{self, Read, Write};
use std::os::fd::AsFd;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::SystemTime;

use history::History;
use plumora_base::complain;
use plumora_link::{ClipAct, State};
use plumora_surface::{Copies, Error, Happened};
use shelf::Shelf;

enum Order {
    /// So many are kept from now on.
    Most(usize),
    Does(ClipAct),
}

pub struct Clips(Option<Mutex<(Sender<Order>, UnixStream)>>);

impl Clips {
    /// Goes on as long as the window manager. `tell` hears what is kept, now and whenever that changes. The pictures
    /// are in `folder`, which has to lie in the memory of the computer, and which is only for this.
    pub fn start(folder: PathBuf, most: usize, tell: impl Fn(State) + Send + 'static) -> Self {
        let (orders, heard) = channel();
        let (wakes, wakened) = match UnixStream::pair() {
            Ok(pair) => pair,
            Err(error) => {
                complain!("plumora-daemon: what is copied is not kept: {error}");
                return Self(None);
            }
        };
        thread::spawn(move || {
            tell(State::Clips(Vec::new()));
            let history = History::new(Shelf::new(folder), most);
            if let Err(error) = keep(history, &heard, wakened, &tell) {
                complain!("plumora-daemon: what is copied is not kept: {error}");
                tell(State::Clips(Vec::new()));
            }
        });
        Self(Some(Mutex::new((orders, wakes))))
    }

    /// So many are kept from now on. With none, what is copied is not even looked at.
    pub fn set_most(&self, most: usize) {
        let _ = self.order(Order::Most(most));
    }

    pub fn act(&self, does: ClipAct) -> Result<(), String> {
        self.order(Order::Does(does)).map_err(|_| "what is copied is not kept here".to_string())
    }

    fn order(&self, order: Order) -> io::Result<()> {
        let gone = || io::Error::from(io::ErrorKind::BrokenPipe);
        let mut both = self.0.as_ref().ok_or_else(gone)?.lock().unwrap_or_else(PoisonError::into_inner);
        both.0.send(order).map_err(|_| gone())?;
        both.1.write_all(&[1])
    }
}

fn keep(
    mut history: History,
    heard: &Receiver<Order>,
    mut wakened: UnixStream,
    tell: &dyn Fn(State),
) -> Result<(), Error> {
    wakened.set_nonblocking(true)?;
    while history.is_wanted() || wait_until_wanted(&mut history, heard) {
        follow(&mut history, heard, &mut wakened, tell)?;
    }
    Ok(())
}

/// Says whether anybody will want it.
fn wait_until_wanted(history: &mut History, heard: &Receiver<Order>) -> bool {
    while let Ok(order) = heard.recv() {
        if let Order::Most(most) = order {
            history.set_most(most);
        }
        if history.is_wanted() {
            return true;
        }
    }
    false
}

/// As long as anything is to be kept.
fn follow(
    history: &mut History,
    heard: &Receiver<Order>,
    wakened: &mut UnixStream,
    tell: &dyn Fn(State),
) -> Result<(), Error> {
    let mut copies = Copies::new()?;
    while history.is_wanted() {
        let mut is_new = false;
        for happened in copies.wait(wakened.as_fd())? {
            if happened == Happened::Gone {
                // Its program has ended, and what was copied there last stays all the same.
                if let Some(copied) = history.last() {
                    copies.put(copied)?;
                }
                continue;
            }
            is_new |= history.add(happened, now());
        }
        let _ = wakened.read(&mut [0; 64]);
        for order in heard.try_iter() {
            match order {
                Order::Most(most) => is_new |= history.set_most(most),
                Order::Does(ClipAct::Take(number)) => {
                    if let Some(copied) = history.take(number, now()) {
                        copies.put(copied)?;
                        is_new = true;
                    }
                }
                Order::Does(ClipAct::Forget(number)) => {
                    let (was_last, is_gone) = history.forget(number);
                    if was_last {
                        copies.clear()?;
                    }
                    is_new |= is_gone;
                }
                Order::Does(ClipAct::ForgetAll) => {
                    history.forget_all();
                    copies.clear()?;
                    is_new = true;
                }
            }
        }
        if is_new {
            tell(State::Clips(history.list()));
        }
    }
    Ok(())
}

fn now() -> i64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_secs().cast_signed()
}
