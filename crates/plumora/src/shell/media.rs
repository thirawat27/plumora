//! What plays: the panel shows and changes it, and so do the keys for it.

use super::players::Song;
use super::*;
use serde_json::Value;
use std::time::Instant;

/// The players say by themselves what changes. This is for one that forgets it.
const PAUSE: Duration = Duration::from_secs(30);
/// How long a player may take to do what a button says, before it is asked how it is now.
const MOMENT: Duration = Duration::from_millis(400);
/// How high the card is, and the space above it.
pub(super) const CARD: f32 = 56.0;
pub(super) const SPACE: f32 = 10.0;

// The names of MPRIS, which players of all kinds follow.
pub(super) const START: &str = "org.mpris.MediaPlayer2.";
pub(super) const PLACE: &str = "/org/mpris/MediaPlayer2";
pub(super) const PLAYER: &str = "org.mpris.MediaPlayer2.Player";

/// What the panel knows about the players.
#[derive(Default)]
pub struct Media {
    pub(super) player: Option<Player>,
    /// When they are asked next.
    pub(super) due: Option<Instant>,
    /// Whether the card has come or gone, so that the panel needs another size.
    pub resized: bool,
}

/// A program that plays something, or could.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Player {
    /// Its name on the bus.
    pub name: String,
    pub playing: bool,
    pub(super) title: String,
    pub(super) artist: String,
    pub(super) can_go_back: bool,
    pub(super) can_go_on: bool,
}

/// Does what a key means. This happens in the program that the key has started, as with the sound:
/// the keys work even if no desktop runs.
pub fn change(words: &[String]) -> Option<Result<(), Box<dyn std::error::Error>>> {
    let [word] = words else { return None };
    let deed = match word.as_str() {
        "play" => "PlayPause",
        "pause" => "Pause",
        "next" => "Next",
        "previous" => "Previous",
        _ => return None,
    };
    let done = players().0.ok_or("no program plays anything".to_string()).and_then(|player| {
        let answer = call(&[&player.name, PLACE, PLAYER, deed]);
        answer.map(drop).ok_or_else(|| format!("{} does not answer", player.name))
    });
    Some(done.map_err(Into::into))
}

/// Asks a program on the bus of the person. One that hangs is not waited for, and none is started.
pub(super) fn call(words: &[&str]) -> Option<String> {
    let start = ["busctl", "--user", "--json=short", "--timeout=1", "--auto-start=no", "call"];
    crate::system::ask(&[&start, words].concat())
}

/// The player that the buttons and the keys are for.
pub(super) fn player() -> Option<Player> {
    players().0
}

/// The player that the buttons and the keys are for, and all of them with what they play.
fn players() -> (Option<Player>, Vec<(Player, Song)>) {
    let bus = "org.freedesktop.DBus";
    let names = call(&[bus, "/org/freedesktop/DBus", bus, "ListNames"]);
    let names = names.map(|answer| read_names(&answer)).unwrap_or_default();
    let about = |name: &String| {
        let all = call(&[name, PLACE, "org.freedesktop.DBus.Properties", "GetAll", "s", PLAYER])?;
        Some((read_player(name, &all)?, Song::read(&all)?))
    };
    let all: Vec<(Player, Song)> = names.iter().filter_map(about).collect();
    // A key starts a program of its own, so that the last one is remembered in a file.
    let file = crate::socket().map(|socket| socket.with_file_name("undora-player"));
    let last = file.as_ref().and_then(|file| std::fs::read_to_string(file).ok()).unwrap_or_default();
    let player = choose(all.iter().map(|(player, _)| player.clone()).collect(), &last);
    if let (Some(file), Some(player)) = (file, &player)
        && player.playing
        && player.name != last
        && let Err(error) = std::fs::write(&file, &player.name)
    {
        eprintln!("{}: {error}", file.display());
    }
    (player, all)
}

/// Tells whenever a player comes, goes, or plays something else. It only comes back with an error.
pub fn hear_changes(tell: &dyn Fn()) -> Result<(), Box<dyn std::error::Error>> {
    use zbus::blocking::{Connection, MessageIterator, fdo::DBusProxy};
    let connection = Connection::session()?;
    let bus = DBusProxy::new(&connection)?;
    let rules = [
        "type='signal',interface='org.freedesktop.DBus.Properties',member='PropertiesChanged',\
         path='/org/mpris/MediaPlayer2'",
        "type='signal',sender='org.freedesktop.DBus',member='NameOwnerChanged',\
         arg0namespace='org.mpris.MediaPlayer2'",
    ];
    for rule in rules {
        bus.add_match_rule(rule.try_into()?)?;
    }
    for message in MessageIterator::from(connection) {
        let message = message?;
        let header = message.header();
        let member = header.member().map(|member| member.as_str().to_string()).unwrap_or_default();
        if member == "PropertiesChanged" || member == "NameOwnerChanged" {
            tell();
            // Some players tell each part of a song in a message of its own.
            std::thread::sleep(MOMENT / 2);
        }
    }
    Err("the bus has gone".into())
}

/// The place of the picture of what plays, if it is a file on this computer.
pub(super) fn picture_of(player: &Player) -> Option<PathBuf> {
    let words = [&player.name, PLACE, "org.freedesktop.DBus.Properties", "Get", "ss", PLAYER, "Metadata"];
    let answer: Value = serde_json::from_str(&call(&words)?).ok()?;
    crate::desk::path_of(answer["data"][0]["data"]["mpris:artUrl"]["data"].as_str()?)
}

/// The one that is heard, else the one that was heard last: what a key has paused goes on with the
/// same key, also if another player waits.
fn choose(mut players: Vec<Player>, last: &str) -> Option<Player> {
    let index = players.iter().position(|player| player.playing);
    let index = index.or_else(|| players.iter().position(|player| player.name == last)).unwrap_or(0);
    (index < players.len()).then(|| players.swap_remove(index))
}

/// The players among all names on the bus, which has no order for them.
fn read_names(answer: &str) -> Vec<String> {
    let answer: Value = serde_json::from_str(answer).unwrap_or_default();
    let names = answer["data"][0].as_array().into_iter().flatten().filter_map(Value::as_str);
    let mut names: Vec<String> = names.filter(|name| name.starts_with(START)).map(str::to_string).collect();
    names.sort();
    names
}

/// Not every player has everything.
fn read_player(name: &str, answer: &str) -> Option<Player> {
    let answer: Value = serde_json::from_str(answer).ok()?;
    let about = answer["data"][0].as_object()?;
    let get = |key: &str| about.get(key).map_or(&Value::Null, |value| &value["data"]);
    let song = |key: &str| &get("Metadata")[key]["data"];
    // Some give one name in place of a list.
    let artist = match song("xesam:artist") {
        Value::Array(names) => names.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", "),
        other => other.as_str().unwrap_or_default().to_string(),
    };
    let title = song("xesam:title").as_str().filter(|title| !title.trim().is_empty());
    let file = || song("xesam:url").as_str().and_then(file_name).unwrap_or_default();
    Some(Player {
        name: name.to_string(),
        playing: get("PlaybackStatus") == "Playing",
        title: clean(&title.map_or_else(file, str::to_string)),
        artist: clean(&artist),
        can_go_back: get("CanGoPrevious") == true,
        can_go_on: get("CanGoNext") == true,
    })
}

/// The name of a file without its ending, which says more than nothing about a song without a title.
fn file_name(address: &str) -> Option<String> {
    let name = decoded(address.strip_prefix("file://")?.rsplit('/').next()?)?;
    Some(name.rsplit_once('.').map_or(name.as_str(), |(name, _)| name).to_string())
}

/// The file on this computer that an address means.
pub(super) fn file_path(address: &str) -> Option<PathBuf> {
    let path = PathBuf::from(decoded(address.strip_prefix("file://")?)?);
    path.is_absolute().then_some(path)
}

fn decoded(text: &str) -> Option<String> {
    let mut rest = text.bytes();
    let mut name = Vec::new();
    while let Some(byte) = rest.next() {
        let mut digit = || char::from(rest.next()?).to_digit(16);
        name.push(if byte == b'%' { (digit()? * 16 + digit()?) as u8 } else { byte });
    }
    String::from_utf8(name).ok()
}

/// One line of a text that any page of the web can have written, without signs that turn its
/// direction, and no longer than a card can ever show.
pub fn clean(text: &str) -> String {
    const LONGEST: usize = 120;
    let turns = |c: &char| matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}');
    let text = text.chars().filter(|c| !turns(c)).map(|c| if c.is_control() { ' ' } else { c });
    let text: String = text.take(4 * LONGEST).collect();
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    text.chars().take(LONGEST).collect()
}

impl Media {
    /// The name of the player on the card, on the bus.
    pub(super) fn player_name(&self) -> Option<&str> {
        self.player.as_ref().map(|player| player.name.as_str())
    }
}

impl Shell {
    pub(super) fn has_card(&self) -> bool {
        self.media.player.is_some()
    }

    /// How much higher the panel is for the card.
    pub(super) fn media_height(&self) -> f32 {
        if self.has_card() { self.height_of_card(CARD) + SPACE } else { 0.0 }
    }

    /// Asks who plays, when the panel opens and as long as it is open.
    pub(super) fn follow_media(&mut self, ui: &mut Ui) {
        if self.open != Some(View::Quick) {
            return self.forget_players();
        }
        let now = Instant::now();
        let mut due = self.media.due.unwrap_or(now);
        if due <= now {
            due = now + PAUSE;
            // An answer that comes after the next question would never be heard.
            self.hear_players_change();
            if self.worker.is_busy("media") {
                due = now + MOMENT;
            } else {
                self.worker.ask("media", players, Self::hear_players);
            }
        }
        self.media.due = Some(due);
        ui.ctx.request_repaint_after(due - now);
    }

    /// Asks once who plays, for the card on the desktop.
    pub(super) fn ask_players(&mut self) {
        self.worker.ask("media", players, Self::hear_players);
    }

    pub(super) fn has_player(&self) -> bool {
        self.media.player.is_some()
    }

    /// All that the card shows.
    pub(super) fn media_face(&self) -> String {
        format!("{:?}, {}", self.media.player, self.has_cover())
    }

    pub(super) fn hear_player(&mut self, player: Option<Player>) {
        self.media.resized |= self.media.player.is_some() != player.is_some();
        self.media.player = player;
    }

    /// The card of what plays, below `top`. Where it `can_grow`, it can show more about the song.
    pub(super) fn show_media(&mut self, ui: &mut Ui, area: Rect, top: f32, can_grow: bool) {
        let Some(player) = &self.media.player else { return };
        let (color, quiet, ground) = (ui.surface.text(), ui.surface.secondary(), ui.surface.fill());
        let height = if can_grow { self.height_of_card(CARD) } else { CARD };
        let all = rect(area.min.x, top + SPACE, area.width(), height);
        ui.painter().fill(all, 12.0, ground);
        let card = rect(all.min.x, all.min.y, all.width(), CARD);
        let can_unfold = can_grow && self.can_unfold(CARD);
        let is_large = all.height() > CARD;
        let height = if is_large { CARD - 8.0 } else { CARD };
        let names = rect(card.min.x, card.min.y, card.width() - 3.0 * 36.0 - 12.0, height);
        let unfolds = can_unfold && spot(ui, "card", self.turn(card, names), false).clicked;
        let start = if self.has_cover() { 58.0 } else { 14.0 };
        self.show_cover(ui, card);
        group(ui, card, self.say(Word::Media));

        const SIDE: f32 = 36.0;
        let buttons = rect(card.max.x - 8.0 - 3.0 * SIDE, card.min.y + 10.0, 3.0 * SIDE, SIDE);
        let line = |top: f32, height: f32| {
            let left = card.min.x + start;
            let sign = if can_unfold { 18.0 } else { 0.0 };
            self.turn(card, rect(left, card.min.y + top, buttons.min.x - 8.0 - sign - left, height))
        };
        if can_unfold {
            let sign = self.turn(card, rect(buttons.min.x - 24.0, card.min.y, 16.0, CARD));
            let icon = if is_large { icons::CHEVRON_UP } else { icons::CHEVRON_DOWN };
            ui.painter().icon(sign.center(), 14.0, icon, quiet);
        }
        let title = if player.title.is_empty() { self.say(Word::Music) } else { &player.title };
        let bold = TextStyle::new(13.5).weight(Weight::Bold).max_lines(1);
        if player.artist.is_empty() {
            self.write(ui, line(0.0, CARD), title, bold, color);
        } else {
            self.write(ui, line(9.0, 19.0), title, bold, color);
            self.write(ui, line(28.0, 19.0), &player.artist, TextStyle::new(12.0).max_lines(1), quiet);
        }

        // They stand on the other side for a language that is read from the right, but in the same
        // order: a tape runs to the right everywhere.
        let buttons = self.turn(card, buttons);
        let icon = if player.playing { icons::PAUSE } else { icons::PLAY };
        let ways = [
            (icons::SKIP_PREVIOUS, player.can_go_back, "Previous", Word::PreviousPiece),
            (icon, true, "PlayPause", if player.playing { Word::OnlyPause } else { Word::Play }),
            (icons::SKIP_NEXT, player.can_go_on, "Next", Word::NextPiece),
        ];
        let mut pressed = None;
        for (index, (icon, can, deed, word)) in ways.into_iter().enumerate() {
            let place = rect(buttons.min.x + SIDE * index as f32, buttons.min.y, SIDE, SIDE);
            if can {
                let r = spot(ui, ("media", index), place, false);
                named(ui, &r, self.say(word));
                pressed = r.clicked.then_some(deed).or(pressed);
            }
            ui.painter().icon(place.center(), 19.0, icon, if can { color } else { color.fade(0.35) });
        }
        let playing = player.playing;
        if let Some(deed) = pressed {
            self.press_media(deed);
            ui.ctx.request_repaint();
        }
        self.show_song(ui, all, playing, CARD);
        if unfolds {
            self.unfold_card();
            ui.ctx.request_repaint();
        }
    }

    /// Tells the player on the card. Not in the lane, where a second click would replace the first.
    pub(super) fn press_media(&mut self, deed: &str) {
        let Some(player) = &mut self.media.player else { return };
        run(&[
            "busctl",
            "--user",
            "--timeout=1",
            "--auto-start=no",
            "call",
            &player.name,
            PLACE,
            PLAYER,
            deed,
        ]);
        if deed == "PlayPause" {
            player.playing = !player.playing;
        }
        // What is asked just now is not yet about this.
        self.worker.forget("media");
        self.media.due = Some(Instant::now() + MOMENT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::tests::frame;
    use alovira::context::Repaint;

    /// What `busctl` answers for a player, with this in its metadata.
    fn answer(status: &str, song: &str) -> String {
        format!(
            r#"{{"type":"a{{sv}}","data":[{{"PlaybackStatus":{{"type":"s","data":"{status}"}},"Volume":{{"type":"d","data":1}},"Metadata":{{"type":"a{{sv}}","data":{{{song}}}}},"CanGoNext":{{"type":"b","data":true}},"CanGoPrevious":{{"type":"b","data":false}}}}]}}"#
        )
    }

    fn named(name: &str, playing: bool) -> Player {
        Player { name: name.to_string(), playing, ..Default::default() }
    }

    #[test]
    fn only_players_are_found_on_the_bus() {
        let answer = r#"{"type":"as","data":[["org.freedesktop.DBus",":1.7","org.mpris.MediaPlayer2.vlc","org.mpris.MediaPlayer2.firefox.instance_1_23","fr.emersion.Mako"]]}"#;
        assert_eq!(
            read_names(answer),
            ["org.mpris.MediaPlayer2.firefox.instance_1_23", "org.mpris.MediaPlayer2.vlc"]
        );
        for nobody in [r#"{"type":"as","data":[["org.freedesktop.DBus"]]}"#, r#"{"type":"as","da"#, "[]", ""]
        {
            assert!(read_names(nobody).is_empty());
        }
    }

    #[test]
    fn what_a_player_plays_is_read() {
        let song = r#""xesam:title":{"type":"s","data":"เพลง \"A\""},"xesam:artist":{"type":"as","data":["Björk","坂本龍一"]},"mpris:length":{"type":"x","data":1000}"#;
        let wanted = Player {
            name: "a".to_string(),
            playing: true,
            title: "เพลง \"A\"".to_string(),
            artist: "Björk, 坂本龍一".to_string(),
            can_go_back: false,
            can_go_on: true,
        };
        assert_eq!(read_player("a", &answer("Playing", song)), Some(wanted));
        // A page of the web often tells only a title, and some players one name in place of a list.
        let read = |song: &str| read_player("a", &answer("Paused", song)).unwrap();
        let page = read(r#""xesam:title":{"type":"s","data":"Page"}"#);
        assert_eq!((page.playing, page.title.as_str(), page.artist.as_str()), (false, "Page", ""));
        assert_eq!(read(r#""xesam:artist":{"type":"s","data":"One"}"#).artist, "One");
        assert_eq!(read_player("a", r#"{"type":"a{sv}","data":[{}]}"#), Some(named("a", false)));
        let file = |address: &str| read(&format!(r#""xesam:url":{{"type":"s","data":"{address}"}}"#)).title;
        assert_eq!(file("file:///tmp/%E0%B8%81%20a.b.mp3"), "ก a.b");
        for other in ["https://a.org/b.mp3", "file:///tmp/%E0.mp3", "file:///tmp/a%2", "file:///tmp/%zz"] {
            assert_eq!(file(other), "");
        }
        for broken in ["", "[]", r#"{"type":"a{sv}","data":[{"PlaybackStatus":"#, r#"{"data":7}"#] {
            assert_eq!(read_player("a", broken), None);
        }
    }

    #[test]
    fn a_title_cannot_disturb_the_panel() {
        assert_eq!(clean(" a\n\tb\u{1b}[31m\u{202E}c\u{2069}\u{7} "), "a b [31mc");
        assert_eq!(clean(&"ก".repeat(100_000)).chars().count(), 120);
        assert_eq!(clean("\n \u{202E}"), "");
        // A family of emoji hangs together by a sign that nobody sees.
        assert_eq!(clean("👨\u{200D}👩"), "👨\u{200D}👩");
    }

    #[test]
    fn who_is_heard_goes_first_and_then_who_was_heard_last() {
        let chosen = |players: &[(&str, bool)], last: &str| {
            let players = players.iter().map(|(name, playing)| named(name, *playing)).collect();
            choose(players, last).map(|player| player.name)
        };
        assert_eq!(chosen(&[], "a"), None);
        assert_eq!(chosen(&[("a", false), ("b", true)], "a").as_deref(), Some("b"));
        assert_eq!(chosen(&[("a", false), ("b", false)], "b").as_deref(), Some("b"));
        assert_eq!(chosen(&[("a", false), ("b", false)], "gone").as_deref(), Some("a"));
    }

    #[test]
    fn other_words_are_not_for_the_players() {
        for words in [&["panel"][..], &["play", "now"], &[]] {
            assert!(change(&words.iter().map(|word| word.to_string()).collect::<Vec<_>>()).is_none());
        }
    }

    #[test]
    fn nobody_is_asked_while_the_panel_is_closed() {
        let language = Language::new(0);
        let mut shell = Shell { screen: (1366, 768), still: true, language, ..Default::default() };
        let mut ctx = Context::default();
        frame(&mut shell, &mut ctx, View::Quick, Vec::new());
        assert!(shell.media.due.is_none() && !shell.worker.is_busy("media"));
        shell.open = Some(View::Quick);
        let output = frame(&mut shell, &mut ctx, View::Quick, Vec::new());
        assert!(shell.media.due.is_some());
        assert!(!matches!(output.repaint, Repaint::Wait));
    }

    #[test]
    fn the_panel_grows_when_a_player_comes() {
        let mut shell = Shell { screen: (1920, 1080), ..Default::default() };
        let (_, before) = shell.size(View::Quick);
        shell.hear_player(Some(named("a", true)));
        assert_eq!(shell.size(View::Quick).1 - before, 66);
        assert!(std::mem::take(&mut shell.media.resized));
        shell.hear_player(Some(named("b", true)));
        assert!(!shell.media.resized);
        shell.hear_player(None);
        assert!(shell.media.resized && shell.size(View::Quick).1 == before);
    }

    #[test]
    fn nothing_leaves_the_panel_on_a_very_low_screen() {
        use crate::system::pipes::{Ear, Sounds};
        let mut ctx = Context::default();
        for (count, brightness) in [(0, None), (2, None), (3, Some(0.5))] {
            let mut shell = Shell { screen: (910, 512), still: true, brightness, ..Default::default() };
            shell.hear_player(Some(Player { title: "A".into(), artist: "B".into(), ..Default::default() }));
            let ear = |number| Ear { name: format!("Call {number}"), file: String::new(), camera: false };
            shell.sound.now =
                Sounds { there: true, ears: (0..count).map(ear).collect(), ..Default::default() };
            let (width, height) = shell.size(View::Quick);
            let inside = rect(0.0, 0.0, width as f32, height as f32).shrink(MARGIN);
            let output = frame(&mut shell, &mut ctx, View::Quick, Vec::new());
            for draw in &output.draws.draws {
                if let alovira::internals::paint::Op::Text { origin, layout, .. } = &draw.op {
                    let end = *origin + layout.size;
                    assert!(
                        inside.contains(*origin) && inside.contains(end),
                        "{count}: {origin:?} to {end:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn the_calendar_fits_beside_the_card_on_a_low_screen() {
        let mut ctx = Context::default();
        for language in [0, 2, 11] {
            let language = Language::new(language);
            let brightness = Some(0.5);
            let mut shell =
                Shell { screen: (1024, 768), still: true, language, brightness, ..Default::default() };
            let title = "Название, которое намного длиннее, чем карточка ".repeat(3);
            shell.hear_player(Some(Player { title, artist: "A".repeat(120), ..Default::default() }));
            let (width, height) = shell.size(View::Quick);
            let inside = rect(0.0, 0.0, width as f32, height as f32).shrink(MARGIN + 15.0);
            // Among a year of months are some with six weeks.
            for month in 0..12 {
                shell.turned = month;
                let output = frame(&mut shell, &mut ctx, View::Quick, Vec::new());
                let mut lines = 0;
                for draw in &output.draws.draws {
                    if let alovira::internals::paint::Op::Text { origin, layout, .. } = &draw.op {
                        let end = *origin + layout.size;
                        assert!(inside.contains(*origin) && inside.contains(end), "{origin:?} to {end:?}");
                        lines += 1;
                    }
                }
                // More than the messages, which would be there without room for the calendar.
                assert!(lines > 28 + 7, "{lines}");
            }
        }
    }

    #[test]
    fn the_buttons_of_the_player_have_names() {
        let mut shell = told::tests::desktop();
        let player =
            Player { can_go_back: true, can_go_on: true, title: "Song".into(), ..named("vlc", true) };
        shell.media.player = Some(player);
        // Nobody is asked while this is there.
        shell.media.due = Some(Instant::now() + Duration::from_secs(60));
        let parts = told::tests::go_through(&mut shell, View::Quick);
        for name in ["Previous track", "Pause", "Next track"] {
            assert!(told::tests::has(&parts, Role::Button, name), "{name}");
        }
    }
}
