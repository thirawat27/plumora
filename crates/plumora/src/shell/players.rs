//! More about what plays: how far it is, its cover, whether it repeats, and who else plays something. The
//! players say by themselves when that changes.

use super::media::{PLACE, PLAYER, Player, START, file_path};
use super::*;
use crate::dbus::{Connection, MessageIterator};
use serde_json::Value;
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::Instant;
use zbus::MatchRule;
use zbus::message::Type;

/// The line below the card, with the position and what is beside it, and the one with the players.
const LINE: f32 = 36.0;
/// How large the cover is, and how large its picture, for screens with small points.
const COVER: f32 = 44.0;
const PIXELS: u32 = 132;
/// How the names of these pictures begin.
const COVERS: &str = "undora-cover-";
/// What one step of the wheel moves, in microseconds.
const STEP: i64 = 5_000_000;

/// What a player says about a song, beside its name.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Song {
    /// In microseconds, like the position. 0 is unknown.
    length: i64,
    position: i64,
    /// When it was there.
    since: Instant,
    /// How it is called on the bus, for the player.
    track: String,
    cover: String,
    can_seek: bool,
    shuffles: Option<bool>,
    repeats: Option<Repeat>,
}

impl Default for Song {
    fn default() -> Self {
        Self {
            length: 0,
            position: 0,
            since: Instant::now(),
            track: String::new(),
            cover: String::new(),
            can_seek: false,
            shuffles: None,
            repeats: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Repeat {
    Nothing,
    One,
    All,
}

/// In the words of MPRIS, and in the order in which a click goes through them.
const REPEATS: [(Repeat, &str); 3] =
    [(Repeat::Nothing, "None"), (Repeat::All, "Playlist"), (Repeat::One, "Track")];

/// Longer than anything that somebody plays: a year.
const LONGEST: i64 = 366 * 86_400 * 1_000_000;

/// A path of 4096 bytes in which each of them is written as a number.
const LONGEST_ADDRESS: usize = 3 * 4096 + 7;

impl Song {
    /// From the same answer as `read_player`. Any page of the web can have written it.
    pub(super) fn read(answer: &str) -> Option<Self> {
        let answer: Value = serde_json::from_str(answer).ok()?;
        let about = answer["data"][0].as_object()?;
        let get = |key: &str| about.get(key).map_or(&Value::Null, |value| &value["data"]);
        let song = |key: &str| &get("Metadata")[key]["data"];
        // Some give a number without a sign, and some a broken one.
        let time = |value: &Value| {
            let time = value.as_i64().or_else(|| value.as_f64().map(|time| time as i64));
            time.unwrap_or_default().clamp(0, LONGEST)
        };
        let text = |value: &Value| value.as_str().unwrap_or_default().to_string();
        let repeats = get("LoopStatus").as_str();
        Some(Self {
            length: time(song("mpris:length")),
            position: time(get("Position")),
            since: Instant::now(),
            // It becomes a word of a command, where only a path of the bus belongs.
            track: Some(text(song("mpris:trackid")))
                .filter(|track| track.starts_with('/'))
                .unwrap_or_default(),
            // One in the web is not fetched, and one that is the picture itself can be as long as it likes.
            cover: Some(text(song("mpris:artUrl")))
                .filter(|address| address.starts_with("file://") && address.len() <= LONGEST_ADDRESS)
                .unwrap_or_default(),
            can_seek: get("CanSeek") == true,
            shuffles: get("Shuffle").as_bool(),
            repeats: REPEATS.iter().find(|(_, name)| Some(*name) == repeats).map(|(repeat, _)| *repeat),
        })
    }

    /// Where it is now, in microseconds.
    fn now(&self, playing: bool) -> i64 {
        let passed = if playing { self.since.elapsed().as_micros() as i64 } else { 0 };
        let end = if self.length > 0 { self.length } else { LONGEST };
        self.position.saturating_add(passed).clamp(0, end)
    }

    /// Whether there is more to show than a name and three buttons.
    fn has_more(&self) -> bool {
        self.length > 0 || self.shuffles.is_some() || self.repeats.is_some()
    }
}

/// What the panel knows about all of them.
#[derive(Default)]
pub(super) struct Players {
    pub song: Song,
    pub all: Vec<Player>,
    /// The one that the person has chosen, until it is gone.
    picked: Option<String>,
    /// Whether the card is large although the screen is low.
    is_open: bool,
    /// The song and the address of its cover, and the picture once there is one.
    pub(super) cover: ((String, String), Option<PathBuf>),
    ears: Option<Arc<Mutex<Ears>>>,
    asked: Option<Instant>,
    /// How far the wheel has turned since the last step.
    turned: f32,
}

/// A thread that listens to the players while the panel is open.
struct Ears {
    is_wanted: bool,
    is_there: bool,
}

/// Tells of every change of a player. It ends with the first one after which nobody wants to hear more.
fn listen(ears: &Mutex<Ears>, tell: impl Fn() -> bool) -> zbus::Result<()> {
    let bus = Connection::session()?;
    let signals = || MatchRule::builder().msg_type(Type::Signal);
    bus.add_match_rule(signals().path(PLACE).build()?)?;
    let space = START.trim_end_matches('.');
    let owners = signals().sender("org.freedesktop.DBus").member("NameOwnerChanged");
    bus.add_match_rule(owners.arg0ns(space).build()?)?;
    for message in MessageIterator::from(&bus) {
        let message = message?;
        let header = message.header();
        let member = header.member().map(|member| member.as_str().to_string()).unwrap_or_default();
        if !["PropertiesChanged", "Seeked", "NameOwnerChanged"].contains(&member.as_str()) {
            continue;
        }
        {
            let mut ears = ears.lock().unwrap_or_else(|error| error.into_inner());
            if !ears.is_wanted {
                ears.is_there = false;
                return Ok(());
            }
        }
        if !tell() {
            return Ok(());
        }
    }
    Ok(())
}

impl Shell {
    /// The players are asked now, and from now on their changes are heard.
    pub(super) fn hear_players_change(&mut self) {
        self.players.asked = Some(Instant::now());
        if let Some(ears) = &self.players.ears {
            let mut ears = ears.lock().unwrap_or_else(|error| error.into_inner());
            if ears.is_there {
                ears.is_wanted = true;
                return;
            }
        }
        let ears = Arc::new(Mutex::new(Ears { is_wanted: true, is_there: true }));
        self.players.ears = Some(ears.clone());
        let teller = self.worker.teller();
        std::thread::spawn(move || {
            if let Err(error) = listen(&ears, || teller.tell(Self::ask_players_soon)) {
                eprintln!("changes of the players are not heard: {error}");
            }
            ears.lock().unwrap_or_else(|error| error.into_inner()).is_there = false;
        });
    }

    /// Once for all changes within a moment: some programs tell of the same one again and again.
    fn ask_players_soon(&mut self) {
        const AT_MOST: Duration = Duration::from_millis(300);
        if self.open != Some(View::Quick) {
            return self.forget_players();
        }
        self.media.due = self.players.asked.map(|asked| asked + AT_MOST);
    }

    /// Nobody looks any more.
    pub(super) fn forget_players(&mut self) {
        if let Some(ears) = &self.players.ears {
            ears.lock().unwrap_or_else(|error| error.into_inner()).is_wanted = false;
        }
    }

    /// Takes over all players, of which the last one that was heard is the one for the keys.
    pub(super) fn hear_players(&mut self, (first, all): (Option<Player>, Vec<(Player, Song)>)) {
        let picked = self.players.picked.take();
        let find = |name: &str| all.iter().find(|(player, _)| player.name == name);
        self.players.picked = picked.filter(|name| find(name).is_some());
        let name = self.players.picked.clone().or(first.map(|player| player.name));
        let shown = name.and_then(|name| find(&name)).cloned();
        let before = self.media_height();
        let (player, song) = shown.unzip();
        self.players.song = song.unwrap_or_default();
        self.players.all = all.into_iter().map(|(player, _)| player).collect();
        self.hear_player(player);
        self.media.resized |= self.media_height() != before;
        self.follow_cover();
    }

    /// Makes a small picture of another cover. One in the web is not fetched: a song would tell a stranger
    /// that it is played.
    fn follow_cover(&mut self) {
        let song = &self.players.song;
        // Some write every cover into the same file.
        let about = (song.track.clone(), song.cover.clone());
        if self.players.cover.0 == about {
            return;
        }
        let file = file_path(&about.1);
        self.players.cover.0 = about;
        let Some(file) = file else {
            // That of the song before can still be on its way.
            self.worker.forget("cover");
            return self.take_cover(None);
        };
        self.worker.ask("cover", move || small_cover(&file), Self::take_cover);
    }

    fn take_cover(&mut self, picture: Option<PathBuf>) {
        let before = std::mem::replace(&mut self.players.cover.1, picture);
        let now = self.players.cover.1.as_deref();
        // Those that came too late were never shown, and nobody else takes them away.
        let folder =
            std::env::var_os("XDG_RUNTIME_DIR").and_then(|folder| Path::new(&folder).read_dir().ok());
        let is_cover = |name: &std::ffi::OsStr| name.as_encoded_bytes().starts_with(COVERS.as_bytes());
        let late = folder.into_iter().flatten().flatten().filter(|entry| is_cover(&entry.file_name()));
        for old in late.map(|entry| entry.path()).chain(before).filter(|old| Some(old.as_path()) != now) {
            _ = std::fs::remove_file(old);
        }
    }

    /// How high the card is.
    pub(super) fn height_of_card(&self, plain: f32) -> f32 {
        let lines = usize::from(self.players.song.has_more()) + usize::from(self.players.all.len() > 1);
        let more = lines as f32 * LINE;
        // The panel with the calendar, and this card in it.
        let usual = self.usual_height();
        let all =
            usual + self.height_of_watchers() + self.prints_height() + plain + more + 10.0 + 2.0 * MARGIN;
        let has_room = self.screen.1 as f32 - BAR_ZONE - self.board_height() >= all;
        if has_room || self.players.is_open { plain + more } else { plain }
    }

    /// Whether a click makes the card larger or smaller.
    pub(super) fn can_unfold(&self, plain: f32) -> bool {
        let is_large = self.height_of_card(plain) > plain;
        self.players.is_open || !is_large && (self.players.song.has_more() || self.players.all.len() > 1)
    }

    pub(super) fn unfold_card(&mut self) {
        self.players.is_open = !self.players.is_open;
        self.media.resized = true;
    }

    pub(super) fn has_cover(&self) -> bool {
        self.players.cover.1.is_some()
    }

    pub(super) fn show_cover(&self, ui: &mut Ui, card: Rect) {
        let Some(cover) = &self.players.cover.1 else { return };
        let place = self.turn(card, rect(card.min.x + 6.0, card.min.y + 6.0, COVER, COVER));
        if let Some(cover) = picture(ui, cover) {
            ui.painter().image(place, 8.0, cover);
        }
    }

    /// What stands below the names and the buttons, if the card is so large.
    pub(super) fn show_song(&mut self, ui: &mut Ui, card: Rect, playing: bool, plain: f32) {
        if self.players.song.can_seek && self.players.song.length > 0 {
            self.seek_by_wheel(ui, card, playing);
        }
        if card.height() <= plain {
            return;
        }
        let mut line = rect(card.min.x + 8.0, card.min.y + plain - 6.0, card.width() - 16.0, LINE);
        if self.players.song.has_more() {
            self.show_position(ui, line, playing);
            line = line.translate(vec2(0.0, LINE));
        }
        if self.players.all.len() > 1 {
            self.show_players(ui, line);
        }
    }

    fn show_position(&mut self, ui: &mut Ui, line: Rect, playing: bool) {
        const SIDE: f32 = 32.0;
        let song = self.players.song.clone();
        let (color, accent) = (ui.surface.text(), ui.ctx.theme.accent);
        let mut middle = line;
        // Time runs to the right for everybody.
        if let Some(on) = song.shuffles {
            let place = rect(line.min.x, line.min.y + 2.0, SIDE, SIDE);
            let r = spot(ui, "shuffle", place, false);
            told::tell(ui, (r.id, r.rect), Role::Switch, self.say(Word::MixPieces), |node| node.toggled(on));
            ui.painter().icon(place.center(), 17.0, icons::SHUFFLE, if on { accent } else { color });
            if on {
                ui.painter().fill(dot_below(place), Corners::Capsule, accent);
            }
            if r.clicked {
                self.players.song.shuffles = Some(!on);
                self.tell_player("Shuffle", "b", if on { "false" } else { "true" });
            }
            middle.min.x += SIDE + 2.0;
        }
        if let Some(now) = song.repeats {
            let place = rect(line.max.x - SIDE, line.min.y + 2.0, SIDE, SIDE);
            let r = spot(ui, "repeat", place, false);
            let one = if now == Repeat::One { ": 1" } else { "" };
            let name = format!("{}{one}", self.say(Word::RepeatIt));
            told::tell(ui, (r.id, r.rect), Role::Switch, &name, |node| node.toggled(now != Repeat::Nothing));
            let ink = if now == Repeat::Nothing { color } else { accent };
            ui.painter().icon(place.center(), 17.0, icons::REPEAT, ink);
            if now != Repeat::Nothing {
                ui.painter().fill(dot_below(place), Corners::Capsule, accent);
            }
            if now == Repeat::One {
                let bold = TextStyle::new(8.5).weight(Weight::Bold).max_lines(1);
                write(ui, place, "1", bold, ink, 0.5);
            }
            if r.clicked {
                let index = REPEATS.iter().position(|(repeat, _)| *repeat == now).unwrap_or_default();
                let (next, name) = REPEATS[(index + 1) % REPEATS.len()];
                self.players.song.repeats = Some(next);
                self.tell_player("LoopStatus", "s", name);
            }
            middle.max.x -= SIDE + 2.0;
        }
        if song.length <= 0 {
            return;
        }
        let now = song.now(playing);
        let style = TextStyle::new(11.5).max_lines(1);
        let quiet = ui.surface.secondary();
        let [begun, all] = [now, song.length].map(|time| timer::clock(time as u64 / 1_000_000));
        let wide = width_of(ui, &all, &style, 70.0).max(width_of(ui, &begun, &style, 70.0)) + 2.0;
        let start = rect(middle.min.x + 2.0, middle.min.y, wide, LINE);
        write(ui, start, &begun, style, quiet, 1.0);
        let end = rect(middle.max.x - wide - 2.0, middle.min.y, wide, LINE);
        write(ui, end, &all, style, quiet, 0.0);
        let bar = rect(start.max.x + 4.0, middle.min.y + 2.0, end.min.x - start.max.x - 8.0, 32.0);
        let part = now as f32 / song.length as f32;
        if song.can_seek {
            let mut to = part;
            let name = self.say(Word::SongPosition);
            ui.at(Id::new("position"), bar, |ui| {
                ui.add(Slider::new(name, &mut to, 0.0..=1.0).width(bar.width()));
            });
            if to != part {
                self.seek((f64::from(to) * song.length as f64) as i64);
            }
        } else {
            let track = rect(bar.min.x + 4.0, bar.center().y - 2.0, bar.width() - 8.0, 4.0);
            let ground = ui.surface.strong_fill();
            ui.painter().fill(track, Corners::Capsule, ground);
            let full = rect(track.min.x, track.min.y, (track.width() * part).max(4.0), 4.0);
            ui.painter().fill(full, Corners::Capsule, accent);
        }
        if playing {
            // The next second.
            let rest = 1_000_000 - now % 1_000_000;
            ui.ctx.request_repaint_after(Duration::from_micros(rest as u64 + 2_000));
        }
    }

    /// All players side by side, each with its icon. A click takes another one onto the card.
    fn show_players(&mut self, ui: &mut Ui, line: Rect) {
        let shown = self.media.player_name().map(str::to_string);
        // More would have no room, and nobody has so many.
        let all: Vec<(String, bool)> =
            self.players.all.iter().take(8).map(|player| (player.name.clone(), player.playing)).collect();
        let mut left = line.min.x;
        for (index, (name, playing)) in all.into_iter().enumerate() {
            let place = self.turn(line, rect(left, line.min.y, 38.0, 32.0));
            left += 42.0;
            let is_shown = shown.as_deref() == Some(&name);
            let r = spot(ui, ("player", index), place, is_shown);
            let sign = Rect::from_center_size(place.center(), vec2(22.0, 22.0));
            let short = short_name(&name);
            let app = self.app_with_sound(&short, &short);
            let called = app.map_or(&short[..], |app| &app.name).to_string();
            told::tell(ui, (r.id, r.rect), Role::Radio, &called, |node| node.selected(is_shown));
            match app.and_then(|app| app.icon.as_deref()) {
                Some(icon) if let Some(icon) = picture(ui, icon) => ui.painter().image(sign, 0.0, icon),
                _ => show_drawing(ui, sign, "media"),
            }
            let accent = ui.ctx.theme.accent;
            if playing {
                ui.painter().fill(dot_below(place), Corners::Capsule, accent);
            }
            if r.clicked && !is_shown {
                self.players.picked = Some(name);
                self.media.due = None;
                self.worker.forget("media");
                ui.ctx.request_repaint();
            }
        }
    }

    fn seek_by_wheel(&mut self, ui: &mut Ui, card: Rect, playing: bool) {
        let turned = ui.ctx.input.scroll.y;
        if turned == 0.0 || !ui.ctx.input.pointer.is_some_and(|at| card.contains(at)) {
            return;
        }
        // One step of most wheels. A touchpad sends many small ones.
        const NOTCH: f32 = 15.0;
        self.players.turned += turned;
        if self.players.turned.abs() >= NOTCH {
            let way = if self.players.turned > 0.0 { STEP } else { -STEP };
            self.players.turned = 0.0;
            let song = &self.players.song;
            self.seek((song.now(playing) + way).clamp(0, song.length));
        }
    }

    fn seek(&mut self, position: i64) {
        let song = &mut self.players.song;
        (song.position, song.since) = (position, Instant::now());
        let (Some(name), track) = (self.media.player_name().map(str::to_string), song.track.clone()) else {
            return;
        };
        self.media.due = Some(Instant::now() + Duration::from_secs(1));
        self.worker.forget("media");
        self.worker.tell("position", move || {
            let place = position.to_string();
            _ = media::call(&[&name, PLACE, PLAYER, "SetPosition", "ox", &track, &place]);
        });
    }

    fn tell_player(&mut self, property: &'static str, kind: &'static str, value: &'static str) {
        let Some(name) = self.media.player_name().map(str::to_string) else { return };
        self.media.due = Some(Instant::now() + Duration::from_secs(1));
        self.worker.forget("media");
        self.worker.tell(property, move || {
            let all = "org.freedesktop.DBus.Properties";
            _ = media::call(&[&name, PLACE, all, "Set", "ssv", PLAYER, property, kind, value]);
        });
    }
}

/// A small sign that something is on.
fn dot_below(place: Rect) -> Rect {
    Rect::from_center_size(vec2(place.center().x, place.max.y - 3.0), vec2(4.0, 4.0))
}

/// The name of the program in a name on the bus: `firefox` from `org.mpris.MediaPlayer2.firefox.instance_1`.
fn short_name(name: &str) -> String {
    let rest = name.strip_prefix(START).unwrap_or(name);
    rest.split('.').next().unwrap_or_default().to_string()
}

/// A small picture of a cover, in the memory of the session.
fn small_cover(file: &Path) -> Option<PathBuf> {
    use std::hash::{DefaultHasher, Hash, Hasher};
    const MOST: u64 = 20 << 20;
    let about = file.metadata().ok().filter(|about| about.is_file() && about.len() <= MOST)?;
    let drawing = style::frame(file, (PIXELS, PIXELS), &Style::default(), style::Part::default()).ok()?;
    let mut key = DefaultHasher::new();
    (file, about.modified().ok()).hash(&mut key);
    let folder = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?);
    let picture = folder.join(format!("{COVERS}{:016x}.png", key.finish()));
    let mut program = paper::careful_drawer(10);
    program.arg("--unlimited").stdout(std::fs::File::create(&picture).ok()?).stderr(Stdio::null());
    if paper::feed(&mut program, drawing.as_bytes()).is_ok_and(|status| status.success()) {
        return Some(picture);
    }
    _ = std::fs::remove_file(picture);
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::tests::frame;

    const SONG: &str = r#"{"type":"a{sv}","data":[{"PlaybackStatus":{"type":"s","data":"Playing"},"LoopStatus":{"type":"s","data":"Playlist"},"Shuffle":{"type":"b","data":true},"Position":{"type":"x","data":61000000},"CanSeek":{"type":"b","data":true},"Metadata":{"type":"a{sv}","data":{"mpris:length":{"type":"x","data":180000000},"mpris:trackid":{"type":"o","data":"/a/1"},"mpris:artUrl":{"type":"s","data":"file:///tmp/a.png"}}}}]}"#;

    #[test]
    fn more_about_a_song_is_read() {
        let song = Song::read(SONG).unwrap();
        assert_eq!((song.length, song.position, song.track.as_str()), (180_000_000, 61_000_000, "/a/1"));
        assert_eq!((song.shuffles, song.repeats, song.can_seek), (Some(true), Some(Repeat::All), true));
        assert_eq!(song.now(false), 61_000_000);
        let late = Song { since: Instant::now() - Duration::from_secs(500), ..song };
        assert_eq!(late.now(true), 180_000_000, "not further than its end");
        // Numbers that nobody can mean.
        let strange = SONG.replace("180000000", "-5").replace("61000000", "9223372036854775807");
        let strange = Song::read(&strange).unwrap();
        assert_eq!((strange.length, strange.position), (0, LONGEST));
        assert_eq!(strange.now(true), LONGEST);
        assert!(!Song::read(r#"{"data":[{}]}"#).unwrap().has_more());
        assert_eq!(Song::read("[]"), None);
    }

    fn two(low: bool) -> Shell {
        let screen = if low { (1366, 768) } else { (1920, 1080) };
        let mut shell = Shell { screen, still: true, language: Language::new(1), ..Default::default() };
        let player = |name: &str| {
            let mut player = Player::default();
            (player.name, player.playing) = (format!("{START}{name}"), true);
            player
        };
        let song = Song::read(SONG).unwrap();
        let all = vec![(player("a.instance1"), song), (player("b"), Song::default())];
        shell.hear_players((Some(player("a.instance1")), all));
        shell
    }

    #[test]
    fn the_card_grows_where_there_is_room_and_else_after_a_click() {
        let mut shell = two(false);
        assert_eq!(shell.media_height(), 66.0 + 2.0 * LINE);
        assert!(!shell.can_unfold(56.0));
        frame(&mut shell, &mut Context::default(), View::Quick, Vec::new());
        let mut low = two(true);
        assert_eq!(low.media_height(), 66.0);
        assert!(low.can_unfold(56.0));
        low.unfold_card();
        assert_eq!((low.media_height(), low.can_unfold(56.0)), (66.0 + 2.0 * LINE, true));
        frame(&mut low, &mut Context::default(), View::Quick, Vec::new());
    }

    #[test]
    fn the_player_that_was_picked_stays_until_it_is_gone() {
        let mut shell = two(false);
        assert_eq!(shell.media.player_name(), Some("org.mpris.MediaPlayer2.a.instance1"));
        shell.players.picked = Some(format!("{START}b"));
        let all = |shell: &Shell| {
            shell.players.all.iter().map(|it| (it.clone(), Song::default())).collect::<Vec<_>>()
        };
        let (first, before) = (shell.players.all[0].clone(), all(&shell));
        shell.hear_players((Some(first.clone()), before.clone()));
        assert_eq!(shell.media.player_name(), Some("org.mpris.MediaPlayer2.b"));
        shell.hear_players((Some(first), before[..1].to_vec()));
        assert_eq!(shell.media.player_name(), Some("org.mpris.MediaPlayer2.a.instance1"));
        shell.hear_players((None, Vec::new()));
        assert_eq!((shell.media.player_name(), shell.media_height()), (None, 0.0));
    }

    #[test]
    fn a_player_is_known_by_the_name_of_its_program() {
        assert_eq!(short_name("org.mpris.MediaPlayer2.firefox.instance_1_23"), "firefox");
        assert_eq!(short_name("org.mpris.MediaPlayer2."), "");
    }

    #[test]
    fn a_cover_goes_with_its_song() {
        let file = std::env::temp_dir().join(format!("undora-cover-test-{}.png", std::process::id()));
        std::fs::write(&file, "x").unwrap();
        let mut shell = Shell::default();
        shell.players.cover.1 = Some(file.clone());
        shell.players.song.cover = "https://a.example/b.png".to_string();
        // The small picture of the song before can still be on its way.
        shell.worker.ask("cover", || (), |shell, ()| shell.players.cover.1 = Some("/late".into()));
        shell.follow_cover();
        while shell.worker.is_busy("cover") {
            std::thread::sleep(Duration::from_millis(5));
        }
        shell.hear();
        assert!(!shell.has_cover() && !file.exists());
    }

    #[test]
    fn the_card_is_drawn_again_for_another_cover() {
        let mut shell = Shell::default();
        shell.players.cover.1 = Some("/a.png".into());
        let before = shell.media_face();
        shell.players.cover.1 = Some("/b.png".into());
        assert_ne!(shell.media_face(), before);
    }

    #[test]
    fn only_the_address_of_a_file_is_kept() {
        let song = |address: &str| Song::read(&SONG.replace("file:///tmp/a.png", address)).unwrap();
        assert_eq!(song("file:///tmp/a.png").cover, "file:///tmp/a.png");
        let long = format!("file:///{}", "a".repeat(1 << 20));
        for address in ["https://a.org/a.png", "data:image/png;base64,AAAA", &long] {
            assert_eq!(song(address).cover, "");
        }
    }
}
