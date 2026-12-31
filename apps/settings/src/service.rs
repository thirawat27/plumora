//! A service of the system that only a page needs. It is asked while the page is open, in threads of their own, as it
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
    address: Option<String>,
    read: fn(&Connection) -> zbus::Result<T>,
    now: Arc<Mutex<Now<T>>>,
}

struct Now<T> {
    told: Told<T>,
    read: Option<Instant>,
    is_read: bool,
}

impl<T: Clone + Send + 'static> Service<T> {
    /// `read` asks for everything that the page shows. Without an address it is the bus of the system.
    pub fn new(address: Option<String>, read: fn(&Connection) -> zbus::Result<T>) -> Self {
        let told = Told { is: None, why: None, is_busy: false };
        Self { address, read, now: Arc::new(Mutex::new(Now { told, read: None, is_read: false })) }
    }

    /// For each picture of the page.
    pub fn look(&self, ui: &mut Ui) -> Told<T> {
        let mut now = lock(&self.now);
        if !now.is_read && !now.told.is_busy && now.read.is_none_or(|read| read.elapsed() > AGAIN) {
            now.is_read = true;
            self.ask(|_| Ok(()), PATIENCE);
        }
        ui.ctx.request_repaint_after(if now.is_read || now.told.is_busy { SOON } else { AGAIN });
        now.told.clone()
    }

    /// Changes something, and reads all of it again.
    pub fn change(&self, job: impl FnOnce(&Connection) -> zbus::Result<()> + Send + 'static) {
        let mut now = lock(&self.now);
        if now.told.is_busy {
            return;
        }
        (now.told.is_busy, now.told.why) = (true, None);
        self.ask(job, LONG_PATIENCE);
    }

    fn ask(&self, job: impl FnOnce(&Connection) -> zbus::Result<()> + Send + 'static, patience: Duration) {
        let (address, read, kept) = (self.address.clone(), self.read, Arc::clone(&self.now));
        let is_change = patience == LONG_PATIENCE;
        thread::spawn(move || {
            let connection = connect(address.as_deref(), patience);
            let done = connection.as_ref().map_err(why).and_then(|it| job(it).map_err(|error| why(&error)));
            let is = connection.as_ref().map_err(why).and_then(|it| read(it).map_err(|error| why(&error)));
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

fn connect(address: Option<&str>, patience: Duration) -> zbus::Result<Connection> {
    let builder = match address {
        Some(address) => connection::Builder::address(address),
        None => connection::Builder::system(),
    };
    zbus::block_on(builder.method_timeout(patience).build())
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
