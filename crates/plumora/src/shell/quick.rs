//! The panel: the switches and the sound.

use super::*;

/// The small ones below the four large switches.
#[derive(Clone, Copy)]
enum Button {
    Dark,
    Night,
    Airplane,
    Health,
    Picture,
    Record,
    CopyText,
}

impl Shell {
    pub(super) fn quick(&mut self, ui: &mut Ui) {
        if self.networks.is_open {
            return self.networks_in_panel(ui);
        }
        let area = ui.area();
        self.tiles(ui, area);
        self.buttons(ui, area, area.min.y + 122.0);
        let top = self.sliders(ui, area, area.min.y + 258.0) + 36.0;
        self.show_who_watches(ui, area, top);
        let top = top + self.height_of_watchers();
        self.follow_media(ui);
        // On a very low screen the card gives way to those who watch. The keys still work.
        let height = self.media_height();
        let height = if top + height > area.max.y { 0.0 } else { height };
        if height > 0.0 {
            self.show_media(ui, area, top, true);
        }
        let top = top + height;
        let height = self.prints_height();
        let height = if top + height > area.max.y { 0.0 } else { height };
        if height > 0.0 {
            self.show_prints(ui, area, top);
        }
        let top = top + height;
        let height = self.extra_tiles_height();
        let height = if top + height > area.max.y { 0.0 } else { height };
        if height > 0.0 {
            self.extra_tiles(ui, area, top);
        }
        let top = top + height + 12.0;
        // Less than a title and a message has no room.
        if area.max.y - top < 100.0 {
            return;
        }
        let line = ui.surface.separator();
        ui.painter().line(vec2(area.min.x, top), vec2(area.max.x, top), 1.0, line);
        let rest = Rect::from_min_max(vec2(area.min.x, top + 10.0), area.max);
        // On a low screen the calendar has no room, and the messages are there from the start.
        let has_room = rest.height() > 210.0;
        if self.energy.is_open {
            self.show_energy(ui, rest);
        } else if self.drives.is_shown {
            self.show_drives(ui, rest);
        } else if self.reading || !has_room {
            self.read(ui, rest, has_room);
        } else {
            self.month(ui, rest);
        }
    }

    /// The four large switches.
    fn tiles(&mut self, ui: &mut Ui, area: Rect) {
        let on = |on: bool| if on { Word::On } else { Word::Off };
        let (network, energy) = (self.network_state().to_string(), self.energy_line());
        let tiles = [
            // Its sign is drawn below: it has more to say than one icon.
            (None, Word::Network, network.as_str(), self.is_connected()),
            (
                Some(if self.bluetooth == Some(true) { icons::BLUETOOTH } else { icons::BLUETOOTH_OFF }),
                Word::Bluetooth,
                self.say(self.bluetooth.map_or(Word::Missing, on)),
                self.bluetooth == Some(true),
            ),
            (
                Some(if self.is_awake() { icons::COFFEE } else { icons::BOLT }),
                Word::Power,
                &energy,
                self.is_awake() || self.power.is_some_and(|power| power != Power::Balanced),
            ),
            (
                Some(if self.quiet { icons::BELL_OFF } else { icons::BELL }),
                Word::DoNotDisturb,
                self.say(on(self.quiet)),
                self.quiet,
            ),
        ];
        let width = (area.width() - 8.0) / 2.0;
        for (index, (icon, name, state, on)) in tiles.into_iter().enumerate() {
            let corner = area.min + vec2((width + 8.0) * (index % 2) as f32, 60.0 * (index / 2) as f32);
            let place = self.turn(area, rect(corner.x, corner.y, width, 52.0));
            let (r, color) = tile(ui, ("tile", index), place, on);
            // The others lead to a program, or go from one way to the next.
            if index == 3 {
                told::tell(ui, (r.id, r.rect), Role::Switch, self.say(name), |node| node.toggled(on));
            }
            let sign = self.turn(place, rect(place.min.x + 12.0, place.min.y, 18.0, 52.0));
            match icon {
                Some(icon) => ui.painter().icon(sign.center(), 18.0, icon, color),
                None => self.show_network_sign(ui, sign.center(), 18.0, color),
            }
            let text = |top: f32| rect(place.min.x + 42.0, place.min.y + top, width - 50.0, 19.0);
            let bold = TextStyle::new(13.5).weight(Weight::Bold).max_lines(1);
            self.label(ui, self.turn(place, text(7.0)), self.say(name), bold, color);
            let small = TextStyle::new(12.0).max_lines(1);
            self.label(ui, self.turn(place, text(26.0)), state, small, color);
            if r.clicked {
                self.press(index);
            }
        }
    }

    /// The small ones, from `top` on.
    fn buttons(&mut self, ui: &mut Ui, area: Rect, top: f32) {
        let record = if self.recording { Word::StopRecording } else { Word::Record };
        // A computer without a radio has nothing to turn off before a flight.
        let third = match self.flying {
            Some(on) => Some((icons::AIRPLANE, Word::AirplaneMode, on, Button::Airplane)),
            None => self.whole.then_some((icons::HEART_PULSE, Word::Health, false, Button::Health)),
        };
        let buttons = [
            Some((icons::MOON, Word::DarkMode, self.dark, Button::Dark)),
            Some((icons::SUNSET, Word::NightLight, self.warm, Button::Night)),
            third,
            Some((icons::CAMERA, Word::Screenshot, false, Button::Picture)),
            Some((icons::RECORD, record, self.recording, Button::Record)),
            Some((icons::SCAN, Word::CopyText, false, Button::CopyText)),
        ];
        let width = (area.width() - 16.0) / 3.0;
        for (index, (icon, name, on, button)) in buttons.into_iter().flatten().enumerate() {
            let corner = vec2((width + 8.0) * (index % 3) as f32, 66.0 * (index / 3) as f32);
            let place = self.turn(area, rect(area.min.x + corner.x, top + corner.y, width, 58.0));
            let (r, color) = tile(ui, ("button", index), place, on);
            if matches!(button, Button::Dark | Button::Night | Button::Airplane) {
                is_a(ui, &r, Role::Switch, |node| node.toggled(on));
            }
            ui.painter().icon(vec2(place.center().x, place.min.y + 20.0), 19.0, icon, color);
            let text = rect(place.min.x + 4.0, place.min.y + 34.0, width - 8.0, 18.0);
            label(ui, text, self.say(name), TextStyle::new(12.0).max_lines(1), color, 0.5);
            if r.clicked {
                self.press_button(button);
            }
        }
    }

    /// The sound, and the light if the computer can change it. Tells where the last one begins.
    fn sliders(&mut self, ui: &mut Ui, area: Rect, mut top: f32) -> f32 {
        let color = ui.surface.text();
        let sign = self.turn(area, rect(area.min.x, top, 36.0, 36.0));
        let r = spot(ui, "sound", sign, false);
        told::tell(ui, (r.id, r.rect), Role::Switch, self.say(Word::Mute), |node| node.toggled(self.muted));
        ui.painter().icon(sign.center(), 19.0, self.volume_icon(), color);
        if r.clicked {
            self.mute_way(false);
        }
        // A computer that can be turned has the lock for that at the end of the last slider.
        let beside = if self.devices.is_turning() && self.can_turn() { 44.0 } else { 0.0 };
        let less = if self.brightness.is_none() { beside } else { 0.0 };
        let end = self.turn(area, rect(area.max.x - 32.0 - less, top + 2.0, 32.0, 32.0));
        let r = spot(ui, "more sound", end, false);
        named(ui, &r, self.say(Word::Mixer));
        let way = if self.language.starts_right() { icons::CHEVRON_LEFT } else { icons::CHEVRON_RIGHT };
        ui.painter().icon(end.center(), 16.0, way, color);
        if r.clicked {
            self.show_settings(settings::Page::Sound);
        }
        let place = self.turn(area, rect(area.min.x + 44.0, top + 2.0, area.width() - 80.0 - less, 32.0));
        self.slide_volume(ui, place);
        if self.brightness.is_some() {
            top += 44.0;
            let sign = self.turn(area, rect(area.min.x, top, 36.0, 36.0));
            ui.painter().icon(sign.center(), 19.0, icons::SUN, color);
            let place =
                self.turn(area, rect(area.min.x + 44.0, top + 2.0, area.width() - 48.0 - beside, 32.0));
            self.slide_brightness(ui, place);
        }
        if beside > 0.0 {
            let place = self.turn(area, rect(area.max.x - 36.0, top, 36.0, 36.0));
            self.show_turning(ui, place);
        }
        top
    }

    fn press(&mut self, tile: usize) {
        match tile {
            0 => self.show_networks_in_panel(),
            1 => {
                self.open = None;
                run(&["blueman-manager"]);
            }
            2 => self.toggle_energy(),
            _ => self.set_quiet(!self.quiet),
        }
    }

    fn slide_volume(&mut self, ui: &mut Ui, place: Rect) {
        let what = (self.say(Word::Volume), self.volume);
        if let Some(level) = self.slide_sound(ui, place, "slider", what) {
            self.set_volume(level);
        }
    }

    fn slide_brightness(&mut self, ui: &mut Ui, place: Rect) {
        let Some(before) = self.brightness else { return };
        let (mut level, label) = (before, self.say(Word::Brightness));
        // A black screen would hide the way back.
        ui.at(Id::new("brightness"), place, |ui| ui.add(Slider::new(label, &mut level, DARKEST..=1.0)));
        if level != before {
            self.set_brightness(level);
        }
    }

    fn press_button(&mut self, button: Button) {
        let tool: &[&str] = match button {
            Button::Dark => return self.set_dark(!self.dark),
            Button::Night => return self.set_warm(!self.warm),
            Button::Airplane => return self.set_flying(self.flying != Some(true)),
            Button::Health => &["undora", "doctor", "--window"],
            Button::Picture => &["undora", "picture"],
            Button::Record => &["undora", "record"],
            Button::CopyText => &["undora", "copy-text"],
        };
        self.open = None;
        run(tool);
    }
}
