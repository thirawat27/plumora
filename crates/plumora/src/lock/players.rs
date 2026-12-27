//! Hears when a program plays something else, so that nobody has to ask again and again.

use std::io::Write;
use std::os::unix::net::UnixStream;
use zbus::blocking::{Connection, MessageIterator};
use zbus::message::Type;

/// One byte comes with every change. Without a bus, or once it is gone, nothing comes.
pub fn listen() -> Result<UnixStream, Box<dyn std::error::Error>> {
    let (button, bell) = UnixStream::pair()?;
    button.set_nonblocking(true)?;
    bell.set_nonblocking(true)?;
    let other = button.try_clone()?;
    std::thread::spawn(move || {
        let hear = || -> zbus::Result<()> {
            let connection = Connection::session()?;
            let names = zbus::MatchRule::builder()
                .msg_type(Type::Signal)
                .sender("org.freedesktop.DBus")?
                .member("NameOwnerChanged")?
                .arg0ns("org.mpris.MediaPlayer2")?
                .build();
            let changes = zbus::MatchRule::builder()
                .msg_type(Type::Signal)
                .path("/org/mpris/MediaPlayer2")?
                .interface("org.freedesktop.DBus.Properties")?
                .member("PropertiesChanged")?
                .build();
            let names = MessageIterator::for_match_rule(names, &connection, Some(8))?;
            let changes = MessageIterator::for_match_rule(changes, &connection, Some(8))?;
            std::thread::spawn(move || ring(names, other));
            ring(changes, button);
            Ok(())
        };
        if let Err(error) = hear() {
            eprintln!("nobody says what plays: {error}");
        }
    });
    Ok(bell)
}

fn ring(signals: MessageIterator, mut button: UnixStream) {
    for _ in signals.flatten() {
        // A bell that is full rings already.
        _ = button.write(&[1]);
    }
}
