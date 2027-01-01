//! What others see and do, until somebody ends it.

use std::collections::BTreeMap;
use std::process;

use plumora_look::link::{
    Began, Cast as Told, CastDoes, CastKind, CastTold, CastWish, Follower, Remembered, State, Stream, Topic, socket,
};
use plumora_look::settings::layouts;
use plumora_look::surface::{Cast, CastOf, CastSaid, CastTo, Distant, ScreenId};
use plumora_look::words;

use crate::choose::Asks;
use crate::chosen::Chosen;
use crate::ring::Ring;
use crate::sources::{called, name_of, source_of};
use crate::work::Work;

/// One of the things that are shown.
struct One {
    cast: Cast,
    of: CastOf,
    /// In PipeWire.
    number: Option<u32>,
    size: Option<(u32, u32)>,
}

struct Live {
    work: Work,
    chosen: Chosen,
    /// By a number of their own.
    all: BTreeMap<u32, One>,
    distant: Option<Distant>,
    ring: Ring<(u32, CastSaid)>,
    has_begun: bool,
    since: i64,
}

/// Returns what whoever asked hears last.
pub fn go_on(work: Work, chosen: &Chosen) -> Result<CastTold, String> {
    let ring = Ring::new().map_err(|error| error.to_string())?;
    let (chosen, all, since) = (chosen.clone(), BTreeMap::new(), words::now().timestamp().as_second());
    let mut live = Live { work, chosen, all, distant: None, ring, has_begun: false, since };
    live.begin()?;
    live.run()
}

/// The link on which the daemon hears what goes on, and tells what somebody wants of it.
pub fn follower() -> Option<Follower> {
    Some(Follower::new(socket().ok()?, &[Topic::CastAct]))
}

/// What somebody wants of this one.
pub fn wishes(follower: Option<&mut Follower>) -> Vec<CastWish> {
    let states = follower.map(Follower::take).unwrap_or_default();
    let own = |state| match state {
        State::CastAct(act) if act.number.is_none_or(|number| number == process::id()) => Some(act.does),
        _ => None,
    };
    states.into_iter().filter_map(own).collect()
}

impl Live {
    fn begin(&mut self) -> Result<(), String> {
        let title = match &self.work.wanted.who {
            Some(who) => called(&self.work.desktop, who).to_string(),
            None => "Plumora".to_string(),
        };
        for (key, of) in (0..).zip(self.chosen.all.clone()) {
            let tells = self.ring.tells();
            let to = CastTo::Others { title: format!("{title}: {}", name_of(&self.work.desktop, of)) };
            let cast = self.work.client.cast(of, self.chosen.pointer, to, move |said| tells((key, said)));
            let cast = cast.map_err(|error| error.to_string())?;
            self.all.insert(key, One { cast, of, number: None, size: None });
        }
        if self.chosen.uses.any() {
            let seen: Vec<ScreenId> = self.work.desktop.screens.iter().map(|screen| screen.id).collect();
            let (layouts, variants) = layouts(&self.work.desktop.settings);
            let layouts = if layouts.is_empty() { "us" } else { &layouts };
            let distant = self.work.client.lend(&seen, layouts, &variants).map_err(|error| error.to_string())?;
            self.distant = Some(distant);
        }
        Ok(())
    }

    fn run(mut self) -> Result<CastTold, String> {
        let mut follower = follower();
        loop {
            if !self.has_begun && self.all.values().all(|one| one.number.is_some() && one.size.is_some()) {
                self.has_begun = true;
                let began = CastTold::Began(self.began());
                self.work.asker.say(&began);
                if let Some(follower) = &mut follower {
                    follower.show(self.told());
                }
            }
            if self.work.asker.is_gone() {
                return Ok(CastTold::Left);
            }
            let files = [Some(self.ring.bell()), self.work.asker.bell(), follower.as_ref().and_then(Follower::file)];
            let files: Vec<_> = files.into_iter().flatten().collect();
            let due = follower.as_ref().and_then(Follower::due);
            self.work.client.wait(due, &files).map_err(|error| error.to_string())?;
            for (key, said) in self.ring.take() {
                if let Some(last) = self.hear(key, said) {
                    return last;
                }
            }
            self.work.asker.read();
            for does in self.work.asker.done() {
                self.act(&does)?;
            }
            for wish in wishes(follower.as_mut()) {
                match wish {
                    CastWish::End => return Ok(CastTold::Left),
                    CastWish::Change if self.has_begun => {
                        self.change()?;
                        if let Some(follower) = &mut follower {
                            follower.show(self.told());
                        }
                    }
                    CastWish::Change => {}
                }
            }
        }
    }

    /// Returns the last word, if it is over with this.
    fn hear(&mut self, key: u32, said: CastSaid) -> Option<Result<CastTold, String>> {
        let one = self.all.get_mut(&key)?;
        match said {
            CastSaid::Ready(number) => one.number = Some(number),
            CastSaid::Size(size) => {
                one.size = Some(size);
                let size = self.size_of(key)?;
                if self.has_begun
                    && let Some(number) = self.all.get(&key).and_then(|one| one.number)
                {
                    self.work.asker.say(&CastTold::Size { number, size });
                }
            }
            CastSaid::Gone => {
                self.all.remove(&key);
                if self.all.is_empty() {
                    return Some(Ok(CastTold::Left));
                }
            }
            CastSaid::Failed(why) => return Some(Err(why)),
        }
        None
    }

    /// A screen has the size that programs count in, and a window that of its picture.
    fn size_of(&self, key: u32) -> Option<(u32, u32)> {
        let one = self.all.get(&key)?;
        match one.of {
            CastOf::Screen(id) => self.work.client.screens().into_iter().find(|it| it.id == id)?.size.or(one.size),
            CastOf::Window(_) => one.size,
        }
    }

    fn began(&self) -> Began {
        let stream = |(key, one): (&u32, &One)| {
            let place = match one.of {
                CastOf::Screen(id) => self.work.client.place_of(id),
                CastOf::Window(_) => None,
            };
            Some(Stream { number: one.number?, size: self.size_of(*key)?, place })
        };
        let uses = self.chosen.uses;
        let remembers = self.chosen.remembers.then(|| Remembered {
            all: self.chosen.all.iter().filter_map(|of| source_of(&self.work.desktop, *of)).collect(),
            uses,
        });
        let keys = self.distant.as_ref().filter(|_| uses.keys).map(|distant| distant.keys().to_string());
        let keys = keys.unwrap_or_default();
        Began { streams: self.all.iter().filter_map(stream).collect(), uses, remembers, keys }
    }

    /// For the bar.
    fn told(&self) -> Told {
        let desktop = &self.work.desktop;
        Told {
            number: process::id(),
            kind: if self.distant.is_some() { CastKind::Uses } else { CastKind::Shows },
            who: self.work.wanted.who.as_ref().map(|who| called(desktop, who).to_string()).unwrap_or_default(),
            what: self.all.values().map(|one| name_of(desktop, one.of)).collect(),
            since: self.since,
        }
    }

    fn act(&mut self, does: &CastDoes) -> Result<(), String> {
        let uses = self.chosen.uses;
        let Some(distant) = &mut self.distant else { return Ok(()) };
        match *does {
            CastDoes::Key { .. } | CastDoes::Sign { .. } if !uses.keys => {}
            CastDoes::Key { key, is_down } => distant.key(key, is_down),
            CastDoes::Sign { sign, is_down } => distant.sign(sign, is_down).map_err(|error| error.to_string())?,
            _ if !uses.pointer => {}
            CastDoes::Move(x, y) => distant.move_by(x, y),
            CastDoes::MoveTo { stream, x, y } => {
                let one = self.all.iter().find(|(_, one)| one.number == Some(stream));
                if let Some((key, one)) = one
                    && let CastOf::Screen(screen) = one.of
                    && let Some((wide, high)) = self.size_of(*key)
                    && let Some(distant) = &self.distant
                {
                    distant.move_to(screen, x / f64::from(wide.max(1)), y / f64::from(high.max(1)));
                }
            }
            CastDoes::Button { button, is_down } => distant.button(button, is_down),
            CastDoes::Scroll { x, y, is_over } => distant.scroll(x, y, is_over),
            CastDoes::Turn { is_across, steps } => distant.turn(is_across, steps),
        }
        Ok(())
    }

    /// Shows something else in the first stream. Whoever looks at it notices nothing but the other picture.
    fn change(&mut self) -> Result<(), String> {
        let Some(chosen) = self.work.choose(Asks::Change)? else { return Ok(()) };
        let (Some(of), Some(one)) = (chosen.all.first(), self.all.values_mut().next()) else { return Ok(()) };
        self.work.client.recast(&one.cast, *of).map_err(|error| error.to_string())?;
        one.of = *of;
        self.chosen.all = self.all.values().map(|one| one.of).collect();
        Ok(())
    }
}
