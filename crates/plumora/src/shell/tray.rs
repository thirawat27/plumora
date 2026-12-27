//! The signs of programs that run in the background, such as a chat: on the bar, behind the arrow when there
//! are many, and their menus.

mod bus;
mod icon;
mod item;
mod menu;
mod popup;
mod wire;

use super::bars::Rail;
use super::*;
use crate::bars::Edge;
use alovira::access::{AccessNode, Role};
use bus::Service;
use icon::Image;
use item::{Place, Sign, Status};
use menu::Line;
use popup::{Level, Next, Popup};
use std::sync::Arc;
use std::time::Instant;
use zbus::Message;

/// What a sign needs on the bar, and the arrow.
const SIGN: f32 = 32.0;
const ARROW: f32 = 26.0;
/// How large it is drawn.
const DRAWN: f32 = 20.0;
/// Between the last one and the network.
const BESIDE: f32 = 4.0;
/// What stays for the programs on a narrow bar: the places of four.
pub(super) const FOR_PROGRAMS: f32 = 192.0;

/// How long the pointer rests before a sign says what it is.
const REST: Duration = Duration::from_millis(500);
const TIP: f32 = 320.0;
/// So long the compositor may need for the word for a program, before another click asks again.
const PATIENCE: Duration = Duration::from_secs(1);

/// Gets what brings the word to the program, which it has to hear first.
type Call = Box<dyn FnOnce(&mut Shell, Option<Message>)>;

#[derive(Default)]
pub struct Tray {
    service: Option<Arc<Service>>,
    has_started: bool,
    signs: Vec<(Place, Arc<Sign>)>,
    /// Where they are on each bar, for the middle button and the wheel.
    places: HashMap<(u32, Edge), Vec<(Rect, Place)>>,
    /// Whether a page of the settings draws them in small, on several bars in one picture.
    is_small: bool,
    popup: Popup,
    /// The menu that comes when its program has said what is in it.
    next: Option<Next>,
    /// Counts the questions about menus, so that an old answer is not shown.
    turn: u64,
    pub(super) tip: Option<Tip>,
    /// What waits for the word with which a program can take the front, and for whom it is.
    calls: Vec<(Place, Arc<Sign>, Call)>,
    /// Since when the compositor is asked for that word.
    asked: Option<Instant>,
    /// Whether what is open has another size or place now.
    pub moved: bool,
    /// Whether that was open already, perhaps on another screen.
    pub elsewhere: bool,
}

/// What a sign says about itself, beside the bar.
pub struct Tip {
    text: String,
    /// The screen and the edge of its bar, and where its sign is along that.
    pub(super) bar: (u32, Edge),
    middle: f32,
    size: Vec2,
    since: Instant,
    pub shown: bool,
}

/// Where the signs are on the real bars.
pub(super) struct SmallTray(HashMap<(u32, Edge), Vec<(Rect, Place)>>);

/// Which signs stand on the bar, by their places in the list, and what they need.
#[derive(Debug, Default, PartialEq)]
pub(super) struct Shown {
    pub width: f32,
    on_bar: Vec<usize>,
    has_arrow: bool,
}

/// What a person can choose for a sign, in the order of the settings: by itself, on the bar, behind the arrow.
type Wanted = Option<bool>;

/// Divides signs between the bar and the arrow. Each has what it needs, what the person wants, and whether it
/// calls for attention. `most` stand on the bar by themselves, and all together have `room`.
fn divide(signs: &[(f32, Wanted, bool)], most: usize, room: f32) -> Shown {
    let mut on_bar = Vec::new();
    // What the person wants comes first where there is little room, and what calls even before.
    let ranks = |(_, wanted, calls): &(f32, Wanted, bool)| match (calls, wanted) {
        (true, _) => 0,
        (_, Some(true)) => 1,
        (_, None) => 2,
        (_, Some(false)) => 3,
    };
    let by_themselves = signs.iter().filter(|sign| ranks(sign) == 2).count();
    // The arrow takes the room of a sign: one more is as good as the arrow.
    let is_arrow_needed = signs.iter().any(|sign| ranks(sign) == 3);
    let most = if by_themselves == most + 1 && !is_arrow_needed { most + 1 } else { most };
    let all: f32 = signs.iter().filter(|sign| ranks(sign) < 3).map(|sign| sign.0).sum();
    let fits = all <= room && by_themselves <= most && !is_arrow_needed;
    let mut left = if fits { room } else { room - ARROW };
    let mut count = 0;
    for rank in 0..3 {
        for (index, sign) in signs.iter().enumerate().filter(|(_, sign)| ranks(sign) == rank) {
            if sign.0 > left || rank == 2 && count >= most {
                continue;
            }
            count += usize::from(rank == 2);
            left -= sign.0;
            on_bar.push(index);
        }
    }
    on_bar.sort_unstable();
    let has_arrow = on_bar.len() < signs.len();
    let width: f32 = on_bar.iter().map(|index| signs[*index].0).sum();
    let width = if signs.is_empty() { 0.0 } else { width + if has_arrow { ARROW } else { 0.0 } + BESIDE };
    Shown { width, on_bar, has_arrow }
}

/// The name of a sign in the settings: that of its program, without what would end it there.
fn key(id: &str) -> String {
    let plain: String = id.chars().take(60).map(|c| if c.is_alphanumeric() { c } else { '-' }).collect();
    if plain.is_empty() { "-".to_string() } else { plain }
}

/// Reads what the person has chosen for signs: `name:bar,other:arrow`.
pub fn read_wishes(text: &str) -> Vec<(String, bool)> {
    let one = |part: &str| {
        let (name, place) = part.split_once(':')?;
        let on_bar = match place {
            "bar" => true,
            "arrow" => false,
            _ => return None,
        };
        (key(name) == name).then(|| (name.to_string(), on_bar))
    };
    text.split(',').filter_map(one).take(200).collect()
}

pub fn write_wishes(wishes: &[(String, bool)]) -> String {
    let one = |(name, on_bar): &(String, bool)| format!("{name}:{}", if *on_bar { "bar" } else { "arrow" });
    wishes.iter().map(one).collect::<Vec<_>>().join(",")
}

/// How much room the words beside a sign need. A bar at the side has none.
fn label_of(ui: &mut Ui, sign: &Sign, rail: Rail) -> f32 {
    if sign.label.is_empty() || rail.upright {
        return 0.0;
    }
    width_of(ui, &sign.label, &label_style(), 90.0) + 6.0
}

fn label_style() -> TextStyle {
    TextStyle::new(12.5).max_lines(1)
}

fn tip_style() -> TextStyle {
    TextStyle::new(12.5).max_lines(8)
}

impl Shell {
    /// Looks for signs if the person wants them, and lets a menu go that nobody sees any more.
    pub fn follow_tray(&mut self) {
        if self.login.is_none() && self.style.tray != self.tray.has_started {
            self.tray.has_started = self.style.tray;
            if self.style.tray {
                bus::start(self.worker.teller());
            } else {
                _ = self.tray.service.take().map(|service| service.stop());
                self.take_signs(Vec::new());
            }
        }
        if self.open != Some(View::Tray) && !self.tray.popup.is_over {
            self.tell_closed(0);
            self.tray.popup.is_over = true;
            if let Some(service) = &self.tray.service {
                service.follow_menu(None);
            }
        }
    }

    fn take_tray(&mut self, service: Arc<Service>) {
        // It can have been turned off meanwhile, or off and on again.
        if self.style.tray && self.tray.service.is_none() {
            self.tray.service = Some(service);
        } else {
            service.stop();
        }
    }

    /// The bus of the session has ended, and with it this service.
    fn lose_tray(&mut self, service: &Arc<Service>) {
        self.tray.service.take_if(|own| Arc::ptr_eq(own, service));
    }

    fn take_signs(&mut self, signs: Vec<(Place, Arc<Sign>)>) {
        if !self.style.tray && !signs.is_empty() {
            return;
        }
        self.tray.signs = signs;
        // A menu goes with its program.
        let is_there = |level: &Level| match level {
            Level::Signs { .. } => true,
            Level::Menu(menu) => self.tray.signs.iter().any(|(place, _)| place.owner == menu.place.owner),
        };
        if self.open == Some(View::Tray) && !self.tray.popup.levels.iter().all(is_there) {
            self.open = None;
        }
        self.tray.moved = true;
    }

    fn wanted(&self, sign: &Sign) -> Wanted {
        let key = key(&sign.id);
        self.style.tray_signs.iter().find(|(name, _)| *name == key).map(|(_, on_bar)| *on_bar)
    }

    /// The signs that a page of the settings offers, each program once: its place in the list, its name, and
    /// what is chosen.
    pub(super) fn signs_to_choose(&self) -> Vec<(usize, String, Wanted)> {
        let mut seen = Vec::new();
        let all = self.tray.signs.iter().enumerate().filter(|(_, (_, sign))| {
            let key = key(&sign.id);
            let is_new = !seen.contains(&key);
            seen.push(key);
            is_new
        });
        all.map(|(index, (_, sign))| (index, sign.name.clone(), self.wanted(sign))).collect()
    }

    pub(super) fn choose_sign(&mut self, index: usize, wanted: Wanted) {
        let Some((_, sign)) = self.tray.signs.get(index) else { return };
        let key = key(&sign.id);
        self.style.tray_signs.retain(|(name, _)| *name != key);
        self.style.tray_signs.extend(wanted.map(|on_bar| (key, on_bar)));
    }

    /// What of the signs stands on a bar of this width, of which so much is free.
    pub(super) fn divide_tray(&self, ui: &mut Ui, rail: Rail, free: f32) -> Shown {
        let needs = self.tray.signs.iter().map(|(_, sign)| {
            let label = label_of(ui, sign, rail);
            (SIGN + label, self.wanted(sign), sign.status == Status::NeedsAttention)
        });
        let needs: Vec<_> = needs.collect();
        divide(&needs, if rail.long() < 1200.0 { 3 } else { 5 }, (free - FOR_PROGRAMS).max(ARROW) - BESIDE)
    }

    /// The signs, from the arrow on, which stands so far along the bar.
    pub(super) fn show_tray(&mut self, ui: &mut Ui, rail: Rail, mut left: f32, shown: &Shown) {
        let area = rail.area;
        let mut pointed = None;
        let mut places = Vec::new();
        if shown.has_arrow {
            let arrow = self.on_rail(rail, left, ARROW);
            let middle = self.middle_on_bar(area, arrow);
            let is_open = self.open == Some(View::Tray)
                && matches!(self.tray.popup.levels.first(), Some(Level::Signs { .. }));
            let r = spot(ui, "tray", arrow, is_open);
            let name = self.say(Word::Tray);
            ui.describe(|| AccessNode::new(r.id, Role::Button, r.rect, name).expanded(is_open));
            let sign = match self.bars.now {
                Edge::Bottom => icons::CHEVRON_UP,
                Edge::Top => icons::CHEVRON_DOWN,
                Edge::Left => icons::CHEVRON_RIGHT,
                Edge::Right => icons::CHEVRON_LEFT,
            };
            let color = ui.surface.text();
            ui.painter().icon(arrow.center(), 16.0, sign, color);
            if r.clicked {
                self.show_signs(false, middle);
            }
            if r.hovered && !r.held {
                pointed = Some((self.say(Word::Tray).to_string(), middle));
            }
            left += ARROW;
        }
        for index in &shown.on_bar {
            let Some((known, sign)) = self.tray.signs.get(*index).cloned() else { continue };
            let label = label_of(ui, &sign, rail);
            let spot_place = self.on_rail(rail, left, SIGN + label);
            left += SIGN + label;
            let middle = self.middle_on_bar(area, spot_place);
            let r = spot(ui, ("sign", &known.owner, &known.path), spot_place, self.shows_menu_of(&known));
            ui.describe(|| AccessNode::new(r.id, Role::Button, r.rect, said(&sign)));
            let wide = spot_place.width() - label;
            let drawn =
                self.turn(spot_place, rect(spot_place.min.x, spot_place.min.y, wide, spot_place.height()));
            let drawn = lively(ui, &r, Rect::from_center_size(drawn.center(), Vec2::splat(DRAWN)));
            show_sign(ui, drawn, &sign);
            if label > 0.0 {
                let text = rect(spot_place.min.x + SIGN - 2.0, spot_place.min.y, label, spot_place.height());
                let color = ui.surface.text();
                self.write(ui, self.turn(spot_place, text), &sign.label, label_style(), color);
            }
            if r.clicked {
                self.use_sign(&known, &sign, middle);
            }
            if r.secondary_clicked {
                self.open_menu(&known, &sign, middle, 0, false);
            }
            if r.hovered && !r.held {
                pointed = Some((if sign.tip.is_empty() { &sign.name } else { &sign.tip }.clone(), middle));
            }
            places.push((spot_place, known));
        }
        self.tray.places.insert(self.bar_here(), places);
        if !self.tray.is_small {
            sweep(ui);
        }
        self.point_at_sign(ui, pointed);
    }

    /// What a picture of the bars in the settings must not change.
    pub(super) fn begin_small_tray(&mut self) -> SmallTray {
        self.tray.is_small = true;
        SmallTray(std::mem::take(&mut self.tray.places))
    }

    pub(super) fn end_small_tray(&mut self, ui: &mut Ui, SmallTray(places): SmallTray) {
        (self.tray.is_small, self.tray.places) = (false, places);
        sweep(ui);
    }

    /// Where on the edge of the screen a sign is, for a program that opens something beside it.
    fn edge_at(&self, middle: f32) -> (i32, i32) {
        let zoom = if self.zoom > 0.0 { self.zoom } else { 1.0 };
        let [width, height, middle] =
            [self.screen.0 as f32, self.screen.1 as f32, middle].map(|way| (way * zoom) as i32);
        match self.bars.now {
            Edge::Bottom => (middle, height),
            Edge::Top => (middle, 0),
            Edge::Left => (0, middle),
            Edge::Right => (width, middle),
        }
    }

    pub(super) fn has_sign_at(&self, at: Vec2) -> bool {
        self.sign_at(at).is_some()
    }

    fn sign_at(&self, at: Vec2) -> Option<(Place, Arc<Sign>)> {
        let here = self.tray.places.get(&self.bar_here())?;
        let (_, place) = here.iter().find(|(spot, _)| spot.contains(at))?;
        self.tray.signs.iter().find(|(known, _)| known == place).cloned()
    }

    /// The wheel over a sign. Returns whether there is one.
    pub(super) fn turn_sign(&mut self, at: Vec2, distance: f32) -> bool {
        const STEP: f32 = 15.0;
        let Some((place, sign)) = self.sign_at(at) else { return false };
        if self.turned_by * distance < 0.0 {
            self.turned_by = 0.0;
        }
        self.turned_by += distance;
        let steps = (self.turned_by / STEP).trunc();
        if steps != 0.0 {
            self.turned_by -= steps * STEP;
            let steps = steps.clamp(-20.0, 20.0) as i32;
            // KDE sends what a mouse sends, and up is more. The library of Ubuntu counts steps, down.
            let turned = if place.path.starts_with("/org/ayatana/") { -steps } else { steps * 120 };
            if let Some(service) = &self.tray.service {
                service.say(&place, &sign, "Scroll", |call| call.build(&(turned, "vertical")));
            }
        }
        true
    }

    /// The wheel was pressed on a sign. Returns whether there is one.
    pub(super) fn press_sign(&mut self, at: Vec2) -> bool {
        let Some((place, sign)) = self.sign_at(at) else { return false };
        if let Some(service) = &self.tray.service {
            if place.path.starts_with("/org/ayatana/") {
                service.say(&place, &sign, "XAyatanaSecondaryActivate", |call| call.build(&(0_u32,)));
            } else {
                let at = self.edge_at(self.along_bar(at));
                service.say(&place, &sign, "SecondaryActivate", |call| call.build(&at));
            }
        }
        true
    }

    /// A click: the program does what it wants, or shows its menu if it only has that.
    fn use_sign(&mut self, place: &Place, sign: &Arc<Sign>, middle: f32) {
        if sign.is_menu && sign.menu.is_some() {
            return self.open_menu(place, sign, middle, 0, false);
        }
        self.open = None;
        let (known, asked) = (place.clone(), sign.clone());
        self.with_front(
            place,
            sign,
            Box::new(move |shell, word| shell.activate(&known, &asked, middle, word)),
        );
    }

    /// Does something after which the program may want to come to the front.
    fn with_front(&mut self, place: &Place, sign: &Arc<Sign>, call: Call) {
        self.tray.calls.push((place.clone(), sign.clone(), call));
    }

    /// Whether somebody has to ask the compositor for the word.
    pub fn wants_front(&mut self) -> bool {
        let is_new = self.tray.asked.is_none_or(|asked| asked.elapsed() > PATIENCE);
        if self.tray.calls.is_empty() || !is_new {
            return false;
        }
        // What was clicked before an answer that never came is not what the person wants now.
        let old = self.tray.calls.len() - 1;
        self.tray.calls.drain(..old);
        self.tray.asked = Some(Instant::now());
        true
    }

    /// The word is there, or empty if the compositor has none.
    pub fn take_front(&mut self, word: &str) {
        self.tray.asked = None;
        for (place, sign, call) in std::mem::take(&mut self.tray.calls) {
            let token = Service::front(&place, &sign, word);
            call(self, token);
        }
    }

    fn activate(&mut self, place: &Place, sign: &Arc<Sign>, middle: f32, word: Option<Message>) {
        let Some(service) = self.tray.service.clone() else { return };
        let at = self.edge_at(middle);
        let (known, asked) = (place.clone(), sign.clone());
        let (place, sign) = (place.clone(), sign.clone());
        self.worker.ask(
            &format!("sign {}{}", place.owner, place.path),
            move || service.activate(&known, &asked, at, word),
            move |shell, is_done| {
                if !is_done && shell.open.is_none() {
                    shell.open_menu(&place, &sign, middle, 0, false);
                }
            },
        );
    }

    /// The bar tells on which sign the pointer is, and what that says.
    fn point_at_sign(&mut self, ui: &mut Ui, pointed: Option<(String, f32)>) {
        let Some((text, middle)) = pointed.filter(|(text, _)| self.open.is_none() && !text.is_empty()) else {
            if self.open.is_some() || self.tray.tip.as_ref().is_some_and(|tip| tip.bar == self.bar_here()) {
                self.tray.tip = None;
            }
            return;
        };
        let bar = self.bar_here();
        let known = self.tray.tip.as_ref().filter(|tip| tip.bar == bar);
        // Beside one that is shown there is no wait.
        let shown = known.is_some_and(|tip| tip.shown);
        if known.is_none_or(|tip| tip.text != text || tip.middle != middle) {
            let size = ui.ctx.text.layout(&with_its_number(&text), &tip_style(), None).size;
            let size = if size.x > TIP {
                ui.ctx.text.layout(&with_its_number(&text), &tip_style(), Some(TIP)).size
            } else {
                size
            };
            let size = vec2(size.x.min(TIP).ceil() + 24.0, size.y.ceil() + 14.0);
            let since = Instant::now();
            self.tray.elsewhere |= known.is_none() && self.tray.tip.is_some();
            self.tray.tip = Some(Tip { text, bar, middle, size, since, shown });
            self.tray.moved = true;
        }
        let Some(tip) = &mut self.tray.tip else { return };
        match REST.checked_sub(tip.since.elapsed()) {
            Some(rest) if !tip.shown && !rest.is_zero() => ui.ctx.request_repaint_after(rest),
            _ => tip.shown = true,
        }
    }

    pub fn has_tip(&self) -> bool {
        self.tray.tip.as_ref().is_some_and(|tip| tip.shown)
    }

    /// The edge of its bar, and where its sign is along that.
    pub(super) fn tip_at(&self) -> Option<(Edge, f32)> {
        self.tray.tip.as_ref().map(|tip| (tip.bar.1, tip.middle))
    }

    pub(super) fn tip_size(&self) -> (f32, f32) {
        self.tray.tip.as_ref().map_or((100.0, 30.0), |tip| (tip.size.x, tip.size.y))
    }

    pub(super) fn show_tip(&mut self, ui: &mut Ui) {
        // While it goes, it still says the last one.
        let last = Id::new("last");
        if let Some(tip) = self.tray.tip.as_ref().filter(|tip| tip.shown) {
            ui.ctx.set(last, tip.text.clone());
        }
        let text = ui.ctx.get::<String>(last);
        let color = ui.surface.text();
        let area = ui.area();
        self.write(ui, area, &text, tip_style(), color);
    }

    /// A screen is gone, and with it what stood on its bar.
    pub(super) fn forget_signs(&mut self, screen: u32) {
        self.tray.places.retain(|(known, _), _| *known != screen);
        self.tray.tip.take_if(|tip| tip.bar.0 == screen);
    }

    /// The picture of a sign, for a page of the settings.
    pub(super) fn show_sign_of(&self, ui: &mut Ui, place: Rect, index: usize) {
        if let Some((_, sign)) = self.tray.signs.get(index) {
            show_sign(ui, place, sign);
        }
    }
}

/// What a screen reader says of a sign: its name, what it shows beside its picture, and its tip.
fn said(sign: &Sign) -> String {
    let mut all = vec![sign.name.as_str()];
    let more = [sign.label.as_str()].into_iter().chain(sign.tip.lines());
    for part in more.filter(|part| !part.is_empty()) {
        if !all.contains(&part) {
            all.push(part);
        }
    }
    all.join(", ")
}

/// A sign in this place: its picture, or letters of its name, with the small one in its corner.
fn show_sign(ui: &mut Ui, place: Rect, sign: &Sign) {
    match &sign.icon {
        Some(icon) => show_image(ui, place, icon),
        None => {
            let letters: String = sign.name.chars().filter(|c| c.is_alphanumeric()).take(2).collect();
            let ground = ui.surface.strong_fill();
            show_letters(ui, place, &letters.to_uppercase(), ground);
        }
    }
    let small = Rect::from_min_max(place.center() + vec2(1.0, 1.0), place.max + vec2(1.0, 1.0));
    if let Some(overlay) = &sign.overlay {
        show_image(ui, small, overlay);
    } else if sign.status == Status::NeedsAttention {
        let dot = Rect::from_center_size(vec2(place.max.x - 1.0, place.min.y + 1.0), Vec2::splat(7.0));
        let color = ui.ctx.theme.danger;
        ui.painter().fill(dot, Corners::Capsule, color);
    }
}

/// The pictures that this view holds: the number of each and its color, and whether it was drawn now.
type Held = Vec<((u64, [u8; 3]), ImageId, bool)>;

fn held() -> Id {
    Id::new("pictures of signs")
}

/// A picture as large as it can be in a place. One that is only a shape has the color of the text.
fn show_image(ui: &mut Ui, place: Rect, image: &Image) {
    // While the ground turns dark it does not get a new picture for every step.
    let mut ground = ui.surface;
    ground.darkness = ground.darkness.round();
    let color = ground.text();
    let ink = [color.r, color.g, color.b].map(|part| (part * 255.0).round() as u8);
    let key = (image.number, if image.is_shape { ink } else { [0; 3] });
    let mut all = ui.ctx.get::<Held>(held());
    let (wide, high) = image.size;
    let id = match all.iter_mut().find(|(known, ..)| *known == key) {
        Some((_, id, is_used)) => {
            *is_used = true;
            *id
        }
        None => {
            let Some(id) = ui.ctx.add_image(wide, high, image.painted(ink)) else { return };
            all.push((key, id, true));
            id
        }
    };
    ui.ctx.set(held(), all);
    let size = vec2(wide as f32, high as f32);
    let scale = (place.width() / size.x).min(place.height() / size.y);
    ui.painter().image(Rect::from_center_size(place.center(), size * scale), 0.0, id);
}

/// Forgets the pictures that were not drawn now.
fn sweep(ui: &mut Ui) {
    let mut all = ui.ctx.get::<Held>(held());
    all.retain_mut(|(_, id, is_used)| {
        let was_used = std::mem::take(is_used);
        if !was_used {
            ui.ctx.remove_image(*id);
        }
        was_used
    });
    ui.ctx.set(held(), all);
}

#[cfg(test)]
mod tests {
    use super::popup::tests::{place, sign};
    use super::*;
    use alovira::context::Command;

    fn usual(count: usize) -> Vec<(f32, Wanted, bool)> {
        vec![(SIGN, None, false); count]
    }

    #[test]
    fn many_signs_go_behind_the_arrow() {
        assert_eq!(divide(&[], 3, 500.0), Shown::default());
        assert_eq!(divide(&usual(3), 3, 500.0).width, 3.0 * SIGN + BESIDE);
        // One more has the room that the arrow would need.
        let four = divide(&usual(4), 3, 500.0);
        assert_eq!((four.on_bar.len(), four.has_arrow), (4, false));
        let five = divide(&usual(5), 3, 500.0);
        assert_eq!((five.on_bar.clone(), five.has_arrow), (vec![0, 1, 2], true));
        assert_eq!(five.width, 3.0 * SIGN + ARROW + BESIDE);
    }

    #[test]
    fn a_person_chooses_what_stands_on_the_bar() {
        let mut signs = usual(6);
        (signs[5].1, signs[0].1) = (Some(true), Some(false));
        let shown = divide(&signs, 3, 500.0);
        assert_eq!((shown.on_bar, shown.has_arrow), (vec![1, 2, 3, 5], true));
        // What calls comes out, and then nothing is left for the arrow but the last one, which has its room.
        signs[0].2 = true;
        assert_eq!(divide(&signs, 3, 500.0).on_bar, [0, 1, 2, 3, 4, 5]);
        // Also a single one can be hidden.
        assert_eq!(divide(&[(SIGN, Some(false), false)], 3, 500.0).on_bar, [0_usize; 0]);
    }

    #[test]
    fn signs_never_need_more_than_there_is() {
        for count in 0..70 {
            for wanted in [None, Some(true)] {
                for room in [ARROW, 60.0, 100.0, 333.0, 700.0] {
                    let signs = vec![(SIGN + 7.0, wanted, count % 2 == 0); count];
                    let shown = divide(&signs, 5, room);
                    assert!(shown.width <= room + BESIDE, "{count} in {room}: {shown:?}");
                    assert_eq!(shown.has_arrow, shown.on_bar.len() < count);
                }
            }
        }
    }

    #[test]
    fn a_choice_is_kept_by_the_name_of_the_program() {
        let wishes = vec![("nm-applet".to_string(), false), ("แชท".to_string(), true)];
        assert_eq!(write_wishes(&wishes), "nm-applet:arrow,แชท:bar");
        assert_eq!(read_wishes(&write_wishes(&wishes)), wishes);
        assert!(read_wishes(",a,:bar,b:else,c d:bar,=:arrow").is_empty());
        for odd in ["a:b,c=d\ne", "", "\u{202E}x"] {
            let key = key(odd);
            assert_eq!(read_wishes(&format!("{key}:bar")), [(key, true)]);
        }
    }

    #[test]
    fn a_sign_says_everything_once() {
        let sign = Sign { label: "42%".into(), tip: "Chat\n3 new messages".into(), ..sign("Chat") };
        assert_eq!(said(&sign), "Chat, 42%, 3 new messages");
    }

    #[test]
    fn pictures_that_are_not_shown_leave_the_memory() {
        let image = icon::tests::picture((20, 20), |x, _| [255, 255, 255, if x < 8 { 255 } else { 0 }]);
        let mut shell =
            Shell { screen: (1280, 720), language: Language::new(0), still: true, ..Default::default() };
        let with_icon = Sign { icon: image.map(Arc::new), ..sign("Chat") };
        shell.tray.signs = vec![(place("/A"), Arc::new(with_icon))];
        let (mut ctx, mut time) = (Context::default(), 0.0);
        // The bar turns dark within a second.
        let mut removed = |shell: &mut Shell| {
            ctx.theme = theme(shell);
            let one = |_| {
                time += 0.05;
                let size = alovira::context::Viewport::new(vec2(1280.0, 76.0), 1.0);
                let draw = |ctx: &mut Context| Ui::root(ctx, |ui| _ = shell.show(View::Bar, ui, false));
                let commands = ctx.run(size, time, Vec::new(), draw).commands;
                commands.iter().filter(|command| matches!(command, Command::RemoveImage(_))).count()
            };
            (0..20).map(one).sum::<usize>()
        };
        assert_eq!(removed(&mut shell), 0);
        // It is only a shape, and has another color in the dark.
        shell.dark = true;
        assert_eq!([removed(&mut shell), removed(&mut shell)], [1, 0]);
        shell.take_signs(Vec::new());
        assert_eq!(removed(&mut shell), 1);
    }
}
