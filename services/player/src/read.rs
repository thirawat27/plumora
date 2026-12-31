//! What a program says about itself, which can be anything.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use plumora_base::{clean_to, file_of};
use plumora_link::{Drawn, Music, Place};
use zbus::Variant;

const NAME: usize = 80;
const TITLE: usize = 200;
/// More people are not shown.
const MOST: usize = 5;
/// No film is longer. Some say nonsense for what has no end.
const LONGEST: u64 = 7 * 24 * 60 * 60 * 1000;

pub type Values<'a> = HashMap<String, Variant<'a>>;

/// One that plays something, or could.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Said {
    pub music: Music,
    /// It has been stopped, and not only for a while.
    pub is_stopped: bool,
    /// The name of what it plays, which it wants to hear with a new place.
    pub track: String,
}

impl Said {
    /// There is nothing to see of one that has only been opened.
    pub fn is_shown(&self) -> bool {
        !self.is_stopped || !self.music.title.is_empty()
    }
}

/// `own` is about the program, and `player` about what it plays now.
pub fn read(own: &Values<'_>, player: &Values<'_>, time: i64) -> Said {
    let data =
        player.get("Metadata").and_then(|data| Values::try_from(data.try_clone().ok()?).ok()).unwrap_or_default();
    let entry = clean_to(word(own, "DesktopEntry"), TITLE);
    let entry = entry.strip_suffix(".desktop").unwrap_or(&entry);
    let status = word(player, "PlaybackStatus");
    let title = match clean_to(word(&data, "xesam:title"), TITLE) {
        none if none.is_empty() => file_name(word(&data, "xesam:url")),
        title => title,
    };
    let is_able = is(player, "CanControl");
    let track = word(&data, "mpris:trackid");
    let long = number(&data, "mpris:length").and_then(|long| u64::try_from(long / 1000).ok());
    let long = long.filter(|long| (1..=LONGEST).contains(long));
    let at = number(player, "Position").and_then(|at| u64::try_from(at / 1000).ok());
    let place = long.zip(at).map(|(long, at)| Place {
        at: at.min(long),
        long,
        time,
        pace: pace(player),
        can_seek: is_able && is(player, "CanSeek"),
    });
    let music = Music {
        program: entry.rsplit('/').next().unwrap_or_default().to_string(),
        name: clean_to(word(own, "Identity"), NAME),
        title,
        artist: artists(&data),
        cover: cover(word(&data, "mpris:artUrl")),
        plays: status == "Playing",
        can_play: is_able && (is(player, "CanPlay") || is(player, "CanPause")),
        can_back: is_able && is(player, "CanGoPrevious"),
        can_next: is_able && is(player, "CanGoNext"),
        place,
    };
    Said { music, is_stopped: !matches!(status, "Playing" | "Paused"), track: track.to_string() }
}

fn word<'a>(values: &'a Values<'_>, name: &str) -> &'a str {
    match values.get(name) {
        Some(Variant::Str(word)) => word.as_str(),
        Some(Variant::ObjectPath(path)) => path.as_str(),
        _ => "",
    }
}

fn is(values: &Values<'_>, name: &str) -> bool {
    matches!(values.get(name), Some(Variant::Bool(true)))
}

/// Programs do not agree on the kind of their numbers.
fn number(values: &Values<'_>, name: &str) -> Option<i64> {
    match values.get(name)? {
        Variant::I32(is) => Some((*is).into()),
        Variant::U32(is) => Some((*is).into()),
        Variant::I64(is) => Some(*is),
        Variant::U64(is) => i64::try_from(*is).ok(),
        Variant::F64(is) => Some(*is as i64),
        _ => None,
    }
}

/// In percent.
fn pace(player: &Values<'_>) -> u32 {
    match player.get("Rate") {
        Some(Variant::F64(pace)) if (0.1..=10.0).contains(pace) => (pace * 100.0).round() as u32,
        _ => 100,
    }
}

fn artists(data: &Values<'_>) -> String {
    let name = |name: &Variant<'_>| if let Variant::Str(name) = name { Some(clean_to(name, NAME)) } else { None };
    let names: Vec<String> = match data.get("xesam:artist") {
        Some(Variant::Array(names)) => names.iter().take(MOST).filter_map(name).filter(|it| !it.is_empty()).collect(),
        Some(one) => name(one).into_iter().collect(),
        None => Vec::new(),
    };
    names.join(", ").chars().take(TITLE).collect()
}

/// For a film without a title: the name of its file without the end.
fn file_name(url: &str) -> String {
    let place = file_of(url).unwrap_or_default();
    let name = Path::new(&place).file_stem().and_then(|name| name.to_str());
    clean_to(name.unwrap_or_default(), TITLE)
}

/// Only a file on this computer: the others would tell somebody elsewhere what is played here.
fn cover(url: &str) -> Option<Drawn> {
    let name = file_of(url).filter(|name| name.len() <= 4096 && !name.contains(char::is_control))?;
    // Reading what is no file could wait for ever.
    let is_file = fs::metadata(&name).is_ok_and(|about| about.is_file());
    is_file.then(|| Drawn { name, ..Drawn::default() })
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use zbus::{ObjectPath, Variant};

    use super::{Said, Values, cover, read};

    fn values(all: Vec<(&str, Variant<'static>)>) -> Values<'static> {
        all.into_iter().map(|(name, value)| (name.to_string(), value)).collect()
    }

    fn player(status: &'static str, data: Vec<(&'static str, Variant<'static>)>) -> Said {
        let data: HashMap<&str, Variant<'_>> = data.into_iter().collect();
        let all = vec![
            ("PlaybackStatus", Variant::new(status)),
            ("CanControl", Variant::new(true)),
            ("CanPause", Variant::new(true)),
            ("CanGoNext", Variant::new(true)),
            ("CanGoPrevious", Variant::new(false)),
            ("Position", Variant::new(61_500_000_i64)),
            ("Rate", Variant::new(1.5)),
            ("Metadata", Variant::from(data)),
        ];
        let own = [("Identity", Variant::new("Songs\n")), ("DesktopEntry", Variant::new("org.a.Songs.desktop"))];
        read(&values(own.into()), &values(all), 7)
    }

    #[test]
    fn everything_that_a_player_says_is_read() {
        let track = ObjectPath::try_from("/track/1").unwrap();
        let said = player(
            "Playing",
            vec![
                ("mpris:trackid", Variant::from(track)),
                ("mpris:length", Variant::new(200_000_000_u64)),
                ("xesam:title", Variant::new("ไป\u{202e}\nทะเล")),
                ("xesam:artist", Variant::from(vec!["Ann", "", "Ben"])),
            ],
        );
        let music = &said.music;
        assert_eq!((music.program.as_str(), music.name.as_str()), ("org.a.Songs", "Songs"));
        assert_eq!((music.title.as_str(), music.artist.as_str()), ("ไป ทะเล", "Ann, Ben"));
        assert_eq!((music.plays, music.can_play, music.can_next, music.can_back), (true, true, true, false));
        let place = music.place.unwrap();
        assert_eq!((place.at, place.long, place.time, place.pace, place.can_seek), (61_500, 200_000, 7, 150, false));
        assert!(said.is_shown() && said.track == "/track/1");
    }

    #[test]
    fn nonsense_is_cut_and_never_fails() {
        let long = "ก".repeat(100_000);
        let said = player(
            "Dancing",
            vec![
                ("mpris:length", Variant::new(i64::MAX)),
                ("mpris:artUrl", Variant::new(7)),
                ("xesam:title", Variant::new(long.clone())),
                ("xesam:artist", Variant::from(vec![long; 100])),
            ],
        );
        let music = said.music;
        assert_eq!((music.title.chars().count(), music.artist.chars().count()), (200, 200));
        assert_eq!((music.place, music.cover, said.is_stopped), (None, None, true));
        assert!(!read(&Values::new(), &Values::new(), 0).is_shown());
    }

    #[test]
    fn a_film_without_a_title_has_the_name_of_its_file() {
        let film = |url| player("Paused", vec![("xesam:url", Variant::new(url))]).music.title;
        assert_eq!(film("file:///films/On%20the%20sea.mkv"), "On the sea");
        assert_eq!(film("https://example.org/watch?secret"), "");
    }

    #[test]
    fn a_cover_is_a_file_on_this_computer() {
        let here = concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml");
        assert_eq!(cover(&format!("file://{here}")).unwrap().name, here);
        assert_eq!(cover(&format!("file://host{}", here.replace('C', "%43"))).unwrap().name, here);
        let wrong = ["", here, "file://", "file:///", "file:///dev/zero", "file:///a%2", "file:///there/is/none.png"];
        for wrong in wrong.into_iter().chain(["http://a/b.png", "https://a/b.png", "data:image/png;base64,AAAA"]) {
            assert_eq!(cover(wrong), None, "{wrong}");
        }
    }
}
