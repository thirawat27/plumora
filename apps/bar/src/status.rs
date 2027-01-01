//! How the computer is: its network, its sound and its battery, beside the clock.

use std::sync::Arc;

use alovira::text::TextLayout;
use alovira::{Color, Icon, Rect, Response, Sense, TextStyle, Ui, icons, rect, vec2};
use plumora_look::link::{Battery, Device, Flow, Level, Network, Power, Sound, Stand, State, Trouble, Way};
use plumora_look::programs::Start;
use plumora_look::settings::{AWAKE, BAR_PERCENT};
use plumora_look::words::{Words, to_say};
use plumora_look::{Desktop, layout, start};

use crate::rail::{BUTTON, Rail};
use crate::teller::Teller;
use crate::wheel::Wheel;

const BESIDE: f32 = 12.0;
const BETWEEN: f32 = 8.0;
const SIGN: f32 = 20.0;
pub const BATTERY: f32 = 27.0;
/// One below the other at a side of the screen.
const HIGH: f32 = 26.0;
const PERCENT: TextStyle = TextStyle::new(12.5).max_lines(1);
const PERCENT_IN_LINE: TextStyle = TextStyle::new(15.0).max_lines(1);

const FULL_AGAIN: Color = Color::hex(0x2F_A8_66);
const ATTENTION: Color = Color::hex(0xD9_73_0D);
const ATTENTION_ON_DARK: Color = Color::hex(0xFF_A6_3D);
/// Below this a battery is red.
const LOW: u8 = 20;

/// The parts of the sign for Wi-Fi, from the weakest on.
const STEPS: [Icon; 4] = [
    Icon::line("Wi-Fi", "M12 19.8H12.1"),
    Icon::line("Wi-Fi", "M9.4 16.7Q12 14.6 14.6 16.7M12 19.8H12.1"),
    Icon::line("Wi-Fi", "M6.3 13.2Q12 8.2 17.7 13.2M9.4 16.7Q12 14.6 14.6 16.7M12 19.8H12.1"),
    icons::WIFI,
];
const MARK: Icon = Icon::line("Warning", "M12 5V13.5M12 18.6H12.1").weight(1.9);

#[derive(Default)]
pub struct Status {
    pub network: Network,
    pub sound: Sound,
    pub power: Power,
    /// The programs that have a camera open.
    pub camera: Vec<String>,
    /// Whether all radios are off. Nothing without any.
    pub airplane: Option<bool>,
    pub wheel: Wheel,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum What {
    Network,
    Sound,
    /// Somebody listens to a microphone.
    Listens,
    /// Somebody looks through a camera.
    Looks,
    /// No microphone hears anything.
    Deaf,
    /// It neither locks nor sleeps by itself.
    Awake,
    Battery(Battery),
}

/// Each page is an action of the program, so that the menu of its button has them too.
pub fn open_settings(page: &str, desktop: &Desktop) {
    if let Some(program) = desktop.programs.called("plumora-settings") {
        start(program, &Start { action: Some(page), ..Start::default() });
    }
}

/// What somebody does with a part that opens the panel.
#[derive(Clone, Copy, Debug, Default)]
pub struct Opens {
    pub is_hovered: bool,
    pub is_clicked: bool,
}

impl Opens {
    pub fn add(&mut self, response: &Response) {
        self.is_hovered |= response.hovered;
        self.is_clicked |= response.clicked;
    }

    pub fn join(&mut self, other: Self) {
        self.is_hovered |= other.is_hovered;
        self.is_clicked |= other.is_clicked;
    }
}

/// What there is to show, measured.
pub struct Shown {
    signs: Vec<(What, f32)>,
    percent: Option<Arc<TextLayout>>,
    size: f32,
}

impl Shown {
    pub fn long(&self, rail: &Rail) -> f32 {
        if self.signs.is_empty() {
            return 0.0;
        }
        let all: f32 = self.signs.iter().map(|(_, long)| long).sum();
        if rail.is_upright { (all + BETWEEN).max(BUTTON) } else { all + between(self.signs.len()) + 2.0 * BESIDE }
    }
}

fn between(signs: usize) -> f32 {
    BETWEEN * signs.saturating_sub(1) as f32
}

impl Status {
    pub fn hear(&mut self, state: State) {
        match state {
            State::Network(network) => self.network = network,
            State::Sound(sound) => self.sound = sound,
            State::Power(power) => self.power = power,
            State::Camera(camera) => self.camera = camera,
            State::Airplane(is) => self.airplane = is,
            _ => {}
        }
    }

    /// A computer without a battery shows none, and one that nobody knows the networks of does not say that it has none.
    pub fn measure(&self, ui: &mut Ui, rail: &Rail, lines: usize, desktop: &Desktop) -> Shown {
        let is_large = lines == 1 && !rail.is_upright;
        let shows_percent = !rail.is_upright && desktop.settings.get(&BAR_PERCENT);
        let style = if is_large { PERCENT_IN_LINE } else { PERCENT };
        let text = self.power.battery.filter(|_| shows_percent).map(|battery| format!("{}%", battery.level));
        let percent = text.map(|text| layout(ui, &text, &style, None));
        let mut signs = Vec::new();
        let mut add = |what, long| signs.push((what, if rail.is_upright { HIGH } else { long }));
        // First of all, as nobody should be heard or seen without knowing it.
        if !self.camera.is_empty() {
            add(What::Looks, SIGN);
        }
        if !self.sound.listeners.is_empty() && !self.sound.is_deaf() {
            add(What::Listens, SIGN);
        }
        if self.network.is_there {
            add(What::Network, SIGN);
        }
        if self.output().is_some() {
            add(What::Sound, SIGN);
        }
        if self.sound.is_deaf() {
            add(What::Deaf, SIGN);
        }
        if desktop.settings.get(&AWAKE) {
            add(What::Awake, SIGN);
        }
        if let Some(battery) = self.power.battery {
            add(What::Battery(battery), BATTERY + percent.as_ref().map_or(0.0, |text| text.size.x + 4.0));
        }
        Shown { signs, percent, size: if is_large { 21.0 } else { 18.0 } }
    }

    /// The one that plays.
    pub fn output(&self) -> Option<&Device> {
        self.sound.outputs.iter().find(|output| output.is_chosen).or(self.sound.outputs.first())
    }

    /// Says for each sign whether somebody points at it, and has clicked it.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        teller: &mut Teller,
        shown: &Shown,
        start: f32,
        desktop: &mut Desktop,
    ) -> Opens {
        let mut opens = Opens::default();
        let rail = teller.rail;
        let all: f32 = shown.signs.iter().map(|(_, long)| long).sum();
        let (mut at, gap) =
            if rail.is_upright { (start + (shown.long(&rail) - all) / 2.0, 0.0) } else { (start + BESIDE, BETWEEN) };
        for (what, long) in &shown.signs {
            let place = rail.place(at, *long);
            // Between two signs there is no gap without an answer.
            let around = rail.place(at - gap / 2.0, long + gap);
            at += long + gap;
            let id = ui.name(("status", std::mem::discriminant(what)));
            let response = ui.interact(id, around, Sense::Click);
            let words = &desktop.words;
            let tip = match what {
                // A cable still connects it.
                What::Network if self.airplane == Some(true) && self.network.way.is_none() => {
                    let color = ui.surface.text();
                    ui.painter().icon(place.center(), shown.size, icons::AIRPLANE, color);
                    words.say("Airplane mode").to_string()
                }
                What::Network => {
                    show_network(ui, place, shown.size, &self.network, words.is_from_right());
                    about_network(&self.network, words)
                }
                What::Sound => {
                    let Some(output) = self.output() else { continue };
                    let color = ui.surface.text();
                    ui.painter().icon(place.center(), shown.size, sound_sign(output), color);
                    about_sound(output, words)
                }
                What::Looks => {
                    let color = is_used(ui);
                    ui.painter().icon(place.center(), shown.size, icons::CAMERA_SOLID, color);
                    used_by(&self.camera, words, to_say("{program} uses the camera"), to_say("The camera is in use"))
                }
                What::Listens => {
                    let color = is_used(ui);
                    ui.painter().icon(place.center(), shown.size, icons::MICROPHONE_SOLID, color);
                    used_by(
                        &self.sound.listeners,
                        words,
                        to_say("{program} uses the microphone"),
                        to_say("The microphone is in use"),
                    )
                }
                What::Deaf => {
                    let color = ui.surface.text();
                    ui.painter().icon(place.center(), shown.size, icons::MICROPHONE_OFF, color);
                    words.say("The microphones are off").to_string()
                }
                What::Awake => {
                    let color = ui.surface.text();
                    ui.painter().icon(place.center(), shown.size, icons::COFFEE, color);
                    words.say("The computer stays awake").to_string()
                }
                What::Battery(battery) => {
                    let long = if rail.is_upright { BATTERY } else { place.width() };
                    let place = Rect::from_center_size(place.center(), vec2(long, place.height()));
                    show_battery(ui, place, *battery, rail.is_mirrored, shown.percent.as_ref());
                    about_battery(*battery, words)
                }
            };
            teller.tell(ui, &response, around, &tip);
            opens.add(&response);
            if *what == What::Sound && response.hovered {
                self.wheel.turn(ui.ctx.input.scroll.y, &mut self.sound, desktop);
            }
        }
        opens
    }
}

fn show_network(ui: &mut Ui, place: Rect, size: f32, network: &Network, is_from_right: bool) {
    let (center, color) = (place.center(), ui.surface.text());
    let mut icon = |icon, color| ui.painter().icon(center, size, icon, color);
    match &network.way {
        Some(Way::Radio { step, .. }) => {
            // What it does not reach is faint.
            icon(icons::WIFI, color.fade(0.3));
            icon(STEPS[usize::from(*step).min(3)], color);
        }
        Some(Way::Cable) => icon(icons::ETHERNET, color),
        Some(Way::Mobile) => icon(icons::SIGNAL, color),
        None if network.begins => icon(icons::WIFI, color.fade(0.45)),
        None => icon(icons::WIFI_OFF, color),
    }
    let (ground, sign) = match network.trouble {
        Some(_) => (ATTENTION, MARK),
        None if has_tunnel(network) => (ui.ctx.theme.accent, icons::LOCK_SOLID),
        None => return,
    };
    let side = if is_from_right { -1.0 } else { 1.0 };
    let corner = center + vec2(side * size * 0.42, size * 0.36);
    ui.painter().fill(Rect::from_center_size(corner, vec2(11.0, 11.0)), 5.5, ground);
    ui.painter().icon(corner, 8.0, sign, ground.contrasting());
}

/// So that nobody overlooks it, on a light bar and on a dark one.
fn is_used(ui: &Ui) -> Color {
    if ui.surface.text().luma() > 0.5 { ATTENTION_ON_DARK } else { ATTENTION }
}

/// One beside the other. Nobody knows the name of some.
fn used_by(programs: &[String], words: &Words, by: &str, unknown: &str) -> String {
    let one = |program: &String| {
        if program.is_empty() { words.say(unknown).to_string() } else { words.fill(by, &[("program", program)]) }
    };
    programs.iter().map(one).collect::<Vec<_>>().join(" · ")
}

fn has_tunnel(network: &Network) -> bool {
    network.tunnels.iter().any(|tunnel| tunnel.stand == Stand::On)
}

pub fn sound_sign(output: &Device) -> Icon {
    match output.level.loud {
        _ if output.level.is_silent => icons::SPEAKER_MUTE,
        0 => icons::SPEAKER_MUTE,
        1..50 => icons::SPEAKER_LOW,
        _ => icons::SPEAKER,
    }
}

/// One that is as full as the real one.
pub fn show_battery(ui: &mut Ui, place: Rect, battery: Battery, is_mirrored: bool, percent: Option<&Arc<TextLayout>>) {
    let line = ui.surface.text();
    let fills = battery.flow == Flow::Fills;
    let left = if is_mirrored { place.max.x - BATTERY } else { place.min.x };
    let middle = place.center().y;
    let case = rect(left + 0.5, middle - 6.5, 23.0, 13.0);
    ui.painter().stroke(case, 4.0, 1.4, line);
    ui.painter().fill(rect(case.max.x + 1.2, middle - 2.5, 2.0, 5.0), 1.0, line);
    let inner = case.shrink(2.6);
    let color = match battery.level {
        _ if fills => FULL_AGAIN,
        0..LOW => ui.ctx.theme.danger,
        _ => line,
    };
    // Even an almost empty one shows that there is something left.
    let wide = (inner.width() * f32::from(battery.level) / 100.0).max(1.5);
    ui.painter().fill(rect(inner.min.x, inner.min.y, wide, inner.height()), 1.8, color);
    if fills {
        ui.painter().icon(case.center(), 11.0, icons::BOLT, line);
    }
    if let Some(text) = percent {
        let left = if is_mirrored { place.min.x } else { place.max.x - text.size.x };
        ui.painter().text(vec2(left.round(), (middle - text.size.y / 2.0).round()), text, line);
    }
}

fn about_network(network: &Network, words: &Words) -> String {
    let way = match &network.way {
        Some(Way::Radio { name, .. }) => name,
        Some(Way::Cable) => words.say("Cable"),
        Some(Way::Mobile) => words.say("Mobile network"),
        None if network.begins => words.say("Connecting…"),
        None => words.say("No network"),
    };
    let more = match network.trouble {
        Some(Trouble::Portal) => words.say("A web page wants something first"),
        Some(Trouble::NoInternet) => words.say("No internet"),
        None if has_tunnel(network) => words.say("VPN is on"),
        None => return way.to_string(),
    };
    format!("{way} · {more}")
}

fn about_sound(output: &Device, words: &Words) -> String {
    format!("{} · {}", output.name, about_level(output.level, words))
}

pub fn about_level(level: Level, words: &Words) -> String {
    if level.is_silent { words.say("Silent").to_string() } else { format!("{}%", level.loud) }
}

pub fn about_battery(battery: Battery, words: &Words) -> String {
    let what = if battery.is_ups { words.say("UPS") } else { words.say("Battery") };
    let level = format!("{what} · {}%", battery.level);
    let Some(minutes) = battery.minutes else {
        let fills = battery.flow == Flow::Fills;
        return if fills { format!("{level} · {}", words.say("Charging")) } else { level };
    };
    let (hours, minutes) = ((minutes / 60).to_string(), format!("{:02}", minutes % 60));
    let time = [("hours", hours.as_str()), ("minutes", minutes.as_str())];
    let rest = match battery.flow {
        Flow::Fills => words.fill("Full in {hours}:{minutes} h", &time),
        Flow::Drains => words.fill("{hours}:{minutes} h left", &time),
        Flow::Rests => return level,
    };
    format!("{level} · {rest}")
}

#[cfg(test)]
mod tests {
    use plumora_look::link::{Battery, Device, Flow, Level, Network, Stand, Trouble, Tunnel, Way};
    use plumora_look::words::{Language, Words};

    use super::{about_battery, about_network, about_sound, used_by};

    fn words() -> Words {
        Words::of(Language::from_locale("en"))
    }

    #[test]
    fn the_network_is_told_with_its_trouble() {
        let mut network = Network { way: Some(Way::Radio { name: "Home".into(), step: 2 }), ..Network::default() };
        assert_eq!(about_network(&network, &words()), "Home");
        network.tunnels.push(Tunnel { id: "u".into(), name: "Work".into(), stand: Stand::On });
        assert_eq!(about_network(&network, &words()), "Home · VPN is on");
        network.trouble = Some(Trouble::NoInternet);
        assert_eq!(about_network(&network, &words()), "Home · No internet");
        assert_eq!(about_network(&Network::default(), &words()), "No network");
        assert_eq!(about_network(&Network { begins: true, ..Network::default() }, &words()), "Connecting…");
    }

    #[test]
    fn the_battery_says_how_long() {
        let battery = |flow, minutes| Battery { level: 82, flow, minutes, is_ups: false };
        let about = |flow, minutes| about_battery(battery(flow, minutes), &words());
        assert_eq!(about(Flow::Drains, Some(125)), "Battery · 82% · 2:05 h left");
        assert_eq!(about(Flow::Fills, Some(9)), "Battery · 82% · Full in 0:09 h");
        assert_eq!(about(Flow::Fills, None), "Battery · 82% · Charging");
        assert_eq!(about(Flow::Rests, Some(9)), "Battery · 82%");
    }

    #[test]
    fn whoever_listens_or_looks_is_named() {
        let of = |all: &[&str]| {
            let all: Vec<String> = all.iter().map(ToString::to_string).collect();
            used_by(&all, &words(), "{program} uses the camera", "The camera is in use")
        };
        assert_eq!(of(&["Firefox", "Cheese"]), "Firefox uses the camera · Cheese uses the camera");
        assert_eq!(of(&[""]), "The camera is in use");
    }

    #[test]
    fn a_silent_device_says_so() {
        let level = Level { loud: 40, is_silent: false };
        let mut output = Device { id: "a".into(), name: "Speaker".into(), level, is_chosen: true };
        assert_eq!(about_sound(&output, &words()), "Speaker · 40%");
        output.level.is_silent = true;
        assert_eq!(about_sound(&output, &words()), "Speaker · Silent");
    }
}
