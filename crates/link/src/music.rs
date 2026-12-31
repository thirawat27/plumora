//! The program that plays music or a film.

use serde::{Deserialize, Serialize};

use crate::signs::Drawn;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Music {
    /// The name of its desktop file without the end, or nothing.
    pub program: String,
    /// What it calls itself.
    pub name: String,
    /// Of what it plays, or nothing.
    pub title: String,
    pub artist: String,
    /// The place of a picture on this computer.
    pub cover: Option<Drawn>,
    pub plays: bool,
    /// Which of its buttons do something.
    pub can_play: bool,
    pub can_back: bool,
    pub can_next: bool,
    /// Nothing for what has no end, such as a radio.
    pub place: Option<Place>,
}

/// How far it is. Nobody tells it again as long as it only goes on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    /// In milliseconds, like all that follows.
    pub at: u64,
    pub long: u64,
    /// When it was there, since 1970.
    pub time: i64,
    /// How fast it goes, in percent.
    pub pace: u32,
    /// Somebody can go to another place.
    pub can_seek: bool,
}

impl Music {
    /// How far it is at this time, in milliseconds.
    pub fn at(&self, time: i64) -> u64 {
        let Some(place) = self.place else { return 0 };
        let gone = if self.plays { u64::try_from(time.saturating_sub(place.time)).unwrap_or(0) } else { 0 };
        place.at.saturating_add(gone.saturating_mul(place.pace.into()) / 100).min(place.long)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MusicAct {
    /// Goes on, or stops for a while.
    Play,
    Pause,
    Back,
    Next,
    /// To this place in milliseconds.
    Seek(u64),
}

#[cfg(test)]
mod tests {
    use super::{Music, Place};

    #[test]
    fn it_goes_on_by_itself_until_the_end() {
        let place = Place { at: 5_000, long: 20_000, time: 1_000, pace: 150, can_seek: true };
        let plays = Music { plays: true, place: Some(place), ..Music::default() };
        assert_eq!([0, 1_000, 3_000, i64::MAX].map(|time| plays.at(time)), [5_000, 5_000, 8_000, 20_000]);
        let waits = Music { plays: false, ..plays };
        assert_eq!(waits.at(9_000), 5_000);
        assert_eq!(Music::default().at(9_000), 0);
    }
}
