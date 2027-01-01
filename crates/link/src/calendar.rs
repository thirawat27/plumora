//! What stands in the calendar, the alarms, and how long somebody looks at the screen.

use jiff::ToSpan;
use jiff::civil::{Date, DateTime};
use serde::{Deserialize, Serialize};

/// Where an event is kept: the folder of its calendar, the file in there, and its own name in that file.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct EventId {
    pub calendar: String,
    pub file: String,
    pub uid: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Repeat {
    #[default]
    Never,
    Daily,
    /// From Monday to Friday.
    Workdays,
    /// On the same day of the week.
    Weekly,
    Monthly,
    Yearly,
    /// In a way that only its file can say. Whoever changes the event leaves it as it is.
    Other,
}

/// What somebody says about an event, by the clock of this computer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Draft {
    pub title: String,
    pub from: DateTime,
    /// No longer a part of it. For whole days it is the beginning of the day after them.
    pub until: DateTime,
    /// It is about days, and has no time.
    pub is_whole: bool,
    pub repeats: Repeat,
    /// So many minutes before it begins, or after that if it is less than nothing.
    pub reminder: Option<i32>,
}

impl Draft {
    /// What is usual as long as nobody says more: an hour, and a reminder ten minutes before it.
    pub fn at(title: String, from: DateTime) -> Self {
        let until = from.checked_add(1.hour()).unwrap_or(from);
        Self { title, from, until, is_whole: false, repeats: Repeat::Never, reminder: Some(10) }
    }
}

/// One time that an event takes place.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Happening {
    pub event: EventId,
    pub place: String,
    pub is: Draft,
}

/// All that takes place between two days.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Days {
    pub from: Date,
    /// The first day that is not looked at any more.
    pub until: Date,
    /// By the time at which they begin.
    pub all: Vec<Happening>,
    /// Why the last change could not be kept. Empty if it was.
    pub trouble: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CalendarAct {
    /// From now on [`Days`] are these.
    Look {
        from: Date,
        until: Date,
    },
    Add(Draft),
    /// `was` is when that one began at which somebody has looked. All others of the event move as far as it does.
    Change {
        event: EventId,
        was: DateTime,
        to: Draft,
    },
    /// The whole event, or only the one that begins then.
    Delete {
        event: EventId,
        only: Option<DateTime>,
    },
    /// Takes back what was deleted, changed or opened last.
    Back,
    /// Puts all events of the .ics file with this place into the calendar.
    Open(String),
}

/// What somebody does with the alarm that rings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AlarmAct {
    /// Once, the next time that the clock shows this.
    Once {
        hour: i8,
        minute: i8,
        name: String,
    },
    /// It rings again after some minutes.
    Later,
    Stop,
}

/// An alarm that rings, until somebody has done something with it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ringing {
    pub name: String,
    /// The hour and the minute at which it was to ring.
    pub hour: i8,
    pub minute: i8,
}

/// How long somebody has looked at the screen today, in seconds.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Usage {
    pub whole: u32,
    /// By the names of the .desktop files, the longest first. What had no window is not in it.
    pub programs: Vec<(String, u32)>,
}
