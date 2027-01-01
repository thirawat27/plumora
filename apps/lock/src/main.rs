//! `plumora-lock`, which locks the screens. The window manager keeps them locked, whatever becomes of this program, and
//! the session starts it anew. What PAM says is heard by another process, so that no module of it runs in this one.

mod alarm;
mod asked;
mod checker;
mod finger;
mod hint;
mod key;
mod lock;
mod pam;
mod view;

use std::process::ExitCode;

use plumora_base::{User, bell, complain};
use rustix::process::{DumpableBehavior, set_dumpable_behavior};

/// Nobody was there when it began, so whoever comes back soon needs no password.
const AWAY: &str = "--away";
/// It has locked nothing, because nobody could unlock it again.
const UNABLE: u8 = 4;

fn main() -> ExitCode {
    // So that no other program of this user can look for the password in its memory, and no crash writes it down.
    if let Err(error) = set_dumpable_behavior(DumpableBehavior::NotDumpable) {
        complain!("plumora-lock: other programs can look into this one: {error}");
    }
    let words: Vec<String> = std::env::args().skip(1).collect();
    if words.first().is_some_and(|word| word == checker::CHECK) {
        return checker::serve(checker::Way::of(words.get(1).map(String::as_str)));
    }
    let user = User::of(User::own_number()).ok_or("this user is not known");
    let ready = user.map_err(String::from).and_then(|user| pam::Pam::load().map(|_| user));
    let user = match ready {
        Ok(user) => user,
        Err(why) => {
            complain!("plumora-lock: the screens are not locked, because nobody could unlock them: {why}");
            return ExitCode::from(UNABLE);
        }
    };
    let is_away = words.iter().any(|word| word == AWAY);
    let done = bell()
        .map_err(|error| error.to_string())
        .and_then(|(bell, heard)| plumora_look::run(&mut lock::Lock::new(user, is_away, bell, heard)));
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            complain!("plumora-lock: {error}");
            ExitCode::FAILURE
        }
    }
}
