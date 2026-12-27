//! How the networks look, in the panel and on their page of the settings.

use super::*;
use alovira::access::{AccessNode, Role};

const LINE: f32 = 50.0;
const FIELD: f32 = 48.0;
const BUTTONS: f32 = 46.0;
/// Between two groups.
const SPACE: f32 = 12.0;
/// So many networks are shown first; the way to the others needs a row as well.
const FIRST: usize = 6;
/// What stands before the names.
const BEFORE: f32 = 46.0;

// The parts of the sign for Wi-Fi, from the weakest on.
const STEPS: [Icon; 4] = [
    Icon::line("Wi-Fi", "M12 19.8H12.1"),
    Icon::line("Wi-Fi", "M9.4 16.7Q12 14.6 14.6 16.7M12 19.8H12.1"),
    Icon::line("Wi-Fi", "M6.3 13.2Q12 8.2 17.7 13.2M9.4 16.7Q12 14.6 14.6 16.7M12 19.8H12.1"),
    icons::WIFI,
];

/// What is asked for in a field.
#[derive(Clone, Copy, PartialEq)]
enum Asks {
    NameOfNetwork,
    /// The place in the list of what is typed.
    Secret(usize),
}

/// What a click does.
#[derive(Clone)]
enum Press {
    Choose(Entry),
    Switch(Entry, bool),
    Wifi(bool),
    Forget(Entry),
    Details(Option<Entry>),
    Cancel(Entry),
    Answer(bool),
    Password,
    Portal,
    All,
}

#[derive(Clone, Copy)]
enum Sign {
    Icon(Icon),
    /// How strong the radio is.
    Strength(u8),
}

enum End {
    Nothing,
    /// Whether it needs a password.
    Lock,
    Switch(bool),
    Way(Icon),
}

struct Line {
    sign: Sign,
    name: String,
    /// What there is to say about it, below its name.
    state: String,
    end: End,
    press: Option<Press>,
    is_on: bool,
    is_open: bool,
    /// Whether something goes on.
    is_busy: bool,
}

/// What stands one below the other.
enum Piece {
    Line(Line),
    Note(Icon, String, bool),
    Field(Asks, String),
    /// What can be read, and copied by hand: its name and itself.
    Fact(Word, String),
    Buttons(Vec<(Word, Press, bool)>),
}

impl Piece {
    fn say(icon: Icon, text: &str) -> Self {
        Self::Note(icon, text.to_string(), false)
    }

    fn warn(text: &str) -> Self {
        Self::Note(icons::WARNING, text.to_string(), true)
    }
}

fn note_style() -> TextStyle {
    TextStyle::new(12.5)
}

/// The sign for a radio of this strength: what it does not reach is faint.
fn show_strength(ui: &mut Ui, center: Vec2, size: f32, step: u8, color: Color) {
    ui.painter().icon(center, size, icons::WIFI, color.fade(0.3));
    ui.painter().icon(center, size, STEPS[usize::from(step).min(3)], color);
}

impl Shell {
    /// The sign of what connects the computer, for the bar and the panel. In its corner stands whether a
    /// VPN is on, or that there is no internet.
    pub(in crate::shell) fn show_network_sign(&self, ui: &mut Ui, center: Vec2, size: f32, color: Color) {
        let link = &self.network;
        match link.by {
            Some(Network::Radio) => show_strength(ui, center, size, link.step, color),
            Some(Network::Cable) => ui.painter().icon(center, size, icons::ETHERNET, color),
            Some(Network::Mobile) => ui.painter().icon(center, size, icons::SIGNAL, color),
            None if link.begins => ui.painter().icon(center, size, icons::WIFI, color.fade(0.45)),
            None => ui.painter().icon(center, size, icons::WIFI_OFF, color),
        }
        let accent = ui.ctx.theme.accent;
        let (ground, icon) = match link.trouble {
            Trouble::None if link.vpn => (accent, icons::LOCK_SOLID),
            Trouble::None => return,
            Trouble::Portal | Trouble::NoInternet => (Color::hex(0xD9730D), MARK),
        };
        let side = if self.language.starts_right() { -1.0 } else { 1.0 };
        let corner = center + vec2(side * size * 0.42, size * 0.36);
        ui.painter().fill(Rect::from_center_size(corner, vec2(11.0, 11.0)), 5.5, ground);
        ui.painter().icon(corner, 8.0, icon, ground.contrasting());
    }

    /// What connects the computer, in a word or by its name.
    pub(in crate::shell) fn network_state(&self) -> &str {
        let link = &self.network;
        match link.by {
            _ if link.begins => self.say(Word::Connecting),
            None => self.say(Word::NotConnected),
            Some(_) if link.trouble != Trouble::None => self.say(Word::NoInternet),
            Some(_) if !link.name.is_empty() => &link.name,
            Some(_) => self.say(Word::Connected),
        }
    }

    pub(in crate::shell) fn is_connected(&self) -> bool {
        self.network.by.is_some()
    }

    /// The networks in the place of the switches.
    pub(in crate::shell) fn networks_in_panel(&mut self, ui: &mut Ui) {
        let area = ui.area();
        self.read_networks();
        let color = ui.surface.text();
        let back = self.turn(area, rect(area.min.x, area.min.y, 36.0, 36.0));
        let way = if self.language.starts_right() { icons::CHEVRON_RIGHT } else { icons::CHEVRON_LEFT };
        if self.sign_button(ui, back, way, Word::Back) {
            self.networks.is_open = false;
            ui.ctx.request_repaint();
        }
        let title = rect(area.min.x + 44.0, area.min.y, area.width() - 88.0, 36.0);
        let bold = TextStyle::new(17.0).weight(Weight::Bold).max_lines(1);
        self.label(ui, title, self.say(Word::Network), bold, color);
        let again = self.turn(area, rect(area.max.x - 36.0, area.min.y, 36.0, 36.0));
        self.search_button(ui, again);
        let rest = Rect::from_min_max(vec2(area.min.x, area.min.y + 46.0), area.max);
        ui.at(Id::new("networks"), rest, |ui| {
            let scroll = Scroll::vertical();
            self.reveal_network(ui, &scroll, rest);
            roll(ui, &scroll, rest.height(), |ui| {
                // The bar for scrolling stands beside them.
                let width = ui.available_width() - 10.0;
                let place = rect(ui.cursor().x, ui.cursor().y, width, 0.0);
                let height = self.show_networks(ui, place);
                ui.reserve(vec2(width, height + 4.0));
            });
        });
    }

    /// Rolls so far that all of a network is seen that has just opened. Has to come before the roll.
    pub(in crate::shell) fn reveal_network(&mut self, ui: &mut Ui, scroll: &Scroll, view: Rect) {
        let Some(place) = self.networks.found.take() else { return };
        let above = place.min.y - FADE - view.min.y;
        // Its name stays in the view if not everything fits.
        let by = (place.max.y + FADE - view.max.y).max(0.0).min(above);
        if by != 0.0 {
            let offset = scroll.offset(ui);
            scroll.scroll_to(ui, offset + vec2(0.0, by));
        }
    }

    /// The same on a page of the settings, which has to know beforehand how high it is.
    pub(in crate::shell) fn networks_on_page(&mut self, ui: &mut Ui, place: Rect) {
        self.read_networks();
        let height = self.show_networks(ui, place);
        if height != self.networks.height {
            self.networks.height = height;
            ui.ctx.request_repaint();
        }
    }

    pub(in crate::shell) fn networks_height(&self) -> f32 {
        self.networks.height
    }

    /// A button that is only a sign, with its name for those who cannot see it.
    fn sign_button(&self, ui: &mut Ui, place: Rect, icon: Icon, name: Word) -> bool {
        let r = spot(ui, ("sign", name as usize), place, false);
        let color = ui.surface.text();
        ui.painter().icon(place.center(), 18.0, icon, color);
        ui.describe(|| AccessNode::new(r.id, Role::Button, place, self.say(name)));
        r.clicked
    }

    /// Searches again, or shows that it is done just now.
    fn search_button(&mut self, ui: &mut Ui, place: Rect) {
        if !self.networks.lists.wifi_on || self.networks.lists.radios.is_empty() {
            return;
        }
        if self.networks.searching.is_some() {
            let inner = Rect::from_center_size(place.center(), vec2(18.0, 18.0));
            ui.at(Id::new("searching"), inner, |ui| ui.add(Spinner::new().diameter(18.0)));
            let name = self.say(Word::Searching);
            ui.describe(|| AccessNode::new(Id::new("searching now"), Role::Label, place, name));
        } else if self.sign_button(ui, place, icons::REFRESH, Word::SearchAgain) {
            self.search_networks();
        }
    }

    /// Draws all groups from a place on, and says how high they are.
    fn show_networks(&mut self, ui: &mut Ui, place: Rect) -> f32 {
        let groups = self.groups();
        let (mut top, mut pressed) = (place.min.y, None);
        // What just opened or failed, with all that belongs to it.
        let mut open: Option<Rect> = None;
        for (number, group) in groups.into_iter().enumerate() {
            let heights: Vec<f32> = group.iter().map(|piece| height_of(ui, piece, place.width())).collect();
            let ground = rect(place.min.x, top, place.width(), heights.iter().sum());
            let color = ui.surface.fill().fade(0.5);
            ui.painter().fill(ground, 14.0, color);
            let mut line = ground;
            for (index, (piece, height)) in group.into_iter().zip(heights).enumerate() {
                let row = rect(place.min.x, top, place.width(), height);
                top += height;
                match (&piece, &mut open) {
                    (Piece::Line(now), _) => {
                        line = row;
                        if now.is_open {
                            open = Some(row);
                        }
                    }
                    // What belongs to it stands right below it.
                    (_, Some(place)) if place.max.y == row.min.y => place.max.y = row.max.y,
                    (Piece::Note(_, _, true), _) => {
                        let first = if index == 0 { row } else { line };
                        open = Some(Rect::from_min_max(first.min, row.max));
                    }
                    _ => {}
                }
                // Hundreds of them can be there, of which a few are seen. One more stays at each edge, for
                // the key Tab.
                let view = ui.clip();
                if row.max.y < view.min.y - 60.0 || row.min.y > view.max.y + 60.0 {
                    continue;
                }
                if index > 0 && matches!(piece, Piece::Line(_)) {
                    let line = ui.surface.separator();
                    let ends = [row.min.x + 14.0, row.max.x - 14.0].map(|x| vec2(x, row.min.y));
                    ui.painter().line(ends[0], ends[1], 1.0, line);
                }
                pressed = self.show_piece(ui, row, (number, index), piece).or(pressed);
            }
            top += SPACE;
        }
        if std::mem::take(&mut self.networks.seeks) && open.is_some() {
            self.networks.found = open;
            ui.ctx.request_repaint();
        }
        if let Some(press) = pressed {
            self.press_network(press);
            ui.ctx.request_repaint();
        }
        self.wait_for_networks(ui);
        top - place.min.y - SPACE
    }

    /// Comes back when time alone changes what is shown.
    fn wait_for_networks(&self, ui: &mut Ui) {
        let own = &self.networks;
        let mut wait = |since: Instant, most: Duration| {
            let rest = most.saturating_sub(since.elapsed()) + Duration::from_millis(50);
            ui.ctx.request_repaint_after(rest);
        };
        if let Phase::Asked(since) = own.phase
            && since.elapsed() < SILENCE
        {
            wait(since, SILENCE);
        }
        if let Some((_, since)) = own.wished {
            wait(since, TRUST);
        }
    }

    fn press_network(&mut self, press: Press) {
        match press {
            Press::Choose(entry) => {
                let own = &mut self.networks;
                let is_same = own.chosen.as_ref() == Some(&entry);
                own.wipe();
                // Why it did not work the last time says what it needs now.
                own.failure = own.failure.take().filter(|(failed, _)| *failed == entry && !is_same);
                (own.chosen, own.is_new, own.seeks) = ((!is_same).then_some(entry), !is_same, !is_same);
            }
            Press::Switch(entry, on) => self.switch_network(entry, on),
            Press::Wifi(on) => self.set_wifi(on),
            Press::Forget(entry) => self.forget_network(entry),
            Press::Details(entry) => self.show_details(entry.as_ref()),
            Press::Cancel(entry) => self.cancel_network(|doing| doing.entry == entry),
            Press::Answer(with_secrets) => self.answer_network(with_secrets),
            Press::Password => self.show_hotspot(),
            Press::Portal => self.open_portal(),
            Press::All => self.networks.shows_all = !self.networks.shows_all,
        }
    }

    /// Everything that is shown, in groups.
    fn groups(&self) -> Vec<Vec<Piece>> {
        let own = &self.networks;
        if let Some(question) = &own.question {
            return vec![self.ask_for_secrets(question)];
        }
        match own.phase {
            Phase::Missing => return vec![vec![Piece::say(icons::INFO, self.say(Word::NoManager))]],
            Phase::Asked(since) if since.elapsed() < SILENCE => {
                return vec![vec![Piece::say(icons::REFRESH, self.say(Word::Searching))]];
            }
            Phase::Asked(_) | Phase::Strange => {
                return vec![vec![Piece::warn(self.say(Word::NetworkSilent))]];
            }
            Phase::Ready => {}
        }
        let mut groups = vec![self.trouble(), self.wifi()];
        groups.push(own.lists.wires.iter().flat_map(|wire| self.wire(wire)).collect());
        groups.push(own.lists.tunnels.iter().flat_map(|tunnel| self.tunnel(tunnel)).collect());
        groups.push(self.mobile());
        groups.push(self.hotspot());
        groups.retain(|group| !group.is_empty());
        groups
    }

    /// What has to be said before everything else.
    fn trouble(&self) -> Vec<Piece> {
        let own = &self.networks;
        let mut pieces = Vec::new();
        // Else it stands with the network that is open, or with its switch.
        if let Some((entry @ (Entry::Wifi | Entry::Net(..) | Entry::Hidden), failure)) = &own.failure
            && own.chosen.as_ref() != Some(entry)
        {
            let name = own.net(entry).map(|net| net.name.as_str());
            let name = name.unwrap_or_else(|| self.name_of_choice(entry));
            pieces.push(Piece::warn(&format!("{name}: {}", self.say(word_of(*failure)))));
        }
        match own.lists.trouble {
            Trouble::None => {}
            Trouble::Portal => {
                pieces.push(Piece::say(icons::GLOBE_ALERT, self.say(Word::PortalNote)));
                pieces.push(Piece::Buttons(vec![(Word::OpenLogin, Press::Portal, true)]));
            }
            Trouble::NoInternet => {
                pieces.push(Piece::say(icons::GLOBE_ALERT, self.say(Word::NoInternetNote)));
            }
        }
        pieces
    }

    /// What a connection does just now, in words. Nothing if it does nothing.
    fn progress(&self, entry: &Entry, stand: Stand) -> Option<Word> {
        let doing = self.networks.doing.iter().find(|doing| doing.entry == *entry);
        match doing.map_or(stand, |doing| doing.stand) {
            Stand::Begins => Some(Word::Connecting),
            Stand::Nearly => Some(Word::GettingAddress),
            Stand::On if doing.is_none() => Some(Word::Connected),
            _ => None,
        }
    }

    fn wifi(&self) -> Vec<Piece> {
        let own = &self.networks;
        if !own.lists.has_radio {
            return vec![Piece::say(icons::WIFI_OFF, self.say(Word::NoRadio))];
        }
        let is_on = own.lists.wifi_allowed && own.wished.map_or(own.lists.wifi_on, |(on, _)| on);
        let mut pieces = vec![Piece::Line(Line {
            sign: Sign::Icon(if is_on { icons::WIFI } else { icons::WIFI_OFF }),
            name: self.say(Word::WiFi).to_string(),
            state: String::new(),
            end: End::Switch(is_on),
            press: own.lists.wifi_allowed.then_some(Press::Wifi(!is_on)),
            is_on: false,
            is_open: false,
            is_busy: false,
        })];
        if !own.lists.wifi_allowed {
            pieces.push(Piece::say(icons::INFO, self.say(Word::RadioBlocked)));
        }
        if !is_on {
            return pieces;
        }
        let nets = &own.lists.nets;
        if nets.is_empty() {
            let word = if own.searching.is_some() { Word::Searching } else { Word::NoNetworks };
            pieces.push(Piece::say(icons::SEARCH, self.say(word)));
        }
        let is_long = nets.len() > FIRST + 1;
        let shown = if is_long && !own.shows_all { FIRST } else { nets.len() };
        for (index, net) in nets.iter().enumerate() {
            let entry = Entry::Net(net.ssid.clone(), net.guard);
            // The one that is open stays, also if others have come before it.
            if index < shown || own.chosen.as_ref() == Some(&entry) || own.is_doing(&entry) {
                self.net(net, entry, &mut pieces);
            }
        }
        if is_long {
            let way = if own.shows_all { icons::CHEVRON_UP } else { icons::CHEVRON_DOWN };
            pieces.push(Piece::Line(Line {
                sign: Sign::Icon(icons::MENU),
                name: format!("{} ({})", self.say(Word::AllNetworks), nets.len()),
                state: String::new(),
                end: End::Way(way),
                press: Some(Press::All),
                is_on: false,
                is_open: false,
                is_busy: false,
            }));
        }
        self.hidden(&mut pieces);
        pieces
    }

    /// A network, and what can be done with it if it is open.
    fn net(&self, net: &Net, entry: Entry, pieces: &mut Vec<Piece>) {
        let own = &self.networks;
        let is_chosen = own.chosen.as_ref() == Some(&entry);
        let progress = self.progress(&entry, net.stand);
        let is_busy =
            own.busy.contains(&entry) || matches!(progress, Some(Word::Connecting | Word::GettingAddress));
        let state = progress.or((!net.known.is_empty()).then_some(Word::Saved));
        pieces.push(Piece::Line(Line {
            sign: Sign::Strength(net.step),
            name: net.name.clone(),
            state: state.map(|word| self.say(word).to_string()).unwrap_or_default(),
            end: if net.guard == Guard::Open { End::Nothing } else { End::Lock },
            press: Some(Press::Choose(entry.clone())),
            is_on: net.stand == Stand::On,
            is_open: is_chosen,
            is_busy,
        }));
        if !is_chosen {
            return;
        }
        if let Some(failure) = own.failure_at(&entry) {
            pieces.push(Piece::warn(self.say(word_of(failure))));
        }
        let forget = (Word::Forget, Press::Forget(entry.clone()), false);
        if own.is_doing(&entry) {
            pieces.push(Piece::Buttons(vec![(Word::Cancel, Press::Cancel(entry), false)]));
        } else if net.stand != Stand::Off {
            let mut buttons = vec![(Word::Disconnect, Press::Switch(entry.clone(), false), true)];
            if !net.known.is_empty() && net.guard != Guard::Company {
                buttons.push(forget);
            }
            pieces.push(Piece::Buttons(buttons));
        } else if matches!(net.guard, Guard::Company | Guard::Old) && net.known.is_empty() {
            let word = if net.guard == Guard::Old { Word::OldNote } else { Word::CompanyNote };
            let icon = if net.guard == Guard::Old { icons::SHIELD_ALERT } else { icons::BUILDING };
            pieces.push(Piece::say(icon, self.say(word)));
            let details = Press::Details(Some(entry));
            pieces.push(Piece::Buttons(vec![(Word::NetworkDetails, details, true)]));
        } else {
            if own.needs_password(net) {
                pieces.push(Piece::Field(Asks::Secret(0), self.name(Word::Password)));
            } else if net.guard == Guard::Open && !net.is_veiled {
                pieces.push(Piece::say(icons::GLOBE_ALERT, self.say(Word::OpenNote)));
            }
            let mut buttons = vec![(Word::Connect, Press::Switch(entry.clone(), true), true)];
            if net.guard == Guard::Company {
                buttons.push((Word::NetworkDetails, Press::Details(Some(entry)), false));
            } else if !net.known.is_empty() {
                buttons.push(forget);
            }
            pieces.push(Piece::Buttons(buttons));
        }
    }

    /// The way to a network that does not say its name.
    fn hidden(&self, pieces: &mut Vec<Piece>) {
        let own = &self.networks;
        let is_chosen = own.chosen == Some(Entry::Hidden);
        let progress = self.progress(&Entry::Hidden, Stand::Off);
        pieces.push(Piece::Line(Line {
            sign: Sign::Icon(icons::PLUS),
            name: self.name(Word::HiddenNetwork),
            state: progress.map(|word| self.name(word)).unwrap_or_default(),
            end: End::Way(if is_chosen { icons::CHEVRON_UP } else { icons::CHEVRON_DOWN }),
            press: Some(Press::Choose(Entry::Hidden)),
            is_on: false,
            is_open: is_chosen,
            is_busy: progress.is_some(),
        }));
        if !is_chosen {
            return;
        }
        if let Some(failure) = own.failure_at(&Entry::Hidden) {
            pieces.push(Piece::warn(self.say(word_of(failure))));
        }
        if own.is_doing(&Entry::Hidden) {
            pieces.push(Piece::Buttons(vec![(Word::Cancel, Press::Cancel(Entry::Hidden), false)]));
            return;
        }
        pieces.push(Piece::Field(Asks::NameOfNetwork, self.name(Word::NetworkName)));
        pieces.push(Piece::Field(Asks::Secret(0), self.name(Word::Password)));
        pieces.push(Piece::Buttons(vec![(Word::Connect, Press::Switch(Entry::Hidden, true), true)]));
    }

    /// Something with a switch, and why it did not work.
    fn with_switch(
        &self,
        icon: Icon,
        name: &str,
        entry: Entry,
        stand: Stand,
        state: Option<Word>,
    ) -> Vec<Piece> {
        let (is_on, is_hotspot) = (self.networks.is_on(&entry, stand), entry == Entry::Hotspot);
        let progress = self.progress(&entry, stand);
        let is_busy = self.networks.busy.contains(&entry)
            || matches!(progress, Some(Word::Connecting | Word::GettingAddress));
        let failure = self.networks.failure_at(&entry);
        let mut pieces = vec![Piece::Line(Line {
            sign: Sign::Icon(icon),
            name: if name.is_empty() { self.name_of_choice(&entry).to_string() } else { name.to_string() },
            state: match progress.or(state) {
                // Others connect with it.
                Some(Word::Connected) if is_hotspot => self.name(Word::On),
                state => state.map(|word| self.name(word)).unwrap_or_default(),
            },
            end: End::Switch(is_on),
            press: Some(Press::Switch(entry, !is_on)),
            is_on: stand == Stand::On,
            is_open: false,
            is_busy,
        })];
        if let Some(failure) = failure {
            pieces.push(Piece::warn(self.say(word_of(failure))));
            if failure == Failure::OwnDialog {
                pieces.push(Piece::Buttons(vec![(Word::NetworkDetails, Press::Details(None), true)]));
            }
        }
        pieces
    }

    fn wire(&self, wire: &world::Wire) -> Vec<Piece> {
        let entry = Entry::Wire(wire.device.clone());
        let name = if wire.name.is_empty() {
            self.name(Word::Wired)
        } else {
            format!("{} · {}", self.say(Word::Wired), wire.name)
        };
        if wire.is_plugged {
            return self.with_switch(icons::ETHERNET, &name, entry, wire.stand, None);
        }
        vec![Piece::Line(Line {
            sign: Sign::Icon(icons::ETHERNET),
            name,
            state: self.name(Word::NoCable),
            end: End::Nothing,
            press: None,
            is_on: false,
            is_open: false,
            is_busy: false,
        })]
    }

    fn tunnel(&self, tunnel: &world::Tunnel) -> Vec<Piece> {
        let entry = Entry::Tunnel(tunnel.connection.clone());
        self.with_switch(icons::SHIELD, &tunnel.name, entry, tunnel.stand, Some(Word::Vpn))
    }

    fn mobile(&self) -> Vec<Piece> {
        let Some(mobile) = &self.networks.lists.mobile else { return Vec::new() };
        let entry = Entry::Mobile(mobile.device.clone());
        let state = (!mobile.name.is_empty()).then_some(Word::MobileData);
        self.with_switch(icons::SIGNAL, &mobile.name, entry, mobile.stand, state)
    }

    fn hotspot(&self) -> Vec<Piece> {
        let own = &self.networks;
        let is_wifi_on = own.lists.wifi_on && own.lists.wifi_allowed;
        let Some(hotspot) = own.lists.hotspot.as_ref().filter(|_| is_wifi_on) else { return Vec::new() };
        let mut pieces = self.with_switch(icons::BROADCAST, "", Entry::Hotspot, hotspot.stand, None);
        if hotspot.stand != Stand::On {
            pieces.push(Piece::say(icons::INFO, self.say(Word::HotspotNote)));
            return pieces;
        }
        pieces.push(Piece::Fact(Word::NetworkName, hotspot.name.clone()));
        pieces.push(match &own.hotspot {
            Some(secret) => Piece::Fact(Word::Password, secret.0.clone()),
            None => Piece::Buttons(vec![(Word::ShowPassword, Press::Password, false)]),
        });
        pieces
    }

    /// NetworkManager wants to know something, and everything else waits.
    fn ask_for_secrets(&self, question: &Question) -> Vec<Piece> {
        let name = if question.name.is_empty() { self.say(Word::Vpn) } else { &question.name };
        let mut pieces = vec![Piece::Line(Line {
            sign: Sign::Icon(icons::KEY),
            name: name.to_string(),
            state: String::new(),
            end: End::Nothing,
            press: None,
            is_on: false,
            is_open: true,
            is_busy: false,
        })];
        if !question.text.is_empty() {
            pieces.push(Piece::say(icons::INFO, &question.text));
        }
        for (index, field) in question.fields.iter().enumerate() {
            let name = match field.as_str() {
                "password" | "Xauth password" => self.name(Word::Password),
                "private-key" => self.name(Word::PrivateKey),
                "private-key-password" | "cert-pass" => self.name(Word::KeyPassword),
                "pin" => "PIN".to_string(),
                // The plugin says no better word.
                other => format!("{} ({other})", self.say(Word::Password)),
            };
            pieces.push(Piece::Field(Asks::Secret(index), name));
        }
        let buttons =
            vec![(Word::Connect, Press::Answer(true), true), (Word::Cancel, Press::Answer(false), false)];
        pieces.push(Piece::Buttons(buttons));
        pieces
    }

    fn show_piece(&mut self, ui: &mut Ui, row: Rect, number: (usize, usize), piece: Piece) -> Option<Press> {
        match piece {
            Piece::Line(line) => self.show_line(ui, row, number, line),
            Piece::Note(icon, text, is_warning) => {
                let color = if is_warning { ui.ctx.theme.danger } else { ui.surface.secondary() };
                let sign = self.turn(row, rect(row.min.x + 14.0, row.min.y + 9.0, 20.0, 20.0));
                ui.painter().icon(sign.center(), 17.0, icon, color);
                let place = rect(row.min.x + BEFORE, row.min.y, row.width() - BEFORE - 14.0, row.height());
                let ink = if is_warning { color } else { ui.surface.text() };
                self.write(ui, self.turn(row, place), &text, note_style(), ink);
                let id = ui.name(("note", number));
                ui.describe(|| AccessNode::new(id, Role::Label, row, text));
                None
            }
            Piece::Fact(word, text) => {
                let half = (row.width() - 28.0) / 2.0;
                let name = self.turn(row, rect(row.min.x + 14.0, row.min.y, half - 6.0, row.height()));
                let quiet = ui.surface.secondary();
                self.label(ui, name, self.say(word), TextStyle::new(12.5).max_lines(1), quiet);
                let end = self.turn(row, rect(row.min.x + 14.0 + half, row.min.y, half, row.height()));
                let side = if self.language.starts_right() { 0.0 } else { 1.0 };
                let color = ui.surface.text();
                let bold = TextStyle::new(14.0).weight(Weight::Bold).max_lines(1);
                label(ui, end, &text, bold, color, side);
                None
            }
            Piece::Field(asks, hint) => self.show_field(ui, row, asks, &hint),
            Piece::Buttons(buttons) => {
                let place = rect(row.min.x + 12.0, row.min.y + 2.0, row.width() - 24.0, 34.0);
                let words: Vec<(String, bool)> =
                    buttons.iter().map(|(word, _, strong)| (self.name(*word), *strong)).collect();
                let clicked = self.one_of(ui, place, ("network", number), &words)?;
                buttons.into_iter().nth(clicked).map(|(_, press, _)| press)
            }
        }
    }

    fn show_line(&mut self, ui: &mut Ui, row: Rect, number: (usize, usize), line: Line) -> Option<Press> {
        let place = row.shrink(3.0);
        let r = line.press.as_ref().map(|_| spot(ui, ("network", number), place, line.is_open));
        let (text, accent) = (ui.surface.text(), ui.ctx.theme.accent);
        let color = if line.is_on { accent.lerp(text, 0.15) } else { text };
        let sign = self.turn(row, rect(row.min.x + 14.0, row.min.y, 20.0, row.height())).center();
        if line.is_busy {
            let inner = Rect::from_center_size(sign, vec2(18.0, 18.0));
            ui.at(Id::new(("busy", number)), inner, |ui| ui.add(Spinner::new().diameter(18.0)));
        } else {
            match line.sign {
                Sign::Icon(icon) => ui.painter().icon(sign, 19.0, icon, color),
                Sign::Strength(step) => show_strength(ui, sign, 19.0, step, color),
            }
        }
        let after = match line.end {
            End::Nothing => 14.0,
            End::Lock | End::Way(_) => 42.0,
            End::Switch(_) => 70.0,
        };
        let part = |top: f32, height: f32| {
            let width = row.width() - BEFORE - after;
            self.turn(row, rect(row.min.x + BEFORE, row.min.y + top, width, height))
        };
        let weight = if line.is_on { Weight::Bold } else { Weight::Regular };
        let style = TextStyle::new(13.5).weight(weight).max_lines(1);
        if line.state.is_empty() {
            self.label(ui, part(0.0, row.height()), &line.name, style, text);
        } else {
            self.label(ui, part(7.0, 19.0), &line.name, style, text);
            let quiet = ui.surface.secondary();
            self.label(ui, part(26.0, 17.0), &line.state, TextStyle::new(12.0).max_lines(1), quiet);
        }
        let end = self.turn(row, rect(row.max.x - 34.0, row.min.y, 20.0, row.height())).center();
        let quiet = ui.surface.secondary();
        let mut is_on = None;
        match line.end {
            End::Nothing => {}
            End::Lock => ui.painter().icon(end, 15.0, icons::LOCK, quiet),
            End::Way(icon) => ui.painter().icon(end, 16.0, icon, quiet),
            End::Switch(on) => {
                let switch = self.turn(row, rect(row.max.x - 58.0, row.center().y - 12.0, 44.0, 24.0));
                self.show_switch(ui, Id::new(("network switch", number)), switch, on);
                is_on = Some(on);
            }
        }
        let r = r?;
        ui.describe(|| {
            let role = if is_on.is_some() { Role::Switch } else { Role::Button };
            let mut node = AccessNode::new(r.id, role, row, line.name).value(line.state);
            node.toggled = is_on;
            if matches!(line.end, End::Lock | End::Way(_)) { node.expanded(line.is_open) } else { node }
        });
        line.press.filter(|_| r.clicked)
    }

    /// A field to type in. The key Enter does what the button below it does.
    fn show_field(&mut self, ui: &mut Ui, row: Rect, asks: Asks, hint: &str) -> Option<Press> {
        const LONGEST: usize = 128;
        let is_question = self.networks.question.is_some();
        // Of a hidden network the name comes first, and stays when only the password was wrong.
        let has_name =
            is_question || self.networks.chosen != Some(Entry::Hidden) || !self.networks.name.is_empty();
        let is_first = asks == if has_name { Asks::Secret(0) } else { Asks::NameOfNetwork };
        let wants_focus = is_first && std::mem::take(&mut self.networks.is_new);
        let is_secret = asks != Asks::NameOfNetwork;
        let width = row.width() - 24.0 - if is_secret { 44.0 } else { 0.0 };
        let place = self.turn(row, rect(row.min.x + 12.0, row.min.y + 2.0, width, 38.0));
        let is_shown = self.networks.is_shown;
        let (mut entered, mut typed_in) = (false, None);
        let id = Id::new(("network field", if let Asks::Secret(index) = asks { index + 1 } else { 0 }));
        ui.at(id, place, |ui| {
            // A field has a ground of its own only on glass; here nobody would see where it is.
            ui.surface.glass = true;
            let own = &mut self.networks;
            let (text, icon) = match asks {
                Asks::NameOfNetwork => (&mut own.name, icons::WIFI),
                Asks::Secret(index) => (&mut own.secret(index).0, icons::LOCK),
            };
            let field = TextField::new(hint, text).icon(icon).width(width).max_length(LONGEST);
            let field = ui.add(if is_secret && !is_shown { field.password() } else { field });
            if wants_focus {
                ui.ctx.set_focus(Some(field.id));
                ui.ctx.request_repaint();
            }
            (entered, typed_in) = (field.submitted(ui), Some(field.id));
        });
        if is_secret {
            let eye = self.turn(row, rect(row.max.x - 50.0, row.min.y + 2.0, 38.0, 38.0));
            let r = spot(ui, ("eye", hint), eye, is_shown);
            let quiet = ui.surface.secondary();
            let icon = if is_shown { icons::EYE_OFF } else { icons::EYE };
            ui.painter().icon(eye.center(), 19.0, icon, quiet);
            let name = self.say(Word::ShowPassword);
            ui.describe(|| AccessNode::new(r.id, Role::Switch, eye, name).toggled(is_shown));
            if r.clicked {
                self.networks.is_shown = !is_shown;
                // Whoever looks at a password goes on typing.
                ui.ctx.set_focus(typed_in);
            }
        }
        if !entered {
            return None;
        }
        if is_question {
            return Some(Press::Answer(true));
        }
        self.networks.chosen.clone().map(|entry| Press::Switch(entry, true))
    }
}

/// An exclamation mark, for the corner of a sign.
const MARK: Icon = Icon::line("Warning", "M12 5V13.5M12 18.6H12.1").weight(1.9);

fn height_of(ui: &mut Ui, piece: &Piece, width: f32) -> f32 {
    match piece {
        Piece::Line(_) => LINE,
        Piece::Field(..) => FIELD,
        Piece::Buttons(_) => BUTTONS,
        Piece::Fact(..) => 34.0,
        Piece::Note(_, text, _) => {
            let room = width - BEFORE - 14.0;
            (ui.ctx.text.layout(text, &note_style(), Some(room)).size.y + 18.0).ceil()
        }
    }
}
