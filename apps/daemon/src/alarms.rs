//! Alarms. What they are stands in the settings, and here they ring. What rings is kept in a file, because the daemon can
//! crash, and nobody wants to sleep on because of that.

mod turns;

use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, SystemTime};
use std::{fs, io, thread};

use jiff::Timestamp;
use jiff::civil::DateTime;
use plumora_base::{Bell, Heard, bell, complain, wait_until, write_whole};
use plumora_link::{AlarmAct, Button, Ringing, State};
use plumora_notices::{Notices, Own};
use plumora_settings::{ALARM_LATER, ALARMS, Alarm, Settings, Tune, keep_alarm};
use plumora_sound::Playing;

use crate::keeper::Keeper;
use crate::reminders::Says;
use turns::{Found, Rung, Turns, date_of};

/// Somebody can go to another time zone, and nobody says so.
const LOOK: Duration = Duration::from_secs(300);
/// Nobody is there who could stop it.
const LONGEST: Duration = Duration::from_secs(300);
const TAG: &str = "alarm ";

#[derive(Default)]
struct Shared {
    alarms: Vec<Alarm>,
    /// In minutes.
    later: i64,
    turns: Turns,
    /// What everybody can hear.
    plays: Option<Playing>,
}

pub struct Alarms {
    shared: Mutex<Shared>,
    place: PathBuf,
    notices: Arc<Notices>,
    says: Arc<Says>,
    tell: Box<dyn Fn(State) + Send + Sync>,
    bell: Bell<()>,
    /// Until it begins.
    heard: Mutex<Option<Heard<()>>>,
    /// It is there only after the first settings.
    keeper: OnceLock<Arc<Keeper>>,
}

impl Alarms {
    pub fn start(
        place: PathBuf,
        notices: Arc<Notices>,
        says: Arc<Says>,
        tell: impl Fn(State) + Send + Sync + 'static,
    ) -> io::Result<Arc<Self>> {
        let (bell, heard) = bell()?;
        let turns = fs::read_to_string(&place).map(|text| Turns::read(&text)).unwrap_or_default();
        let shared = Mutex::new(Shared { turns, ..Shared::default() });
        let tell = Box::new(tell);
        let alarms = Arc::new(Self {
            shared,
            place,
            notices,
            says,
            tell,
            bell,
            heard: Mutex::new(Some(heard)),
            keeper: OnceLock::new(),
        });
        alarms.tell(&alarms.lock());
        Ok(alarms)
    }

    /// The settings are read, and so it begins.
    pub fn begin(self: &Arc<Self>, keeper: Arc<Keeper>) {
        let _ = self.keeper.set(keeper);
        let own = Arc::clone(self);
        thread::spawn(move || own.run());
    }

    pub fn follow(&self, settings: &Settings) {
        let mut shared = self.lock();
        (shared.alarms, shared.later) = (settings.get(&ALARMS), settings.get(&ALARM_LATER));
        drop(shared);
        self.bell.send(());
    }

    pub fn act(&self, does: AlarmAct) -> Result<(), String> {
        match does {
            AlarmAct::Once { hour, minute, name } => {
                let mut alarm = Alarm::at(hour, minute, &name).ok_or("no clock shows this time")?;
                alarm.date = date_of(&alarm, Timestamp::now(), &plumora_words::zone());
                self.change(|all| {
                    keep_alarm(all, alarm).then_some(()).ok_or_else(|| "there are too many alarms".into())
                })
            }
            AlarmAct::Later => self.done(None, true),
            AlarmAct::Stop => self.done(None, false),
        }
    }

    /// What somebody did with the notice of one. The other notices of the desktop are nothing to it.
    pub fn answer(&self, tag: &str, button: Option<&str>) {
        if let Some(number) = tag.strip_prefix(TAG).and_then(|number| number.parse().ok()) {
            // Another part can have done it a moment before.
            let _ = self.done(Some(number), button == Some("later"));
        }
    }

    fn lock(&self) -> MutexGuard<'_, Shared> {
        self.shared.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn change(&self, change: impl FnOnce(&mut Vec<Alarm>) -> Result<(), String>) -> Result<(), String> {
        let keeper = self.keeper.get().ok_or("the settings are not read yet")?;
        keeper.change(|settings| {
            let mut all = settings.get(&ALARMS);
            change(&mut all)?;
            settings.set(&ALARMS, &all);
            Ok(())
        })
    }

    fn done(&self, number: Option<u32>, is_later: bool) -> Result<(), String> {
        let mut shared = self.lock();
        let numbers = if is_later {
            let later = Duration::from_secs(shared.later.unsigned_abs() * 60);
            shared.turns.later(number, Timestamp::now().checked_add(later).unwrap_or(Timestamp::MAX))
        } else {
            shared.turns.stop(number)
        };
        if numbers.is_empty() {
            return Err("no alarm rings now".into());
        }
        for number in numbers {
            // It is gone already if somebody has used that.
            self.notices.take_back(&format!("{TAG}{number}"));
        }
        self.keep(&shared);
        self.play(&mut shared);
        self.tell(&shared);
        drop(shared);
        self.bell.send(());
        Ok(())
    }

    fn tell(&self, shared: &Shared) {
        let ringing = |rung: &Rung| Ringing { name: rung.name.clone(), hour: rung.hour, minute: rung.minute };
        (self.tell)(State::Ringing(shared.turns.ringing().map(ringing).collect()));
    }

    fn keep(&self, shared: &Shared) {
        if let Err(error) = write_whole(&self.place, shared.turns.write().as_bytes()) {
            complain!("plumora-daemon: {}: {error}", self.place.display());
        }
    }

    /// The last one that makes a sound is heard, for a while.
    fn play(&self, shared: &mut Shared) {
        let now = Timestamp::now();
        let mut loud = shared.turns.ringing().filter_map(|rung| {
            let left = LONGEST.checked_sub(now.duration_since(rung.since).unsigned_abs())?;
            let tune = match rung.tune {
                Tune::Bells => plumora_sound::Tune::Bells,
                Tune::Morning => plumora_sound::Tune::Morning,
                Tune::Beeps => plumora_sound::Tune::Beeps,
                Tune::Silent => return None,
            };
            Some((tune, left))
        });
        let next = loud.next();
        drop(loud);
        shared.plays = next.map(|(tune, left)| Playing::start(None, tune, left));
    }

    fn run(self: Arc<Self>) {
        let Some(mut heard) = self.heard.lock().unwrap_or_else(PoisonError::into_inner).take() else { return };
        let here = plumora_words::zone();
        let mut shared = self.lock();
        let found = shared.turns.go_on(Timestamp::now(), &here);
        self.ring(shared, found);
        loop {
            let (here, now) = (plumora_words::zone(), Timestamp::now());
            shared = self.lock();
            let before = shared.alarms.clone();
            let found = shared.turns.look(&before, now, &here);
            let spent: Vec<Alarm> = found.spent.iter().map(|place| before[*place].clone()).collect();
            let next = shared.turns.next(&before, now, &here);
            self.ring(shared, found);
            let is_undated = |alarm: &Alarm| alarm.is_once() && alarm.date.is_none() && !alarm.is_off;
            if !spent.is_empty() || before.iter().any(is_undated) {
                self.settle(&spent, is_undated);
            }
            let next = next.map(|next| {
                let left = Duration::try_from(next.duration_since(Timestamp::now())).unwrap_or(Duration::ZERO);
                SystemTime::now() + left.min(LOOK)
            });
            if let Err(error) = wait_until(next, &[heard.file()]) {
                complain!("plumora-daemon: the alarms cannot wait: {error}");
                thread::sleep(Duration::from_secs(20));
            }
            heard.take();
        }
    }

    /// Switches off what has rung for the only time, and gives a day to what has none.
    fn settle(&self, spent: &[Alarm], is_undated: impl Fn(&Alarm) -> bool) {
        let done = self.change(|all| {
            for alarm in all.iter_mut() {
                if spent.contains(alarm) {
                    (alarm.is_off, alarm.date) = (true, None);
                } else if is_undated(alarm) {
                    alarm.date = date_of(alarm, Timestamp::now(), &plumora_words::zone());
                }
            }
            Ok(())
        });
        if let Err(why) = done {
            complain!("plumora-daemon: the alarms cannot be written: {why}");
        }
    }

    fn ring(&self, mut shared: MutexGuard<'_, Shared>, found: Found) {
        let Found { rings, missed, .. } = found;
        if rings.is_empty() && missed.is_empty() {
            return;
        }
        // Before anybody hears it: rather once than twice.
        self.keep(&shared);
        if !rings.is_empty() {
            self.play(&mut shared);
            self.tell(&shared);
        }
        drop(shared);
        let words = &self.says.words;
        for rung in rings {
            let time = self.time(jiff::civil::date(2000, 1, 1).at(rung.hour, rung.minute, 0, 0));
            let (title, text) = if rung.name.is_empty() {
                (words.say("Alarm").to_string(), time)
            } else {
                (rung.name.clone(), words.fill("Alarm at {time}", &[("time", &time)]))
            };
            let button = |name: &str, text: &str| Button { name: name.into(), text: text.into() };
            let buttons = vec![button("later", words.say("Later")), button("stop", words.say("Stop"))];
            self.notices.ring(Own {
                tag: format!("{TAG}{}", rung.number),
                title,
                text,
                is_urgent: true,
                // Its own tune is heard, if somebody wants one.
                is_silent: true,
                buttons,
                ..icon()
            });
        }
        if !missed.is_empty() {
            let title = words.say("You have missed an alarm").to_string();
            let line = |(time, name): &(DateTime, String)| {
                let day = words.near(time.date(), plumora_words::now().date());
                let when = words.fill("{day}, {time}", &[("day", &day), ("time", &self.time(*time))]);
                if name.is_empty() { when } else { format!("{name}: {when}") }
            };
            let text = missed.iter().rev().map(line).collect::<Vec<_>>().join("\n");
            self.notices.ring(Own { tag: "missed alarms".into(), title, text, ..icon() });
        }
    }

    fn time(&self, time: DateTime) -> String {
        self.says.words.time(time.time(), self.says.hours(), false)
    }
}

fn icon() -> Own {
    Own { icon: "alarm".into(), ..Own::default() }
}
