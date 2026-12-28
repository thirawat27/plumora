//! All shortcuts on one sheet. The settings show the same list.

use super::*;
use crate::system::Hands;
use crate::system::shortcuts::{Combo, Shortcuts, User, deed_of};
use alovira::input::Key;

/// What some keys do, with the names that the compositor has for them in `rc.xml`.
pub(super) struct Shortcut {
    pub word: Word,
    keys: &'static [&'static str],
}

const fn on(word: Word, keys: &'static [&'static str]) -> Shortcut {
    Shortcut { word, keys }
}

pub(super) static MAGNIFIER: Shortcut = on(Word::Magnifier, &["W-plus", "W-minus"]);
/// The same keys below the switch of the magnifier.
pub(super) static CLOSER: Shortcut = on(Word::MagnifierKeys, MAGNIFIER.keys);
pub(super) static STAGE: [Shortcut; 3] =
    [on(Word::SwapScreens, &["W-S-o"]), on(Word::Stage, &["W-p"]), on(Word::Frozen, &["W-S-p"])];

static WINDOWS: [Shortcut; 10] = [
    on(Word::NextWindow, &["A-Tab"]),
    on(Word::AllWindows, &["W-Tab"]),
    on(Word::Close, &["A-F4"]),
    on(Word::HalfOrQuarter, &["W-Left", "W-Right", "W-Up", "W-Down"]),
    on(Word::FillOrHide, &["W-Up", "W-Down"]),
    on(Word::WindowBeside, &["W-A-Left", "W-A-Right", "W-A-Up", "W-A-Down"]),
    on(Word::Arranged, &["W-t"]),
    on(Word::LetFloat, &["W-f"]),
    on(Word::PutAside, &["W-A-s", "W-s"]),
    on(Word::JustClosed, &["W-z"]),
];
static SPACES: [Shortcut; 5] = [
    on(Word::ToSpace, &["W-1", "W-2", "W-3", "W-4", "W-5", "W-6", "W-7", "W-8", "W-9"]),
    on(Word::ToSpace, &["C-W-Left", "C-W-Right"]),
    on(Word::SendToSpace, &["W-S-1", "W-S-2", "W-S-3", "W-S-4", "W-S-5", "W-S-6", "W-S-7", "W-S-8", "W-S-9"]),
    on(Word::NextScreen, &["W-grave"]),
    on(Word::WindowToScreen, &["W-o"]),
];
static DESKTOP: [Shortcut; 11] = [
    on(Word::StartMenu, &["Super_L"]),
    on(Word::RunCommand, &["A-F2"]),
    on(Word::QuickPanel, &["W-a"]),
    on(Word::ToBar, &["W-b"]),
    on(Word::Tray, &["W-S-b"]),
    on(Word::Messages, &["W-n"]),
    on(Word::Settings, &["W-i"]),
    on(Word::Files, &["W-e"]),
    on(Word::Terminal, &["C-A-t"]),
    on(Word::Lock, &["W-l"]),
    on(Word::KeysPage, &["W-slash"]),
];
static TOOLS: [Shortcut; 10] = [
    on(Word::Emoji, &["W-period"]),
    on(Word::ScreenKeys, &["C-W-o"]),
    on(Word::ClipboardKept, &["W-v"]),
    on(Word::FixTyping, &["W-BackSpace"]),
    on(Word::CopyText, &["W-S-t"]),
    on(Word::Screenshot, &["W-S-s", "Print"]),
    on(Word::DrawOnPicture, &["W-S-d"]),
    on(Word::PickColor, &["W-S-c"]),
    on(Word::Record, &["W-S-r"]),
    on(Word::ScreenReader, &["W-A-r"]),
];

/// All of them. A group can have more than one part.
pub(super) static GROUPS: [(Word, &[&[Shortcut]]); 4] = [
    (Word::WindowKeys, &[&WINDOWS]),
    (Word::SpaceKeys, &[&SPACES, &STAGE]),
    (Word::DesktopPage, &[&DESKTOP]),
    (Word::Tools, &[&TOOLS, std::slice::from_ref(&MAGNIFIER)]),
];
/// What has a key besides, which people see on it or know without a sheet. The settings show it too.
static MORE: [(Word, &[Shortcut]); 4] = [
    (
        Word::WindowKeys,
        &[
            on(Word::PreviousWindow, &["A-S-Tab"]),
            on(Word::PutAside, &["W-A-s"]),
            on(Word::ShowAside, &["W-s"]),
            on(Word::WindowMenu, &["A-space"]),
            on(Word::ShowDesktop, &["W-d"]),
        ],
    ),
    (
        Word::DesktopPage,
        &[
            on(Word::Browser, &["XF86HomePage"]),
            on(Word::Mail, &["XF86Mail"]),
            on(Word::Calculator, &["XF86Calculator"]),
        ],
    ),
    (Word::Tools, &[on(Word::Screenshot, &["W-S-s"]), on(Word::WholePicture, &["Print"])]),
    (
        Word::Media,
        &[
            on(Word::Louder, &["XF86AudioRaiseVolume"]),
            on(Word::Quieter, &["XF86AudioLowerVolume"]),
            on(Word::SoundOff, &["XF86AudioMute"]),
            on(Word::PlayOrPause, &["XF86AudioPlay"]),
            on(Word::OnlyPause, &["XF86AudioPause"]),
            on(Word::NextPiece, &["XF86AudioNext"]),
            on(Word::PreviousPiece, &["XF86AudioPrev"]),
            on(Word::Brighter, &["XF86MonBrightnessUp"]),
            on(Word::DarkerScreen, &["XF86MonBrightnessDown"]),
            on(Word::KeyLight, &["XF86KbdBrightnessUp", "XF86KbdBrightnessDown"]),
            on(Word::KeyLight, &["XF86KbdLightOnOff"]),
            on(Word::Touchpad, &["XF86TouchpadToggle"]),
            on(Word::Touchpad, &["XF86TouchpadOn", "XF86TouchpadOff"]),
            on(Word::TurnsItself, &["XF86RotationLockToggle"]),
        ],
    ),
];

/// One thing that the desktop does by a key: its place in `deeds`, and what it is called.
pub(super) struct Entry {
    pub deed: usize,
    pub group: Word,
    pub word: Word,
    /// Where one name stands for several, such as a number or an arrow.
    sign: Option<String>,
}

impl Entry {
    pub(super) fn name(&self, language: &Language) -> String {
        let word = language.say(self.word);
        self.sign.as_ref().map_or_else(|| word.to_string(), |sign| format!("{word} {sign}"))
    }
}

/// All of them, in the order in which the settings show them. Where a thing is on two lines, the last one says
/// it best.
pub(super) fn entries() -> &'static [Entry] {
    static ENTRIES: std::sync::LazyLock<Vec<Entry>> = std::sync::LazyLock::new(|| {
        let more = MORE.iter().map(|(group, part)| (*group, *part));
        let usual = GROUPS.iter().flat_map(|(group, parts)| parts.iter().map(|part| (*group, *part)));
        let mut entries: Vec<Entry> = Vec::new();
        for (group, shortcut) in
            usual.chain(more).flat_map(|(group, part)| part.iter().map(move |it| (group, it)))
        {
            let deeds: Vec<usize> = shortcut.keys.iter().filter_map(|key| deed_of(key)).collect();
            let is_one = deeds.windows(2).all(|two| two[0] == two[1]);
            for (deed, key) in deeds.into_iter().zip(shortcut.keys) {
                let sign = match cap(key.rsplit('-').next().unwrap_or(key)) {
                    Cap::Key(sign) if !is_one => {
                        let short = ["Keys ", "Touchpad "].iter().find_map(|start| sign.strip_prefix(start));
                        Some(short.unwrap_or(&sign).to_string())
                    }
                    _ => None,
                };
                let entry = Entry { deed, group, word: shortcut.word, sign };
                match entries.iter_mut().find(|known| known.deed == deed) {
                    Some(known) => *known = entry,
                    None => entries.push(entry),
                }
            }
        }
        entries
    });
    &ENTRIES
}

/// Behind this group come the programs that the person has given a key.
const OWN: usize = 2;

const HEAD: f32 = 36.0;
const TITLE: f32 = 27.0;
const LINE: f32 = 23.5;
const GAP: f32 = 10.0;
/// Between two columns, and the least width of both with which there are two.
const BETWEEN: f32 = 32.0;
const TWO: f32 = 700.0;
const CAP: f32 = 20.0;

/// What stands on a sheet in place of the names of the compositor.
#[derive(Debug, Eq, PartialEq)]
pub(super) enum Cap {
    Key(String),
    /// Between keys: another way, or all that are between two.
    Sign(&'static str),
}

impl Cap {
    pub(super) fn text(&self) -> &str {
        match self {
            Self::Key(name) => name,
            Self::Sign(sign) => sign,
        }
    }
}

impl Shortcut {
    fn caps(&self) -> Vec<Cap> {
        caps(self.keys)
    }

    /// Those that the person has now. Nothing is left of one whose keys were all taken away.
    pub(super) fn caps_now(&self, all: &Shortcuts) -> Vec<Cap> {
        let mut own: Vec<usize> = self.keys.iter().filter_map(|key| deed_of(key)).collect();
        own.dedup();
        if !own.iter().any(|deed| all.is_changed(User::Deed(*deed))) {
            return self.caps();
        }
        let keys: Vec<Combo> = own.iter().flat_map(|deed| all.keys(User::Deed(*deed))).cloned().collect();
        caps_of(&keys)
    }
}

/// Keys that are held together stand side by side, once for all that follow with them.
fn caps(keys: &[&str]) -> Vec<Cap> {
    let parts = |key: &&str| -> (String, String) {
        let (held, last) = key.rsplit_once('-').unwrap_or(("", key));
        (held.to_string(), last.to_string())
    };
    let all: Vec<(String, String)> = keys.iter().map(parts).collect();
    let mut caps = Vec::new();
    for same in all.chunk_by(|one, other| one.0 == other.0) {
        if !caps.is_empty() {
            caps.push(Cap::Sign("/"));
        }
        caps.extend(same[0].0.split('-').filter(|held| !held.is_empty()).map(cap));
        match same {
            // More than there are arrows.
            [first, .., last] if same.len() > 4 && are_in_a_row(same) => {
                caps.extend([cap(&first.1), Cap::Sign("\u{2013}"), cap(&last.1)]);
            }
            _ => caps.extend(same.iter().map(|(_, last)| cap(last))),
        }
    }
    caps
}

/// Whether they are digits that follow each other.
fn are_in_a_row(keys: &[(String, String)]) -> bool {
    let digit = |key: &(String, String)| key.1.parse::<u32>().ok().filter(|digit| *digit < 10);
    keys.windows(2).all(|two| digit(&two[0]).is_some_and(|first| digit(&two[1]) == Some(first + 1)))
}

pub(super) fn caps_of(keys: &[Combo]) -> Vec<Cap> {
    let names: Vec<String> = keys.iter().map(Combo::to_string).collect();
    caps(&names.iter().map(String::as_str).collect::<Vec<_>>())
}

/// What is printed on a key.
fn cap(name: &str) -> Cap {
    Cap::Key(match name {
        "W" | "Super_L" | "Super_R" => "Super".to_string(),
        "C" => "Ctrl".to_string(),
        "A" => "Alt".to_string(),
        "S" => "Shift".to_string(),
        "Left" => "\u{2190}".to_string(),
        "Right" => "\u{2192}".to_string(),
        "Up" => "\u{2191}".to_string(),
        "Down" => "\u{2193}".to_string(),
        "BackSpace" => "Backspace".to_string(),
        "period" => ".".to_string(),
        "slash" => "/".to_string(),
        "grave" => "`".to_string(),
        "plus" => "+".to_string(),
        "minus" => "\u{2212}".to_string(),
        "Return" => "Enter".to_string(),
        "space" => "Space".to_string(),
        "Prior" => "Page Up".to_string(),
        "Next" => "Page Down".to_string(),
        "XF86AudioRaiseVolume" => "Volume +".to_string(),
        "XF86AudioLowerVolume" => "Volume \u{2212}".to_string(),
        "XF86KbdBrightnessUp" => "Keys +".to_string(),
        "XF86KbdBrightnessDown" => "Keys \u{2212}".to_string(),
        "XF86KbdLightOnOff" => "Keys Light".to_string(),
        "XF86MonBrightnessUp" => "Light +".to_string(),
        "XF86MonBrightnessDown" => "Light \u{2212}".to_string(),
        _ if name.len() == 1 => name.to_uppercase(),
        _ => match (name.strip_prefix("KP_"), name.strip_prefix("XF86")) {
            (Some(key), _) => match key {
                "Add" => "Num +".to_string(),
                "Subtract" => "Num \u{2212}".to_string(),
                _ => format!("Num {key}"),
            },
            (_, Some(key)) => apart(key.trim_start_matches("Audio")),
            // Such as those for accents and brackets.
            _ => match crate::keys::letter_of(name) {
                Some(letter) => letter.to_uppercase().collect(),
                None => name.replace('_', " "),
            },
        },
    })
}

/// `HomePage` in two words.
fn apart(name: &str) -> String {
    let mut text = String::new();
    for letter in name.chars() {
        if letter.is_ascii_uppercase() && text.ends_with(|last: char| last.is_ascii_lowercase()) {
            text.push(' ');
        }
        text.push(if letter == '_' { ' ' } else { letter });
    }
    text
}

/// A name and its keys.
type Line = (String, Vec<Cap>);

impl Shell {
    pub(super) fn show_sheet(&mut self, ui: &mut Ui) {
        let area = ui.area();
        let color = ui.surface.text();
        let bold = TextStyle::new(17.0).weight(Weight::Bold).max_lines(1);
        let title = rect(area.min.x, area.min.y - 4.0, area.width() - 44.0, 32.0);
        self.write(ui, self.turn(area, title), self.say(Word::KeysPage), bold, color);
        let place = self.turn(area, rect(area.max.x - 34.0, area.min.y - 6.0, 34.0, 34.0));
        let close = spot(ui, "close", place, false);
        named(ui, &close, self.say(Word::Close));
        ui.painter().icon(place.center(), 18.0, icons::CLOSE, color);
        if close.clicked {
            self.open = None;
        }

        let groups = self.groups_of_keys(ui);
        let list = Rect::from_min_max(vec2(area.min.x, area.min.y + HEAD), area.max);
        // One below the other where there is no room for two.
        let columns: Vec<&[(Word, Vec<Line>)]> =
            if list.width() < TWO { vec![&groups] } else { groups.chunks(2).collect() };
        let high = columns.iter().map(|groups| height(groups)).fold(0.0, f32::max);
        ui.at(Id::new("shortcuts"), list, |ui| {
            let scroll = Scroll::vertical();
            // With a screen reader the arrow keys go from one to the next.
            if !ui.ctx.accessibility() {
                self.scroll_by_key(ui, &scroll, high - list.height());
            }
            roll(ui, &scroll, list.height(), |ui| {
                let all = ui.allocate(vec2(ui.available_width(), high));
                // The bar for scrolling stands beside them.
                let room = rect(all.min.x, all.min.y, all.width() - 12.0, high);
                let wide = (room.width() + BETWEEN) / columns.len() as f32 - BETWEEN;
                for (index, groups) in columns.iter().enumerate() {
                    let left = all.min.x + (wide + BETWEEN) * index as f32;
                    self.show_keys(ui, self.turn(room, rect(left, all.min.y, wide, high)), groups);
                }
            });
        });
    }

    pub(super) fn scroll_by_key(&self, ui: &mut Ui, scroll: &Scroll, most: f32) {
        let mut by = 0.0;
        for (key, way) in [
            (Key::Up, -3.0 * LINE),
            (Key::Down, 3.0 * LINE),
            (Key::PageUp, -8.0 * LINE),
            (Key::PageDown, 8.0 * LINE),
            (Key::Home, -most),
            (Key::End, most),
        ] {
            while ui.ctx.input.take_key(key) {
                by += way;
            }
        }
        if by != 0.0 {
            let wanted = (scroll.offset(ui).y + by).min(most).max(0.0);
            scroll.scroll_to(ui, vec2(0.0, wanted));
        }
    }

    /// The shortcuts of the system, and those that the person has made in the settings.
    fn groups_of_keys(&self, ui: &mut Ui) -> Vec<(Word, Vec<Line>)> {
        let id = Id::new("own-keys");
        let own = ui.ctx.try_get::<Rc<[String; 6]>>(id).unwrap_or_else(|| {
            let own = Rc::new(Hands::read().keys);
            ui.ctx.set(id, own.clone());
            own
        });
        let id = Id::new("all-keys");
        let all = ui.ctx.try_get::<Rc<Shortcuts>>(id).unwrap_or_else(|| {
            let all = Rc::new(Shortcuts::kept());
            ui.ctx.set(id, all.clone());
            all
        });
        let line = |shortcut: &Shortcut| {
            let caps = shortcut.caps_now(&all);
            (!caps.is_empty()).then(|| (self.say(shortcut.word).to_string(), caps))
        };
        let mut groups: Vec<(Word, Vec<Line>)> = GROUPS
            .iter()
            .map(|(word, parts)| {
                (*word, parts.iter().flat_map(|part| part.iter()).filter_map(line).collect())
            })
            .collect();
        for own in all.own.iter().filter(|own| !own.keys.is_empty()) {
            groups[OWN].1.push((self.name_of_own(&own.what), caps_of(&own.keys)));
        }
        for (index, id) in own.iter().enumerate().filter(|(_, id)| !id.is_empty()) {
            groups[OWN].1.push((self.app_name(id), caps(&[&format!("W-F{}", index + 1)])));
        }
        groups
    }

    /// One column of groups.
    fn show_keys(&self, ui: &mut Ui, column: Rect, groups: &[(Word, Vec<Line>)]) {
        let (color, accent) = (ui.surface.text(), ui.ctx.theme.accent);
        let mut top = column.min.y;
        for (word, lines) in groups {
            let title = rect(column.min.x, top, column.width(), TITLE);
            let bold = TextStyle::new(13.0).weight(Weight::Bold).max_lines(1);
            self.write(ui, title, self.say(*word), bold, color);
            ui.painter().line(
                vec2(column.min.x, title.max.y - 2.0),
                vec2(column.max.x, title.max.y - 2.0),
                1.0,
                accent.fade(0.5),
            );
            top = title.max.y;
            for (name, caps) in lines {
                let row = rect(column.min.x, top, column.width(), LINE);
                if ui.ctx.accessibility() {
                    let keys = caps.iter().map(|cap| match cap {
                        Cap::Key(name) => name.as_str(),
                        Cap::Sign(sign) => sign,
                    });
                    let words = format!("{name}: {}", keys.collect::<Vec<&str>>().join(" "));
                    told::passage_of(ui, &words, row, &words);
                }
                let free = row.width() - self.show_caps(ui, row, caps) - 12.0;
                let place = self.turn(row, rect(row.min.x, row.min.y, free, LINE));
                let style = fitting(ui, name, free);
                self.write(ui, place, name, style, color);
                top = row.max.y;
            }
            top += GAP;
        }
    }

    /// Draws keys at the end of a row, and returns how much of it they need. They stand in the order in
    /// which they are pressed, in every language.
    pub(super) fn show_caps(&self, ui: &mut Ui, row: Rect, caps: &[Cap]) -> f32 {
        let style = CAP_STYLE;
        let (wide, all) = widths(ui, caps);
        let place = self.turn(row, rect(row.max.x - all, row.center().y - CAP / 2.0, all, CAP));
        let (ground, edge) = (ui.surface.fill(), ui.surface.separator());
        let (color, quiet) = (ui.surface.text(), ui.surface.secondary());
        let mut left = place.min.x;
        for (cap, wide) in caps.iter().zip(wide) {
            let place = rect(left, place.min.y, wide, CAP);
            match cap {
                Cap::Key(name) => {
                    ui.painter().fill(place, 6.0, ground);
                    ui.painter().stroke(place, 6.0, 1.0, edge);
                    write(ui, place, name, style, color, 0.5);
                }
                Cap::Sign(sign) => write(ui, place, sign, style, quiet, 0.5),
            }
            left += wide + SPACE;
        }
        all
    }

    pub(super) fn width_of_caps(&self, ui: &mut Ui, caps: &[Cap]) -> f32 {
        widths(ui, caps).1
    }
}

const SPACE: f32 = 4.0;
const CAP_STYLE: TextStyle = TextStyle::new(11.5).weight(Weight::Medium).max_lines(1);

/// How wide each key is, and all of them with what is between them.
fn widths(ui: &mut Ui, caps: &[Cap]) -> (Vec<f32>, f32) {
    let wide = caps.iter().map(|cap| match cap {
        Cap::Key(name) => (width_of(ui, name, &CAP_STYLE, 120.0) + 12.0).max(CAP + 2.0),
        Cap::Sign(sign) => width_of(ui, sign, &CAP_STYLE, 40.0),
    });
    let wide: Vec<f32> = wide.collect();
    let all = wide.iter().map(|wide| wide + SPACE).sum::<f32>() - SPACE;
    (wide, all.max(0.0))
}

/// A little smaller where a long word would else lose its end.
fn fitting(ui: &mut Ui, text: &str, free: f32) -> TextStyle {
    let style = TextStyle::new(13.0).max_lines(1);
    let wide = width_of(ui, text, &style, f32::MAX);
    TextStyle::new((13.0 * free / wide.max(1.0)).clamp(10.5, 13.0)).max_lines(1)
}

fn height(groups: &[(Word, Vec<Line>)]) -> f32 {
    groups.iter().map(|(_, lines)| TITLE + LINE * lines.len() as f32 + GAP).sum::<f32>() - GAP
}

#[cfg(test)]
mod tests {
    use super::super::tests::frame;
    use super::*;
    use crate::system::shortcuts::deeds;

    const SETTINGS: &str = include_str!("../../../../files/etc/xdg/plumora/labwc/rc.xml");

    fn all() -> impl Iterator<Item = &'static Shortcut> {
        GROUPS.iter().flat_map(|(_, parts)| parts.iter()).flat_map(|part| part.iter())
    }

    #[test]
    fn every_shortcut_on_the_sheet_works() {
        for key in all().flat_map(|shortcut| shortcut.keys) {
            let bound = format!("<keybind key=\"{key}\"");
            assert_eq!(SETTINGS.matches(&bound).count(), 1, "{key}");
        }
    }

    #[test]
    fn everything_with_a_key_has_a_name() {
        let shell = Shell { language: Language::new(0), ..Default::default() };
        let mut names: Vec<String> = entries().iter().map(|entry| entry.name(&shell.language)).collect();
        let count = names.len();
        for (index, deed) in deeds().iter().enumerate() {
            // The keyboard has a key for "stop" besides that for "pause", and both do the same.
            assert!(entries().iter().any(|entry| entry.deed == index), "{} has no name", deed.name);
        }
        names.sort();
        names.dedup();
        assert_eq!(names.len(), count, "{names:?}");
    }

    #[test]
    fn the_sheet_follows_what_was_changed() {
        let text = |shortcut: &Shortcut, all: &Shortcuts| {
            let caps = shortcut.caps_now(all).into_iter().map(|cap| match cap {
                Cap::Key(name) => name,
                Cap::Sign(sign) => sign.to_string(),
            });
            caps.collect::<Vec<_>>().join(" ")
        };
        let mut all = Shortcuts::default();
        let deed = |key: &str| User::Deed(deed_of(key).unwrap());
        assert_eq!(text(&SPACES[0], &all), "Super 1 \u{2013} 9");
        all.give(deed("W-1"), Combo::read("C-A-1").unwrap(), Some(0));
        all.take(deed("W-9"), 0);
        assert_eq!(text(&SPACES[0], &all), "Ctrl Alt 1 / Super 2 \u{2013} 8");
        all.take(deed("W-5"), 0);
        assert_eq!(text(&SPACES[0], &all), "Ctrl Alt 1 / Super 2 3 4 6 7 8");
        all.take(deed("W-a"), 0);
        let panel = DESKTOP.iter().find(|shortcut| shortcut.word == Word::QuickPanel).unwrap();
        assert_eq!(text(panel, &all), "");
    }

    #[test]
    fn keys_are_written_as_people_know_them() {
        let text = |keys: &[&str]| {
            let caps = caps(keys).into_iter().map(|cap| match cap {
                Cap::Key(name) => name,
                Cap::Sign(sign) => sign.to_string(),
            });
            caps.collect::<Vec<_>>().join(" ")
        };
        assert_eq!(text(&["Super_L"]), "Super");
        assert_eq!(text(&["C-W-o"]), "Ctrl Super O");
        assert_eq!(text(&["W-plus", "W-minus"]), "Super + \u{2212}");
        assert_eq!(text(&["W-Left", "W-Right", "W-Up", "W-Down"]), "Super ← → ↑ ↓");
        assert_eq!(text(&["W-A-s", "W-s"]), "Super Alt S / Super S");
        assert_eq!(text(&["W-S-s", "Print"]), "Super Shift S / Print");
        assert_eq!(text(&["W-1", "W-2", "W-3", "W-4", "W-5"]), "Super 1 \u{2013} 5");
        assert_eq!(text(&["XF86HomePage", "XF86AudioPlay", "KP_Add"]), "Home Page Play Num +");
        // No name of the compositor is left over.
        for cap in all().flat_map(Shortcut::caps) {
            let Cap::Key(name) = cap else { continue };
            assert!(!name.contains(['_', '-']) && !["period", "slash", "grave"].contains(&&*name), "{name}");
        }
    }

    #[test]
    fn everything_is_seen_at_once_on_a_usual_screen() {
        let shell = Shell { language: Language::new(0), screen: (1024, 768), ..Default::default() };
        let (_, high) = shell.size(View::Sheet);
        let room = high as f32 - 2.0 * MARGIN - 48.0 - HEAD;
        let lines = |parts: &[&[Shortcut]]| {
            parts.iter().flat_map(|part| part.iter()).map(|_| (String::new(), Vec::new())).collect()
        };
        let groups: Vec<(Word, Vec<Line>)> =
            GROUPS.iter().map(|(word, parts)| (*word, lines(parts))).collect();
        for column in groups.chunks(2) {
            assert!(height(column) <= room, "{} of {room}", height(column));
        }
    }

    #[test]
    fn the_sheet_is_drawn_in_every_language_and_size() {
        for index in 0..LANGUAGES.len() {
            for screen in [(640, 480), (1024, 768), (3840, 2160)] {
                let mut shell = Shell { language: Language::new(index), screen, ..Default::default() };
                let mut ctx = Context::default();
                ctx.set(Id::new("own-keys"), Rc::new(["foot"; 6].map(str::to_string)));
                let down = vec![alovira::input::Event::Key(Key::Down); 50];
                frame(&mut shell, &mut ctx, View::Sheet, Vec::new());
                frame(&mut shell, &mut ctx, View::Sheet, down);
            }
        }
    }
}
