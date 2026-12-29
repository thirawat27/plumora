//! What is there until somebody comes: a clock that moves, or pictures. The screens are locked from the first
//! moment. For a while it opens without a password.

use super::*;
use crate::lock::missed::usual_folder;
use crate::shell::SaverLook;
use crate::style::{Style, after};
use std::path::PathBuf;

/// How long the clock stays in one place, and a picture on the screen.
const CLOCK: Duration = Duration::from_secs(30);
const PICTURE: Duration = Duration::from_secs(20);
/// How long one takes to come and to go.
const FADE: Duration = Duration::from_millis(1200);
/// How often a screen whose time is over looks whether there is something new.
const PATIENCE: Duration = Duration::from_secs(1);
/// A pointer that moves less was only touched by a truck in the street.
const NUDGE: f32 = 10.0;

pub(super) struct Saver {
    /// Without a folder it is the clock.
    folder: Option<Folder>,
    /// Counts the places or the pictures, and when this one began.
    turn: u64,
    since: Instant,
    /// Until when nobody is asked for the password, with a clock that goes on while the computer sleeps.
    open_until: Option<Duration>,
    /// Where the pointer was at first.
    pointer: Option<(u32, Vec2)>,
}

struct Folder {
    /// Without one it is that of the person for pictures.
    chosen: Option<PathBuf>,
    picture: Option<PathBuf>,
    is_asked: bool,
}

impl Saver {
    pub(super) fn begin(style: &Style) -> Option<Self> {
        let folder = || Folder { chosen: style.lock_folder.clone(), picture: None, is_asked: false };
        let grace = Duration::from_secs(u64::from(style.lock_grace));
        (style.lock_saver > 0).then(|| Self {
            folder: (style.lock_saver == 2).then(folder),
            turn: 0,
            since: Instant::now(),
            open_until: (style.lock_grace > 0).then_some(boot_time() + grace),
            pointer: None,
        })
    }

    /// Somebody wants a real lock, such as before the computer sleeps.
    pub(super) fn harden(&mut self) {
        self.open_until = None;
    }

    fn is_open(&self, now: Duration) -> bool {
        self.open_until.is_some_and(|until| now < until)
    }

    pub(super) fn has_pictures(&self) -> bool {
        self.folder.is_some()
    }

    fn length(&self) -> Duration {
        if self.folder.is_some() { PICTURE } else { CLOCK }
    }

    pub(super) fn due(&self) -> Option<Instant> {
        let is_waiting = self.folder.as_ref().is_some_and(|folder| folder.is_asked);
        (!is_waiting).then(|| self.since + self.length())
    }

    /// How it looks now on a screen that has had its picture since then, and when it looks different.
    pub(super) fn look(&self, picture: Option<Instant>, still: bool, now: Instant) -> (SaverLook, Instant) {
        let has_pictures = self.folder.is_some();
        let end = self.since + self.length();
        let rest = end.saturating_duration_since(now);
        let shown = if has_pictures { picture } else { Some(self.since) };
        let part = |time: Duration| (time.as_secs_f32() / FADE.as_secs_f32()).min(1.0);
        let there = match shown {
            None => 0.0,
            Some(_) if still => 1.0,
            Some(shown) => part(now.saturating_duration_since(shown)).min(part(rest)),
        };
        let next = match shown {
            Some(_) if there < 1.0 && !rest.is_zero() => now,
            Some(_) if !still => end - FADE,
            _ => end,
        };
        // The next one can take long to be found. It draws everything again when it comes.
        let next = if rest.is_zero() { now + PATIENCE } else { next };
        (SaverLook { has_pictures, turn: self.turn, there }, next.max(now))
    }

    /// Whether the pointer was really moved.
    pub(super) fn is_moved(&mut self, screen: u32, at: Vec2) -> bool {
        let (first, from) = *self.pointer.get_or_insert((screen, at));
        first != screen || (at - from).length() > NUDGE
    }
}

impl Lock {
    /// The next place or the next picture.
    pub(super) fn follow_saver(&mut self, now: Instant) {
        let (Some(saver), Some(shell)) = (&mut self.saver, &mut self.shell) else { return };
        let is_over = saver.since + saver.length() <= now;
        let Some(folder) = &mut saver.folder else {
            if is_over {
                (saver.turn, saver.since) = (saver.turn + 1, now);
                self.redraw(now);
            }
            return;
        };
        if let Some(next) = shell.locked.as_mut().and_then(|locked| locked.next_picture.take()) {
            folder.is_asked = false;
            (saver.turn, saver.since) = (saver.turn + 1, now);
            // The only one stays.
            folder.picture = next.or(folder.picture.take());
            match folder.picture.clone() {
                None => saver.folder = None,
                Some(picture) => {
                    for screen in &mut self.screens {
                        screen.picture = None;
                        if let Some(size) = screen.base {
                            shell.draw_saver(screen.number, size, picture.clone());
                        }
                    }
                }
            }
            self.redraw(now);
        } else if !folder.is_asked && (folder.picture.is_none() || is_over) {
            folder.is_asked = true;
            let (chosen, last) = (folder.chosen.clone(), folder.picture.clone());
            // A folder can be on another computer that does not answer.
            let find = move || {
                let first = || Some(chosen.or_else(usual_folder)?.join(" "));
                last.or_else(first).and_then(|last| after(&last, None))
            };
            shell.worker.ask("saver", find, |shell, next| {
                if let Some(locked) = &mut shell.locked {
                    locked.next_picture = Some(next);
                }
            });
        }
    }

    /// The picture for a screen that has just come.
    pub(super) fn saver_picture(&self) -> Option<PathBuf> {
        self.saver.as_ref()?.folder.as_ref()?.picture.clone()
    }

    /// Somebody has come. Says whether what they did is used up by that: it has ended the screensaver or
    /// switched the screens on, and nobody could see where else it goes.
    pub(super) fn stir(&mut self, now: Instant) -> bool {
        let was_dark = self.light(now);
        self.is_given |= self.is_free;
        let Some(saver) = self.saver.take() else {
            self.wake(now);
            return was_dark || self.is_free;
        };
        self.is_given |= saver.is_open(boot_time());
        for screen in &mut self.screens {
            (screen.paper, screen.due) = (None, Some(now));
        }
        self.wake(now);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn saver(kind: usize, grace: u32) -> Option<Saver> {
        Saver::begin(&Style { lock_saver: kind, lock_grace: grace, ..Style::default() })
    }

    #[test]
    fn it_opens_without_a_password_only_for_a_while() {
        assert!(saver(0, 5).is_none());
        let mut own = saver(1, 5).unwrap();
        let start = own.open_until.unwrap() - Duration::from_secs(5);
        assert!(own.is_open(start) && own.is_open(start + Duration::from_millis(4999)));
        assert!(!own.is_open(start + Duration::from_secs(5)));
        own.harden();
        assert!(!own.is_open(start) && !own.is_open(Duration::ZERO));
        assert!(!saver(1, 0).unwrap().is_open(Duration::ZERO));
    }

    #[test]
    fn it_comes_goes_and_rests_between() {
        let own = saver(1, 0).unwrap();
        let at = |time: f32| own.look(None, false, own.since + Duration::from_secs_f32(time));
        assert_eq!(at(0.0).0.there, 0.0);
        assert!((at(0.6).0.there - 0.5).abs() < 0.01);
        assert_eq!((at(5.0).0.there, at(5.0).1), (1.0, own.since + CLOCK - FADE));
        assert!(at(29.9).0.there < 0.1);
        // Nothing moves for somebody who does not want that.
        let (look, next) = own.look(None, true, own.since);
        assert_eq!((look.there, next), (1.0, own.since + CLOCK));
        // Black until there is a picture.
        let pictures = saver(2, 0).unwrap();
        let (look, next) = pictures.look(None, false, pictures.since);
        assert_eq!((look.there, look.has_pictures, next), (0.0, true, pictures.since + PICTURE));
    }

    #[test]
    fn a_nudge_is_nobody() {
        let mut own = saver(1, 0).unwrap();
        assert!(!own.is_moved(1, vec2(100.0, 100.0)) && !own.is_moved(1, vec2(104.0, 103.0)));
        assert!(own.is_moved(1, vec2(111.0, 100.0)));
        assert!(own.is_moved(2, vec2(100.0, 100.0)));
    }

    #[test]
    fn it_rests_while_the_next_picture_is_looked_for() {
        let own = saver(2, 0).unwrap();
        // The folder is on another computer, which does not answer.
        let late = own.since + PICTURE + Duration::from_secs(60);
        assert!(own.look(Some(own.since), false, late).1 > late);
        assert!(own.look(None, true, late).1 > late);
    }
}
