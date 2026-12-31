//! Locks the screens before the computer sleeps, and when logind or elogind is asked to lock this session, such as by
//! `loginctl lock-session`. The computer waits for it a few seconds, and nobody sees the desktop when it wakes.

use std::sync::mpsc::{Receiver, channel};
use std::thread;

use zbus::wire::OwnedFd;
use zbus::wire::OwnedObjectPath;
use zbus::{Connection, Message, connection};

use crate::login::{MANAGER, NAME, PLACE};

const SESSION: &str = "org.freedesktop.login1.Session";

/// Why the screens are to be locked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    Sleep,
    Asked,
}

/// Goes on as long as the process. `lock` returns when the screens are locked, or are not to be. Without the address of
/// a bus it is that of the system.
pub fn guard(address: Option<String>, lock: impl Fn(Reason) + Send + 'static) {
    thread::spawn(move || {
        // Nobody ends it.
        let (_keeps, never) = channel::<()>();
        plumora_base::always("logind, for locking the screens", &never, || watch(address.as_deref(), &lock));
    });
}

fn watch(address: Option<&str>, lock: &dyn Fn(Reason)) -> zbus::Result<()> {
    let builder = address.map_or_else(connection::Builder::system, connection::Builder::address);
    let rule = |interface: &str, member: &str| {
        format!("type='signal',sender='{NAME}',interface='{interface}',member='{member}'")
    };
    let rules = [rule(MANAGER, "PrepareForSleep"), rule(SESSION, "Lock")];
    let (events, heard) = channel();
    let connection = plumora_bus::begin(builder, &rules, &events, |event| event)?;
    let done = hear(&connection, &heard, lock);
    plumora_bus::end(connection);
    done
}

fn hear(connection: &Connection, heard: &Receiver<Option<Message>>, lock: &dyn Fn(Reason)) -> zbus::Result<()> {
    let own: Option<OwnedObjectPath> = call(connection, "GetSessionByPID", &(std::process::id(),)).ok();
    let mut hold = Some(hold(connection)?);
    while let Ok(Some(signal)) = heard.recv() {
        let header = signal.header();
        match header.member().map(|member| member.as_str()) {
            Some("Lock") if header.path().is_some_and(|path| own.as_ref().is_some_and(|own| **own == *path)) => {
                lock(Reason::Asked);
            }
            Some("PrepareForSleep") => {
                let (sleeps,): (bool,) = signal.body().deserialize()?;
                if sleeps {
                    lock(Reason::Sleep);
                    // Now it may sleep.
                    hold = None;
                } else if hold.is_none() {
                    hold = Some(self::hold(connection)?);
                }
            }
            _ => {}
        }
    }
    Ok(())
}

/// The computer waits before it sleeps as long as this is there.
fn hold(connection: &Connection) -> zbus::Result<OwnedFd> {
    call(connection, "Inhibit", &("sleep", "Plumora", "Locks the screens", "delay"))
}

pub(crate) fn call<B, T>(connection: &Connection, what: &str, about: &B) -> zbus::Result<T>
where
    B: serde::Serialize + zbus::wire::DynamicType,
    T: for<'d> zbus::wire::DynamicDeserialize<'d>,
{
    zbus::block_on(connection.call_method(Some(NAME), PLACE, Some(MANAGER), what, about))?.body().deserialize()
}
