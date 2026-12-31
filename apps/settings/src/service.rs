//! Something of the system that only a page needs. It is asked while the page is open, in threads of their own, as it
//! may wait until somebody has typed a password.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use alovira::Ui;
use zbus::{Connection, Error, connection};

/// How often it is asked again, as somebody else can change it, too.
const AGAIN: Duration = Duration::from_secs(5);
/// While something is being done, the page looks so often whether it is.
const SOON: Duration = Duration::from_millis(100);
const PATIENCE: Duration = Duration::from_secs(5);
/// Somebody may have to look for the password first.
const LONG_PATIENCE: Duration = Duration::from_secs(300);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Why {
    /// Nobody has such a service here.
    Missing,
    NotAllowed,
    Other(String),
}

/// What is known of the service.
#[derive(Clone, Debug)]
pub struct Told<T> {
    pub is: Option<T>,
    /// Why nothing is known, or why the last change was not made.
    pub why: Option<Why>,
    /// A change is being made.
    pub is_busy: bool,
}

pub struct Service<T> {
    read: fn() -> Result<T, Why>,
    now: Arc<Mutex<Now<T>>>,
}

struct Now<T> {
    told: Told<T>,
    read: Option<Instant>,
    is_read: bool,
}

impl<T: Clone + Send + 'static> Service<T> {
    /// `read` asks for everything that the page shows.
    pub fn new(read: fn() -> Result<T, Why>) -> Self {
        let told = Told { is: None, why: None, is_busy: false };
        Self { read, now: Arc::new(Mutex::new(Now { told, read: None, is_read: false })) }
    }

    /// For each picture of the page.
    pub fn look(&self, ui: &mut Ui) -> Told<T> {
        let mut now = lock(&self.now);
        if !now.is_read && !now.told.is_busy && now.read.is_none_or(|read| read.elapsed() > AGAIN) {
            now.is_read = true;
            self.ask(None::<fn() -> Result<(), Why>>);
        }
        ui.ctx.request_repaint_after(if now.is_read || now.told.is_busy { SOON } else { AGAIN });
        now.told.clone()
    }

    /// Changes something, and reads all of it again.
    pub fn change(&self, job: impl FnOnce() -> Result<(), Why> + Send + 'static) {
        let mut now = lock(&self.now);
        if now.told.is_busy {
            return;
        }
        (now.told.is_busy, now.told.why) = (true, None);
        self.ask(Some(job));
    }

    fn ask(&self, job: Option<impl FnOnce() -> Result<(), Why> + Send + 'static>) {
        let (read, kept, is_change) = (self.read, Arc::clone(&self.now), job.is_some());
        thread::spawn(move || {
            let done = job.map_or(Ok(()), |job| job());
            let is = read();
            let mut now = lock(&kept);
            if is_change {
                (now.told.is_busy, now.told.why) = (false, done.err());
            } else {
                now.is_read = false;
            }
            now.read = Some(Instant::now());
            match is {
                Ok(is) => {
                    // It was away, and is there again.
                    if now.told.is.replace(is).is_none() && !is_change {
                        now.told.why = None;
                    }
                }
                Err(why) => (now.told.is, now.told.why) = (None, Some(why)),
            }
        });
    }
}

fn lock<T>(now: &Mutex<Now<T>>) -> MutexGuard<'_, Now<T>> {
    now.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Asks somebody on the bus of the system.
pub fn read_on_bus<R>(read: impl FnOnce(&Connection) -> zbus::Result<R>) -> Result<R, Why> {
    on_bus(PATIENCE, read)
}

/// Asks for something that somebody may have to allow first.
pub fn ask_on_bus<R>(read: impl FnOnce(&Connection) -> zbus::Result<R>) -> Result<R, Why> {
    on_bus(LONG_PATIENCE, read)
}

/// Changes something, for which somebody may have to allow it, too.
pub fn change_on_bus(job: impl FnOnce(&Connection) -> zbus::Result<()>) -> Result<(), Why> {
    on_bus(LONG_PATIENCE, job)
}

fn on_bus<R>(patience: Duration, job: impl FnOnce(&Connection) -> zbus::Result<R>) -> Result<R, Why> {
    let connection = zbus::block_on(connection::Builder::system().method_timeout(patience).build());
    connection.and_then(|connection| job(&connection)).map_err(|error| why(&error))
}

fn why(error: &Error) -> Why {
    let (name, text) = match error {
        Error::MethodError(name, text, _) => (name.to_string(), text.clone().unwrap_or_default()),
        // There is no bus.
        Error::InputOutput(_) | Error::Address(_) => return Why::Missing,
        other => return Why::Other(other.to_string()),
    };
    match name.rsplit('.').next().unwrap_or_default() {
        "ServiceUnknown" | "NameHasNoOwner" | "UnknownMethod" | "UnknownObject" | "UnknownInterface" => Why::Missing,
        name if name.starts_with("Spawn") => Why::Missing,
        "AccessDenied" | "PermissionDenied" | "NotAuthorized" | "InteractiveAuthorizationRequired" => Why::NotAllowed,
        _ if text.is_empty() => Why::Other(name),
        _ => Why::Other(text),
    }
}
