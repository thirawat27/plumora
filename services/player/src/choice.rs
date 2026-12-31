//! Which of the programs counts.

use crate::read::Said;

/// How far the place of what goes on may be from where it should be, before it is told again.
const NEAR: u64 = 1500;

#[derive(Clone, Debug, Default)]
pub struct Known {
    pub said: Said,
    /// A larger number has begun to play later. 0 has not played yet.
    turn: u64,
}

/// By the names of their connections, in the order in which they came.
#[derive(Default)]
pub struct Players {
    all: Vec<(String, Known)>,
    last: u64,
}

impl Players {
    pub fn set(&mut self, owner: &str, mut said: Said) {
        let at = self.all.iter().position(|(known, _)| known == owner).unwrap_or_else(|| {
            self.all.push((owner.to_string(), Known::default()));
            self.all.len() - 1
        });
        let known = &mut self.all[at].1;
        if said.music.plays && !known.said.music.plays {
            self.last += 1;
            known.turn = self.last;
        }
        settle(&known.said, &mut said);
        known.said = said;
    }

    pub fn remove(&mut self, owner: &str) {
        self.all.retain(|(known, _)| known != owner);
    }

    /// The one that plays, or that has played last.
    pub fn chosen(&self) -> Option<(&str, &Said)> {
        let shown = self.all.iter().filter(|(_, known)| known.said.is_shown());
        let best = shown.max_by_key(|(_, known)| (known.said.music.plays, known.turn, !known.said.is_stopped));
        best.map(|(owner, known)| (owner.as_str(), &known.said))
    }
}

/// Keeps the old place where the new one only says that time goes by.
fn settle(old: &Said, new: &mut Said) {
    let (Some(before), Some(now)) = (old.music.place, new.music.place) else { return };
    let is_same = old.track == new.track
        && old.music.plays == new.music.plays
        && (before.long, before.pace, before.can_seek) == (now.long, now.pace, now.can_seek);
    if is_same && old.music.at(now.time).abs_diff(now.at) <= NEAR {
        new.music.place = Some(before);
    }
}

#[cfg(test)]
mod tests {
    use plumora_link::{Music, Place};

    use super::Players;
    use crate::read::Said;

    fn said(title: &str, plays: bool) -> Said {
        Said { music: Music { title: title.into(), plays, ..Music::default() }, ..Said::default() }
    }

    fn title(players: &Players) -> &str {
        players.chosen().map_or("", |(_, said)| &said.music.title)
    }

    #[test]
    fn the_one_that_plays_or_played_last_counts() {
        let mut players = Players::default();
        assert_eq!(title(&players), "");
        players.set("a", said("a", false));
        players.set("b", said("b", true));
        assert_eq!(title(&players), "b");
        players.set("a", said("a", true));
        assert_eq!(title(&players), "a");
        // The same again is no new beginning.
        players.set("b", said("b", true));
        assert_eq!(title(&players), "a");
        players.set("a", said("a", false));
        assert_eq!(title(&players), "b");
        players.set("b", said("b", false));
        assert_eq!(title(&players), "a");
        players.remove("a");
        assert_eq!(title(&players), "b");
    }

    #[test]
    fn a_place_is_new_only_when_somebody_went_there() {
        let at = |at, time| Said {
            music: Music {
                place: Some(Place { at, long: 100_000, time, pace: 100, can_seek: true }),
                ..said("a", true).music
            },
            ..Said::default()
        };
        let mut players = Players::default();
        let mut place = |at_, time| {
            players.set("a", at(at_, time));
            players.chosen().unwrap().1.music.place.unwrap().time
        };
        assert_eq!([place(1_000, 0), place(6_200, 5_000), place(50_000, 6_000)], [0, 0, 6_000]);
    }
}
