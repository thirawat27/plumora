//! The page Sound: the ways for sound, what they are, the programs, and the sounds for what happens.

use super::lists::Look;
use super::*;
use crate::system::pipes::{self, Port, Way};
use undora_shared::events::{self, EVENTS};

/// A row that only this page has.
pub(super) enum Part {
    /// How loud everything is, or what the computer hears.
    Volume(bool),
    Balance(f32),
    /// The names of the channels, each with a button.
    Speakers(Vec<String>),
    Meter,
    /// A program that plays or hears, by its number.
    Program(u32),
    /// PipeWire does not answer.
    Silence,
}

const ROW: f32 = 52.0;
const BUTTON: f32 = 32.0;
/// How many speakers stand side by side.
const BESIDE: usize = 4;

/// What people call these channels.
const SPEAKERS: [(&str, Word); 8] = [
    ("FL", Word::FrontLeft),
    ("FR", Word::FrontRight),
    ("FC", Word::FrontCenter),
    ("LFE", Word::BassSpeaker),
    ("SL", Word::SideLeft),
    ("SR", Word::SideRight),
    ("RL", Word::BackLeft),
    ("RR", Word::BackRight),
];

/// The names of the sounds for what happens, in the order of `EVENTS`, each with its picture.
pub(super) const OF_EVENTS: [(Word, &str); EVENTS.len()] = [
    (Word::SoundOfMessage, "message"),
    (Word::SoundOfLogin, "startup"),
    (Word::SoundOfLogout, "users"),
    (Word::SoundOfPlugged, "usb"),
    (Word::SoundOfUnplugged, "usb"),
    (Word::SoundOfBattery, "battery-low"),
    (Word::SoundOfPicture, "camera"),
    (Word::SoundOfVolume, "sound"),
    (Word::SoundOfTimer, "clock"),
];

fn kept_events() -> [events::Sound; EVENTS.len()] {
    events::read(&kept(events::FILE).unwrap_or_default())
}

/// The sound that is chosen for one of `EVENTS`: `usual`, `none`, or a file.
pub(super) fn event<const EVENT: usize>() -> String {
    kept_events()[EVENT].text()
}

pub(super) fn event_of<const EVENT: usize>(_: &Shell) -> String {
    event::<EVENT>()
}

pub(super) fn set_event<const EVENT: usize>(shell: &mut Shell, value: &str) {
    if let Some(sound) = events::Sound::from_text(value) {
        shell.choose_event(EVENT, sound);
    }
}

impl Part {
    pub(super) fn height(&self) -> f32 {
        match self {
            Self::Speakers(channels) => ROW + channels.len().div_ceil(BESIDE) as f32 * (BUTTON + 8.0) + 4.0,
            Self::Silence => 76.0,
            _ => ROW,
        }
    }
}

fn percent(value: f32) -> String {
    format!("{:.0}%", value * 100.0)
}

fn name_of<'a>(ways: impl IntoIterator<Item = &'a Port>) -> Option<&'a str> {
    ways.into_iter().find(|port| port.chosen).map(|port| port.name.as_str())
}

impl Shell {
    /// Something about the sound is not as it was: an open list shows it.
    pub(in crate::shell) fn sounds_changed(&mut self) {
        let is_shown = matches!(
            self.settings.list,
            Some(Act::Output | Act::Input | Act::Port(_) | Act::Profile(_) | Act::PlayOn(_))
        );
        if is_shown && self.settings.page == Page::Sound {
            self.settings.listed = None;
        }
    }

    pub(super) fn sound_cards(&self, card: &mut dyn FnMut(Vec<Row>, Option<Word>)) {
        let sounds = &self.sound.now;
        // A program that ends takes its list with it.
        if !sounds.there {
            card(vec![Row::Sound(Part::Silence)], None);
        }
        let chosen = |is_input: bool, word: Word, act: Act| {
            let name = self.sound.way(is_input).map_or(self.say(Word::Missing), |way| way.name.as_str());
            Row::List(self.name(word), name.to_string(), act)
        };
        let port = |way: &Way, is_input: bool| {
            let name = name_of(&way.ports).unwrap_or(self.say(Word::Missing)).to_string();
            (way.ports.len() > 1).then(|| Row::List(self.name(Word::SoundPort), name, Act::Port(is_input)))
        };
        let mut rows = Vec::new();
        if let Some(way) = self.sound.way(false) {
            rows.push(Row::Sound(Part::Volume(false)));
            rows.push(chosen(false, Word::PlayOn, Act::Output));
            rows.extend(port(way, false));
            rows.extend(way.balance().map(|balance| Row::Sound(Part::Balance(balance))));
            if way.channels.len() > 1 {
                rows.push(Row::Sound(Part::Speakers(way.channels.clone())));
            }
        } else if sounds.there {
            rows.push(chosen(false, Word::PlayOn, Act::Output));
        }
        if !rows.is_empty() {
            card(rows, None);
        }
        let mut rows = Vec::new();
        if let Some(way) = self.sound.way(true) {
            rows.push(Row::Sound(Part::Volume(true)));
            rows.push(Row::Sound(Part::Meter));
            rows.push(chosen(true, Word::ListenWith, Act::Input));
            rows.extend(port(way, true));
        } else if sounds.there {
            rows.push(chosen(true, Word::ListenWith, Act::Input));
        }
        if !rows.is_empty() {
            card(rows, None);
        }
        let programs: Vec<Row> =
            sounds.programs.iter().map(|program| Row::Sound(Part::Program(program.number))).collect();
        if !programs.is_empty() {
            card(programs, Some(Word::ProgramsNow));
        }
        let profile = |device: &pipes::Card| {
            let now = name_of(&device.profiles).unwrap_or(self.say(Word::Missing));
            Row::List(device.name.clone(), now.to_string(), Act::Profile(device.number))
        };
        let cards: Vec<Row> = sounds.cards.iter().map(profile).collect();
        if !cards.is_empty() {
            card(cards, Some(Word::CardsNote));
        }
        card(self.rows([Act::Louder]), Some(Word::LouderNote));
        card(self.row(Act::Sounds).into_iter().chain([Row::Door(2)]).collect(), None);
        let sound = |(index, (word, _)): (usize, &(Word, &str))| {
            let now = match &self.settings.events[index] {
                events::Sound::Usual => self.name(Word::UsualSound),
                events::Sound::None => self.name(Word::NoSound),
                events::Sound::File(path) => {
                    path.file_name().unwrap_or_default().to_string_lossy().replace(char::is_control, " ")
                }
            };
            Row::List(self.name(*word), now, Act::Event(index as u8))
        };
        card(OF_EVENTS.iter().enumerate().map(sound).collect(), None);
    }

    pub(super) fn read_events(&mut self) {
        self.settings.events = kept_events();
    }

    pub(super) fn name_of_sound_list(&self, act: Act) -> Option<String> {
        Some(match act {
            Act::Port(_) => self.name(Word::SoundPort),
            Act::Profile(card) => {
                self.sound.now.cards.iter().find(|known| known.number == card)?.name.clone()
            }
            Act::PlayOn(program) => self.sound.program(program)?.name.clone(),
            _ => return None,
        })
    }

    pub(super) fn sound_offers(&self, act: Act) -> Vec<Choice> {
        let sounds = &self.sound.now;
        let drawn = |name: &str, on: bool, drawing| {
            Choice::new(name.to_string(), on).with(Look::Drawing(drawing), "")
        };
        let ways = |is_input: bool| {
            let (ways, look) =
                if is_input { (&sounds.inputs, "microphone") } else { (&sounds.outputs, "sound") };
            ways.iter().map(move |way| (way, look))
        };
        let ports = |ports: &[Port], look| -> Vec<Choice> {
            ports.iter().map(|port| drawn(&port.name, port.chosen, look)).collect()
        };
        match act {
            Act::Output | Act::Input => {
                ways(act == Act::Input).map(|(way, look)| drawn(&way.name, way.chosen, look)).collect()
            }
            Act::Port(is_input) => {
                let look = if is_input { "microphone" } else { "headphones" };
                self.sound.way(is_input).map_or(Vec::new(), |way| ports(&way.ports, look))
            }
            Act::Profile(card) => {
                let card = sounds.cards.iter().find(|known| known.number == card);
                card.map_or(Vec::new(), |card| ports(&card.profiles, "sound"))
            }
            Act::PlayOn(program) => self.sound.program(program).map_or(Vec::new(), |program| {
                let look = if program.hears { "microphone" } else { "sound" };
                let usual = drawn(self.say(Word::AsAllOthers), program.way.is_none(), look);
                let others = ways(program.hears)
                    .map(|(way, look)| drawn(&way.name, program.way == Some(way.number), look));
                std::iter::once(usual).chain(others).collect()
            }),
            Act::Event(event) => {
                let Some(now) = self.settings.events.get(usize::from(event)) else { return Vec::new() };
                let look = OF_EVENTS[usize::from(event)].1;
                let own = matches!(now, events::Sound::File(_));
                vec![
                    drawn(self.say(Word::UsualSound), *now == events::Sound::Usual, look),
                    drawn(self.say(Word::NoSound), *now == events::Sound::None, "silent"),
                    drawn(self.say(Word::OwnSound), own, "file-sound"),
                ]
            }
            _ => Vec::new(),
        }
    }

    /// Takes what was clicked in one of these lists.
    pub(super) fn choose_sound(&mut self, act: Act, index: usize) {
        match act {
            Act::Output | Act::Input => {
                let is_input = act == Act::Input;
                let sounds = &mut self.sound.now;
                let ways = if is_input { &mut sounds.inputs } else { &mut sounds.outputs };
                let Some(number) = ways.get(index).map(|way| way.number) else { return };
                ways.iter_mut().for_each(|way| way.chosen = way.number == number);
                self.worker.change("device", move || pipes::choose_way(number), |_, _| {});
            }
            Act::Port(is_input) => {
                let Some(way) = self.sound.way(is_input).cloned() else { return };
                let Some(port) = way.ports.get(index).map(|port| port.number) else { return };
                self.worker.change("device", move || way.take_port(port), |_, _| {});
            }
            Act::Profile(card) => {
                let known = self.sound.now.cards.iter().find(|known| known.number == card);
                let Some(profile) = known.and_then(|known| known.profiles.get(index)) else { return };
                let profile = profile.number;
                self.worker.change("device", move || pipes::set_profile(card, profile), |_, _| {});
            }
            Act::PlayOn(number) => {
                let Some(program) = self.sound.program(number) else { return };
                let ways = if program.hears { &self.sound.now.inputs } else { &self.sound.now.outputs };
                let way = index.checked_sub(1).and_then(|index| ways.get(index));
                let (serial, way) = (way.map(|way| way.serial), way.map(|way| way.number));
                let mut programs = self.sound.now.programs.iter_mut();
                if let Some(program) = programs.find(|program| program.number == number) {
                    program.way = way;
                }
                self.worker.change("device", move || pipes::send_program(number, serial), |_, _| {});
            }
            Act::Event(event) => match index {
                0 => self.choose_event(event.into(), events::Sound::Usual),
                1 => self.choose_event(event.into(), events::Sound::None),
                _ => {
                    let Some((name, _)) = EVENTS.get(usize::from(event)) else { return };
                    // Its window would be behind this one.
                    self.open = None;
                    let title = format!("--title={}", self.say(Word::OwnSound));
                    let filter = "--file-filter=WAV, FLAC, OGG, MP3 | *.wav *.flac *.ogg *.oga *.opus *.mp3 \
                                  *.WAV *.FLAC *.OGG *.MP3";
                    let words = "setting=$1; shift; file=$(zenity --file-selection \"$@\") \
                                 && exec plumora setting \"$setting\" \"$file\"";
                    run(&["sh", "-c", words, "sh", &format!("sound-{name}"), &title, filter]);
                }
            },
            _ => {}
        }
    }

    /// Keeps another sound for something that happens, and lets it be heard.
    fn choose_event(&mut self, event: usize, sound: events::Sound) {
        let mut all = kept_events();
        all[event] = sound;
        keep(events::FILE, &events::write(&all));
        self.settings.events = all;
        run(&["undora", "sound", EVENTS[event].1]);
    }

    // ---- How the rows look

    pub(super) fn show_sound_row(&mut self, ui: &mut Ui, row: Rect, number: (usize, usize), part: Part) {
        match part {
            Part::Volume(is_input) => self.show_volume(ui, row, is_input),
            Part::Balance(balance) => self.show_balance(ui, row, balance),
            Part::Speakers(channels) => self.show_speakers(ui, row, &channels),
            Part::Meter => self.show_meter(ui, row),
            Part::Program(program) => self.show_program(ui, row, number, program),
            Part::Silence => self.show_silence(ui, row),
        }
    }

    fn show_volume(&mut self, ui: &mut Ui, row: Rect, is_input: bool) {
        let Some(way) = self.sound.way(is_input) else { return };
        let (volume, muted) = (way.volume(), way.muted);
        let word = if is_input { Word::Microphone } else { Word::Volume };
        let end = self.name_of(ui, row, self.say(word));
        let (level, is_pressed) =
            self.sound_control(ui, end, ("volume", is_input), (self.say(word), volume, muted, is_input));
        if is_pressed {
            self.mute_way(is_input);
        }
        match level {
            Some(level) if is_input => self.set_way_volume(true, level),
            Some(level) => self.set_volume(level),
            None => {}
        }
    }

    /// The button that silences, the slider and the number. Returns the new volume, and whether the button
    /// was pressed.
    fn sound_control(
        &self,
        ui: &mut Ui,
        end: Rect,
        name: impl std::hash::Hash + Copy,
        (label, volume, muted, hears): (&str, f32, bool, bool),
    ) -> (Option<f32>, bool) {
        let button = self.turn(end, rect(end.min.x, end.center().y - 16.0, 32.0, 32.0));
        let r = spot(ui, ("silence", name), button, false);
        let mute = format!("{}: {label}", self.say(Word::Mute));
        told::tell(ui, (r.id, r.rect), Role::Switch, &mute, |node| node.toggled(muted));
        let (color, quiet) = (ui.surface.text(), ui.surface.secondary());
        let ink = if muted { quiet } else { color };
        ui.painter().icon(button.center(), 18.0, Self::sound_sign(volume, muted, hears), ink);
        let number = self.turn(end, rect(end.max.x - 46.0, end.min.y, 46.0, end.height()));
        self.state_of(ui, number, &percent(volume));
        let slider = rect(end.min.x + 38.0, end.min.y, end.width() - 38.0 - 50.0, end.height());
        let level = self.slide_sound(ui, self.turn(end, slider), ("volume of", name), (label, volume));
        (level, r.clicked)
    }

    fn show_balance(&mut self, ui: &mut Ui, row: Rect, balance: f32) {
        let label = self.say(Word::SoundBalance);
        let end = self.name_of(ui, row, label);
        let (color, bold) = (ui.surface.secondary(), TextStyle::new(12.5).max_lines(1));
        let words = [Word::AtLeft, Word::AtRight].map(|word| self.say(word));
        let sides = words.map(|word| width_of(ui, word, &bold, 76.0));
        // Left is at the left for everybody, as the speakers are.
        write(ui, rect(end.min.x, end.min.y, sides[0], end.height()), words[0], bold, color, 0.0);
        write(ui, rect(end.max.x - sides[1], end.min.y, sides[1], end.height()), words[1], bold, color, 1.0);
        let left = end.min.x + sides[0] + 8.0;
        let slider = rect(left, end.min.y, end.max.x - sides[1] - 8.0 - left, end.height());
        let middle = slider.center();
        ui.painter().line(middle - vec2(0.0, 13.0), middle - vec2(0.0, 9.0), 1.5, color);
        ui.painter().line(middle + vec2(0.0, 9.0), middle + vec2(0.0, 13.0), 1.5, color);
        let before = balance.clamp(-1.0, 1.0);
        let mut now = before;
        ui.at(Id::new("balance"), slider, |ui| {
            ui.add(Slider::new(label, &mut now, -1.0..=1.0).width(slider.width()));
        });
        if now != before {
            // The middle is what most come back to.
            self.set_balance(if now.abs() < 0.06 { 0.0 } else { now });
        }
    }

    fn show_speakers(&mut self, ui: &mut Ui, row: Rect, channels: &[String]) {
        let color = ui.surface.text();
        let title = rect(row.min.x + 16.0, row.min.y, row.width() - 32.0, ROW);
        let style = TextStyle::new(13.5).max_lines(1);
        self.write(ui, self.turn(row, title), self.say(Word::TestSpeakers), style, color);
        let is_stereo = channels.len() == 2;
        let width = (row.width() - 32.0 + 8.0) / BESIDE.min(channels.len()) as f32 - 8.0;
        for (index, channel) in channels.iter().enumerate() {
            let (column, line) = (index % BESIDE, index / BESIDE);
            let left = row.min.x + 16.0 + (width + 8.0) * column as f32;
            // The speakers stand where they stand, in whatever direction somebody reads.
            let place = rect(left, row.min.y + ROW - 4.0 + (BUTTON + 8.0) * line as f32, width, BUTTON);
            let name = match channel.as_str() {
                "FL" if is_stereo => self.say(Word::AtLeft),
                "FR" if is_stereo => self.say(Word::AtRight),
                other => {
                    SPEAKERS.iter().find(|(known, _)| *known == other).map_or(other, |it| self.say(it.1))
                }
            };
            let r = spot(ui, ("speaker", index), place, true);
            let room = place.width() - 30.0;
            let text = width_of(ui, name, &TextStyle::new(12.5).max_lines(1), room);
            let start = place.center().x - (text + 22.0) / 2.0;
            ui.painter().icon(vec2(start + 8.0, place.center().y), 15.0, icons::SPEAKER, color);
            let text = rect(start + 22.0, place.min.y, room.min(text + 4.0), place.height());
            label(ui, text, name, TextStyle::new(12.5).max_lines(1), color, 0.0);
            if r.clicked {
                self.test_speaker(channel);
            }
        }
    }

    fn show_meter(&mut self, ui: &mut Ui, row: Rect) {
        let end = self.name_of(ui, row, self.say(Word::HeardNow));
        const PARTS: usize = 24;
        let level = self.heard(ui, PARTS);
        let (accent, ground, loud) = (ui.ctx.theme.accent, ui.surface.strong_fill(), ui.ctx.theme.danger);
        let width = (end.width() + 3.0) / PARTS as f32 - 3.0;
        for part in 0..PARTS {
            let left = end.min.x + (width + 3.0) * part as f32;
            let place = self.turn(end, rect(left, end.center().y - 7.0, width, 14.0));
            let color = if part >= level {
                ground
            } else if part + 2 >= PARTS {
                loud
            } else {
                accent
            };
            ui.painter().fill(place, 2.0, color);
        }
    }

    fn show_program(&mut self, ui: &mut Ui, row: Rect, number: (usize, usize), program: u32) {
        let Some(program) = self.sound.program(program).cloned() else { return };
        let ways = if program.hears { &self.sound.now.inputs } else { &self.sound.now.outputs };
        let half = row.width() * 0.4;
        let start = self.turn(row, rect(row.min.x, row.min.y, half, row.height()));
        // One device alone leaves nothing to choose.
        let r = (ways.len() > 1).then(|| spot(ui, ("program", number), start, false));
        let way = ways.iter().find(|way| Some(way.number) == program.way).map(|way| way.name.clone());
        let sign = self.turn(row, rect(row.min.x + 14.0, row.min.y + 11.0, 30.0, 30.0));
        let app = self.app_with_sound(&program.name, &program.file);
        let name = app.map_or(program.name.clone(), |app| app.name.clone());
        match app.and_then(|app| app.icon.as_deref()).and_then(|icon| picture(ui, icon)) {
            Some(icon) => ui.painter().image(sign, 0.0, icon),
            None => show_drawing(ui, sign, if program.hears { "microphone" } else { "sound" }),
        }
        let (color, quiet) = (ui.surface.text(), ui.surface.secondary());
        let room = half - 58.0 - 22.0;
        let line =
            |top: f32, height: f32| self.turn(row, rect(row.min.x + 54.0, row.min.y + top, room, height));
        let below = way.unwrap_or_else(|| program.title.clone());
        let style = TextStyle::new(13.5).max_lines(1);
        if below.is_empty() {
            self.write(ui, line(0.0, ROW), &name, style, color);
        } else {
            self.write(ui, line(7.0, 20.0), &name, style, color);
            self.write(ui, line(27.0, 17.0), &below, TextStyle::new(11.5).max_lines(1), quiet);
        }
        if let Some(r) = r {
            let sign = self.turn(row, rect(row.min.x + half - 24.0, row.min.y, 18.0, ROW)).center();
            ui.painter().icon(sign, 14.0, icons::CHEVRON_UP_DOWN, quiet);
            if r.clicked {
                self.settings.list = Some(Act::PlayOn(program.number));
                self.settings.has_parts = false;
            }
        }
        let end = rect(row.min.x + half, row.min.y + 10.0, row.width() - half - 14.0, ROW - 20.0);
        let what = (name.as_str(), program.volume(), program.muted, program.hears);
        let (level, is_pressed) =
            self.sound_control(ui, self.turn(row, end), ("program", program.number), what);
        if is_pressed {
            self.mute_program(program.number);
        }
        if let Some(level) = level {
            self.set_program_volume(program.number, level);
        }
    }

    fn show_silence(&self, ui: &mut Ui, row: Rect) {
        let sign = self.turn(row, rect(row.min.x + 16.0, row.min.y + 20.0, 36.0, 36.0));
        show_drawing(ui, sign, "warning");
        let (color, quiet) = (ui.surface.text(), ui.surface.secondary());
        let line = |top: f32, height: f32| {
            self.turn(row, rect(row.min.x + 66.0, row.min.y + top, row.width() - 82.0, height))
        };
        let bold = TextStyle::new(14.0).weight(Weight::Bold).max_lines(1);
        self.write(ui, line(9.0, 20.0), self.say(Word::NoSoundSystem), bold, color);
        let text = TextStyle::new(12.0).max_lines(2);
        self.write(ui, line(30.0, 36.0), self.say(Word::NoSoundNote), text, quiet);
    }
}
