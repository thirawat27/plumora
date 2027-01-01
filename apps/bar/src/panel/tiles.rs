//! What is on or off.

use alovira::access::{AccessNode, Role};
use alovira::{Color, Corners, Icon, Motion, Rect, TextStyle, Ui, icons};
use plumora_base::inputs::{INPUTS, is_tablet, takes_fingers};
use plumora_look::link::{Act, Bluetooth, BluetoothAct, Leave, Network, NetworkAct, NoticeStand, Radio, Trouble, Way};
use plumora_look::settings::{AWAKE, DARK, QUIET, TABLET, Tablet};
use plumora_look::words::to_say;
use plumora_look::{button, ground};

use super::here::{Here, NAME, NOTE, PAD};

const HIGH: f32 = 56.0;
const GAP: f32 = 8.0;
const SIGN: f32 = 34.0;
const MORE: f32 = 26.0;
/// A name without a note has room for two lines, which some languages need.
const ALONE: TextStyle = NAME.max_lines(2);

struct Tile {
    icon: Icon,
    name: String,
    note: String,
    /// Nothing for what cannot be turned on or off here.
    is_on: Option<bool>,
    does: Option<Act>,
    /// The page of the settings with more of it.
    page: Option<&'static str>,
}

/// As much as can be known of the computer.
pub struct Known<'a> {
    pub network: &'a Network,
    pub bluetooth: Option<&'a Bluetooth>,
    pub stand: Option<&'a NoticeStand>,
    /// Whether all radios are off. Nothing without any.
    pub airplane: Option<bool>,
    pub fingers: Fingers,
}

/// What the computer has for fingers.
#[derive(Clone, Copy, Debug, Default)]
pub struct Fingers {
    has_screen: bool,
    /// What it is when nobody has chosen.
    is_tablet: bool,
}

impl Fingers {
    pub fn read() -> Self {
        let devices = std::fs::read_to_string(INPUTS).unwrap_or_default();
        Self { has_screen: takes_fingers(&devices), is_tablet: is_tablet(&devices) }
    }

    /// The button is for computers that can be both, and for whoever has chosen it.
    fn is_shown(self, chosen: Tablet) -> bool {
        self.has_screen || chosen == Tablet::On
    }

    /// The word of the setting that makes it so. What the computer would be by itself needs no choice, so that it goes on
    /// to follow the keyboard.
    fn word(self, is: bool) -> &'static str {
        match is {
            _ if is == self.is_tablet => "auto",
            true => "on",
            false => "off",
        }
    }
}

impl Known<'_> {
    /// How high all of them are together.
    pub fn high(&self, here: &Here) -> f32 {
        let rows = self.tiles(here).len().div_ceil(2) as f32;
        rows * (HIGH + GAP) - GAP
    }

    fn tiles(&self, here: &Here) -> Vec<Tile> {
        let mut all = Vec::new();
        if self.network.is_there {
            all.extend(self.network.radio.map(|radio| wifi(self.network, radio, here)));
            all.extend(cable(self.network, here));
        }
        all.extend(self.bluetooth.and_then(|bluetooth| blue(bluetooth, here)));
        all.extend(self.airplane.map(|is_on| Tile {
            icon: icons::AIRPLANE,
            name: here.say("Airplane mode"),
            note: String::new(),
            is_on: Some(is_on),
            does: Some(Act::Airplane(Some(!is_on))),
            page: None,
        }));
        let settings = &here.desktop.settings;
        let set = |name: &str, is: bool| Some(Act::Set { name: name.into(), word: is.to_string() });
        // It can also be quiet because of the hour or as others see the screen, which only the settings can change.
        let (is_chosen, is_quiet) = (settings.get(&QUIET), self.stand.is_some_and(|stand| stand.is_quiet));
        let by_itself = is_quiet && !is_chosen;
        all.push(Tile {
            icon: if is_chosen || is_quiet { icons::BELL_OFF } else { icons::BELL },
            name: here.say("Do not disturb"),
            note: if by_itself { here.say("As it is set") } else { String::new() },
            is_on: Some(is_chosen || is_quiet),
            does: if by_itself { None } else { set(QUIET.name, !is_chosen) },
            page: by_itself.then_some("notices"),
        });
        let is_dark = settings.get(&DARK);
        all.push(Tile {
            icon: icons::MOON,
            name: here.say("Dark mode"),
            note: String::new(),
            is_on: Some(is_dark),
            does: set(DARK.name, !is_dark),
            page: None,
        });
        let is_awake = settings.get(&AWAKE);
        all.push(Tile {
            icon: icons::COFFEE,
            name: here.say("Stay awake"),
            note: String::new(),
            is_on: Some(is_awake),
            does: set(AWAKE.name, !is_awake),
            page: None,
        });
        if self.fingers.is_shown(settings.get(&TABLET)) {
            let (is_on, name) = (here.desktop.is_tablet, TABLET.name.to_string());
            all.push(Tile {
                icon: icons::TABLET,
                name: here.say("Tablet mode"),
                note: String::new(),
                is_on: Some(is_on),
                does: Some(Act::Set { name, word: self.fingers.word(!is_on).into() }),
                page: Some("access"),
            });
        }
        all.push(Tile {
            icon: icons::LOCK,
            name: here.say("Lock"),
            note: String::new(),
            is_on: None,
            does: Some(Act::Leave(Some(Leave::Lock))),
            page: None,
        });
        all
    }

    pub fn show(&self, ui: &mut Ui, here: &mut Here, area: Rect) {
        let tiles = self.tiles(here);
        let half = (area.width() - GAP) / 2.0;
        let last = tiles.len() - 1;
        for (at, tile) in tiles.into_iter().enumerate() {
            let (row, column) = ((at / 2) as f32, (at % 2) as f32);
            // One that is alone has all of its row.
            let wide = if at == last && at % 2 == 0 { area.width() } else { half };
            let place = here.place(area, column * (half + GAP), row * (HIGH + GAP), wide, HIGH);
            ui.keyed(tile.name.clone(), |ui| tile.show(ui, here, place));
        }
    }
}

impl Tile {
    fn show(self, ui: &mut Ui, here: &mut Here, place: Rect) {
        ground(ui, place);
        let response = button(ui, "tile", place, false);
        let is_on = self.is_on.unwrap_or(false);
        ui.describe(|| {
            let role = if self.is_on.is_some() { Role::Switch } else { Role::Button };
            let node = AccessNode::new(response.id, role, place, &self.name).value(self.note.clone());
            if self.is_on.is_some() { node.toggled(is_on) } else { node }
        });
        let light = ui.ctx.animate(response.id.with("on"), f32::from(u8::from(is_on)), Motion::SMOOTH);
        let sign = here.place(place, PAD, (HIGH - SIGN) / 2.0, SIGN, SIGN);
        let (accent, fill, ink) = (ui.ctx.theme.accent, ui.surface.fill(), ui.surface.text());
        ui.painter().fill(sign, Corners::Round(10.0), fill.lerp(accent, light));
        ui.painter().icon(sign.center(), 18.0, self.icon, ink.lerp(Color::WHITE, light));
        let from = PAD + SIGN + 8.0;
        let end = if self.page.is_some() { MORE } else { PAD };
        let mut line = here.place(place, from, 0.0, place.width() - from - end, HIGH);
        if !self.note.is_empty() {
            line = here.place(place, from, 9.0, line.width(), 19.0);
            let note = here.place(place, from, 28.0, line.width(), 18.0);
            let quiet = ui.surface.secondary();
            here.text(ui, note, &self.note, &NOTE, quiet);
        }
        let style = if self.note.is_empty() { &ALONE } else { &NAME };
        here.text(ui, line, &self.name, style, ink);
        if let Some(page) = self.page {
            here.more(ui, here.place(place, place.width() - MORE - 3.0, 11.0, MORE, 34.0), page);
        }
        if response.clicked && !here.is_done {
            match (self.does, self.page) {
                (Some(act), _) => {
                    here.is_done = matches!(act, Act::Leave(_));
                    here.act(act);
                }
                (None, Some(page)) => here.open_settings(page),
                (None, None) => {}
            }
        }
    }
}

fn wifi(network: &Network, radio: Radio, here: &Here) -> Tile {
    let note = match &network.way {
        _ if !radio.is_on => here.say("Off"),
        Some(Way::Radio { .. }) if network.trouble.is_some() => trouble(network, here),
        Some(Way::Radio { name, .. }) => name.clone(),
        None if network.begins => here.say("Connecting"),
        _ => here.say("Not connected"),
    };
    Tile {
        icon: if radio.is_on { icons::WIFI } else { icons::WIFI_OFF },
        name: here.say("Wi-Fi"),
        note,
        is_on: Some(radio.is_on),
        // The settings say what keeps it off.
        does: radio.is_allowed.then_some(Act::Network(NetworkAct::Radio(!radio.is_on))),
        page: Some("network"),
    }
}

/// Every other way to go online. A computer without a radio always has it.
fn cable(network: &Network, here: &Here) -> Option<Tile> {
    let (icon, name, note) = match &network.way {
        Some(Way::Cable) => (icons::ETHERNET, to_say("Cable"), to_say("Connected")),
        Some(Way::Mobile) => (icons::SIGNAL, to_say("Mobile network"), to_say("Connected")),
        None if network.radio.is_none() && network.begins => (icons::ETHERNET, to_say("Cable"), to_say("Connecting")),
        None if network.radio.is_none() => (icons::ETHERNET, to_say("Cable"), to_say("Not connected")),
        _ => return None,
    };
    let note = if network.trouble.is_some() { trouble(network, here) } else { here.say(note) };
    let is_on = network.way.is_some().then_some(true);
    Some(Tile { icon, name: here.say(name), note, is_on, does: None, page: Some("network") })
}

fn trouble(network: &Network, here: &Here) -> String {
    match network.trouble {
        Some(Trouble::Portal) => here.say("A web page wants something first"),
        _ => here.say("No internet"),
    }
}

fn blue(bluetooth: &Bluetooth, here: &Here) -> Option<Tile> {
    let is_on = bluetooth.is_on.filter(|_| bluetooth.is_there)?;
    let mut near = bluetooth.devices.iter().filter(|device| device.is_on);
    let note = match (is_on, near.next(), near.count()) {
        (false, ..) => here.say("Off"),
        (_, None, _) => here.say("Not connected"),
        (_, Some(device), 0) => device.name.clone(),
        (_, Some(_), more) => here.desktop.words.fill("{count} devices", &[("count", &(more + 1).to_string())]),
    };
    Some(Tile {
        icon: if is_on { icons::BLUETOOTH } else { icons::BLUETOOTH_OFF },
        name: here.say("Bluetooth"),
        note,
        is_on: Some(is_on),
        does: Some(Act::Bluetooth(BluetoothAct::Radio(!is_on))),
        page: Some("bluetooth"),
    })
}

#[cfg(test)]
mod tests {
    use plumora_look::settings::Tablet;

    use super::Fingers;

    #[test]
    fn what_it_would_be_by_itself_is_no_choice() {
        let both = Fingers { has_screen: true, is_tablet: false };
        assert_eq!((both.word(true), both.word(false)), ("on", "auto"));
        let alone = Fingers { has_screen: true, is_tablet: true };
        assert_eq!((alone.word(true), alone.word(false)), ("auto", "off"));
        assert!(both.is_shown(Tablet::Auto) && !Fingers::default().is_shown(Tablet::Auto));
        // Otherwise nobody could go back from here.
        assert!(Fingers::default().is_shown(Tablet::On));
    }
}
