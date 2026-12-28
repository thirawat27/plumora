//! The bar: the programs, what goes on, and the signs beside the clock.

use super::bars::Rail;
use super::rail::Row;
use super::*;

/// Where the battery stands at the end of the bar, behind the network and the sound.
const BATTERY: f32 = 68.0;

/// Between the last of these signs and the clock, with a line in the middle.
const BESIDE_CLOCK: f32 = 25.0;
/// The time and the date in one line, and what is between them.
const TIME_IN_LINE: TextStyle = TextStyle::new(17.0).weight(Weight::Bold).max_lines(1);
const DATE_IN_LINE: TextStyle = TextStyle::new(16.0).max_lines(1);
const BESIDE_DATE: f32 = 12.0;
/// The date below the time.
const DATE_BELOW: TextStyle = TextStyle::new(12.0).max_lines(1);

/// How often the battery is read, where there is one and no UPower.
const BATTERY_TIME: Duration = Duration::from_secs(5);

/// Behind a window that asks for attention.
pub(super) const ATTENTION: Color = Color::hex(0xFF8A2B);

/// While something moves, the bar is drawn many times in a second.
const LOOK_TIME: Duration = Duration::from_secs(1);

impl Shell {
    /// Whether what the computer says about itself is too old to be shown again.
    fn is_look_due(&mut self) -> bool {
        let is_due = self.looked.is_none_or(|looked| looked.elapsed() >= LOOK_TIME);
        if is_due {
            self.looked = Some(std::time::Instant::now());
        }
        is_due
    }

    /// How much the battery has, and whether it is charged, for whoever is not logged in yet.
    pub fn look_at_battery(&mut self) -> Option<(u32, bool)> {
        if self.is_look_due() {
            self.battery = battery();
        }
        self.battery
    }

    /// Reads the battery, and the network if nobody tells it. The battery can say that it is empty.
    fn look_at_computer(&mut self) {
        if !self.is_look_due() {
            return;
        }
        self.look_at_network();
        // UPower tells by itself when something changes.
        if self.asks_battery() {
            let before = std::mem::replace(&mut self.battery, battery());
            self.follow_battery(before, self.battery.is_some() && crate::power::is_draining());
        }
    }

    /// What is on the bar: programs that are always there, each with its windows, then others.
    pub(super) fn shown(&self) -> Vec<(App, Option<Window>)> {
        let is_of = |window: &Window, app: &App| app.owns(&window.app);
        let mut shown = Vec::new();
        // One that asks for attention is shown wherever it is.
        let is_listed = |window: &&Window| !(self.style.bar_here && window.away) || window.wants;
        let pinned: Vec<&App> = self.known(&self.pins).collect();
        for app in &pinned {
            let before = shown.len();
            let windows = self.windows_here().filter(is_listed).filter(|window| is_of(window, app));
            shown.extend(windows.map(|window| ((*app).clone(), Some(window.clone()))));
            if shown.len() == before {
                shown.push(((*app).clone(), None));
            }
        }
        let others = self.windows_here().filter(is_listed);
        let mut others: Vec<&Window> =
            others.filter(|window| !pinned.iter().any(|app| is_of(window, app))).collect();
        others.sort_by_key(|window| self.rank_of(window.number));
        for window in others {
            shown.push((self.app_of(window), Some(window.clone())));
        }
        shown
    }

    pub(super) fn bar(&mut self, ui: &mut Ui) {
        self.look_at_computer();
        // A quarter of an hour at a time: nobody sees the step.
        self.sky = (!self.still).then(|| Now::read().minutes / 15 * 15);
        self.follow_time(Now::read().minutes);
        let (bar, area, open) = (self.bar_now(), ui.area(), self.open);
        self.show_parts(ui, &bar, Rail { area, upright: bar.edge.is_upright() });
        // Beside the programs and the signs, which have choices of their own.
        let clicked = ui.ctx.input.pointer.filter(|_| ui.ctx.input.secondary_clicked);
        if let Some(at) = clicked.filter(|at| area.expand(6.0).contains(*at) && !self.has_own_choices(*at)) {
            let middle = self.middle_on_bar(area, Rect::from_center_size(at, Vec2::ZERO));
            self.show_these(choices::Choices::Bar { middle });
        }
        if self.open != open {
            self.use_bar(bar.edge);
        }
        // The clock changes at the next full minute, and with it what the system tells; the battery
        // is read more often, because its charger can come and go.
        let rest = if self.style.seconds { Now::rest_of_second() } else { Now::read().rest() };
        let rest = self.follow_timer().map_or(rest, |left| rest.min(left));
        let reads = self.battery.is_some() && self.asks_battery();
        ui.ctx.request_repaint_after(if reads { rest.min(BATTERY_TIME) } else { rest });
    }

    /// The programs that have room, with their names if all of these have it too. At least one is always there.
    pub(super) fn programs_for(&self, ui: &mut Ui, free: f32, upright: bool) -> Row {
        let is_used =
            |(_, window): &(App, Option<Window>)| window.as_ref().is_some_and(|window| window.active);
        let mut shown = self.shown();
        let most = (free / 48.0).max(1.0) as usize;
        // A bar at the side holds few: the window that is used stays among them.
        if upright && let Some(used) = shown.iter().skip(most).position(is_used) {
            shown.swap(most - 1, most + used);
        }
        shown.truncate(most);
        let style = bar_text();
        let mut names: Vec<f32> = shown
            .iter()
            .map(|(app, window)| {
                let Some(window) = window else { return 0.0 };
                width_of(ui, name_of(window, app), &style, 150.0) + 14.0
            })
            .collect();
        let icons = 48.0 * shown.len() as f32;
        if upright || !self.style.bar_names || names.iter().sum::<f32>() + icons > free {
            names.fill(0.0);
        }
        let width = icons + names.iter().sum::<f32>();
        Row { shown, names, width }
    }

    pub(super) fn show_programs(&mut self, ui: &mut Ui, rail: Rail, mut left: f32, row: &Row) {
        let mut pointed = None;
        let mut places = Vec::new();
        let order = self.order_of(ui, rail, left, row);
        for (app, window, name) in order.row.iter().map(|index| {
            let (app, window) = &row.shown[*index];
            (app, window, row.names[*index])
        }) {
            let id = ui.name(("app", &app.id, window.as_ref().map(|window| window.number)));
            // What is there makes room when a window comes or goes.
            let start = if self.still { left } else { ui.ctx.animate(id.with("left"), left, Motion::SMOOTH) };
            let place = self.on_rail(rail, start, BUTTON + name);
            left += 48.0 + name;
            places.push((place, app.clone()));
            // The place of what is dragged, which itself is below the pointer.
            let light = if self.is_away(&order, app, window.as_ref()) { 0.35 } else { 1.0 };
            let one = ui.faded(light, |ui| self.bar_app(ui, id, place, app, window.as_ref(), name));
            pointed = one.or(pointed);
        }
        self.finish_order(ui, rail, row, order);
        self.places.insert(self.bar_here(), places);
        self.point_at(ui, pointed);
    }

    pub(super) fn show_start_button(&mut self, ui: &mut Ui, start: Rect) {
        let r = spot(ui, "start", start, self.is_open_here(View::Start));
        self.tell_view(ui, &r, View::Start);
        if let Some(logo) = picture(ui, &self.logo_file(64)) {
            self.phoenix(ui, &r, start.center(), logo);
        }
        if r.clicked {
            self.toggle(View::Start);
        }
    }

    pub(super) fn show_overview_button(&mut self, ui: &mut Ui, all: Rect) {
        let r = spot(ui, "overview", all, self.is_open_here(View::Overview));
        self.tell_view(ui, &r, View::Overview);
        let place = lively(ui, &r, Rect::from_center_size(all.center(), Vec2::splat(30.0)));
        show_drawing(ui, place, "overview");
        // Which workspace this screen shows, where that can differ from the others.
        if self.is_apart()
            && let Some(space) = self.spaces_here().find(|space| space.active)
        {
            let accent = ui.ctx.theme.accent;
            let mark = Rect::from_center_size(all.center() + vec2(11.0, 9.0), vec2(16.0, 16.0));
            ui.painter().fill(mark, Corners::Capsule, accent);
            let style = TextStyle::new(10.5).weight(Weight::Bold).max_lines(1);
            write(ui, mark, &space.number.to_string(), style, accent.contrasting(), 0.5);
        }
        if r.clicked {
            self.toggle(View::Overview);
        }
    }

    /// A program or one of its windows, with a name as wide as `name`. Returns the window whose picture
    /// belongs above the bar, and its place there.
    fn bar_app(
        &mut self,
        ui: &mut Ui,
        id: Id,
        place: Rect,
        app: &App,
        window: Option<&Window>,
        name: f32,
    ) -> Option<(u32, f32)> {
        let active = window.is_some_and(|window| window.active);
        let wants = window.is_some_and(|window| window.wants);
        let asking = ui.ctx.animate(id.with("wants"), if wants { 1.0 } else { 0.0 }, Motion::SMOOTH);
        ui.painter().fill(place, 12.0, ATTENTION.fade(0.24 * asking));
        let r = spot(ui, id, place, active);
        self.tell_app(ui, &r, app, window);
        let inner = rect(place.min.x + 7.0, place.min.y + 7.0, 30.0, 30.0);
        let inner = lively(ui, &r, self.turn(place, inner));
        let (up, solid) = self.jump(ui, id, app, window.is_some());
        let there = presence(ui, id.with("there"), true, self.still);
        let inner =
            Rect::from_center_size(inner.center() - vec2(0.0, up), inner.size() * (0.5 + 0.5 * there));
        ui.faded(there.clamp(0.0, 1.0) * solid, |ui| show_icon(ui, inner, app));
        self.show_badge(ui, inner, app, window);
        let middle = self.middle_on_bar(ui.area(), place);
        if let Some(window) = window {
            if name > 0.0 {
                let text = rect(place.min.x + BUTTON, place.min.y, name - 10.0, BUTTON - 2.0);
                let color = ui.surface.text();
                self.write(ui, self.turn(place, text), name_of(window, app), bar_text(), color);
            }
            let width = if active || wants { 18.0 } else { 5.0 };
            let width = ui.ctx.animate(r.id.with("mark"), width, Motion::SMOOTH);
            let center = vec2(place.center().x, place.max.y - 2.5);
            let mark = Rect::from_center_size(center, vec2(width, 3.5));
            let color = match (active, wants) {
                (true, _) => ui.ctx.theme.accent,
                (_, true) => ATTENTION,
                _ => ui.surface.secondary(),
            };
            ui.painter().fill(mark, Corners::Capsule, color);
        }
        if r.focused && ui.ctx.input.modifiers.ctrl {
            self.step_by_key(ui, app, window.map(|window| window.number));
        }
        if let Some(at) = r.pointer.filter(|_| r.pressed) {
            self.take_up(app, window, at);
        }
        if r.clicked && !self.was_carried() {
            self.open = None;
            match window {
                Some(window) if active => self.wishes.push(Wish::Minimize(window.number)),
                Some(window) => self.wishes.push(Wish::Activate(window.number)),
                None => self.begin(app),
            }
        }
        if r.secondary_clicked && !self.was_carried() {
            // A finger that has rested drags nothing any more.
            self.bars.carried = None;
            self.offer(app, window, middle);
        }
        window.filter(|_| r.hovered && !r.held && !self.was_carried()).map(|window| (window.number, middle))
    }

    /// A button that opens a view, and whether that is open.
    fn tell_view(&self, ui: &mut Ui, r: &Response, view: View) {
        told::tell(ui, (r.id, r.rect), Role::Button, &self.name_of_view(view), |node| {
            node.expanded(self.is_open_here(view))
        });
    }

    /// A program or a window on the bar, with its state.
    fn tell_app(&self, ui: &mut Ui, r: &Response, app: &App, window: Option<&Window>) {
        let name = window.map_or(app.name.as_str(), |window| name_of(window, app));
        // Several windows can have the same title, and a title does not always say whose it is.
        let mut name =
            if name.contains(&app.name) { name.to_string() } else { format!("{name}, {}", app.name) };
        if window.is_some_and(|window| window.hidden) {
            name = format!("{name}, {}", self.say(Word::IsPutAway));
        }
        told::tell(ui, (r.id, r.rect), Role::Button, &name, |node| match window {
            Some(window) => node.selected(window.active),
            None => node,
        });
    }

    /// What the signs at the end of the bar mean, and the time.
    pub(super) fn tell_status(&self, ui: &mut Ui, r: &Response, (time, date): &(String, String)) {
        if !ui.ctx.accessibility() {
            return;
        }
        let sound = if self.muted { self.say(Word::Off).to_string() } else { percent(self.volume) };
        let mut all = vec![time.clone(), date.clone()];
        all.push(format!("{}: {}", self.say(Word::Network), self.network_state()));
        all.push(format!("{}: {sound}", self.say(Word::Volume)));
        if let Some((level, _)) = self.battery {
            all.push(format!("{}: {level}%", self.say(Word::Battery)));
        }
        all.retain(|text| !text.is_empty());
        told::tell(ui, (r.id, r.rect), Role::Button, &all.join(", "), |node| {
            node.expanded(self.is_open_here(View::Quick))
        });
    }

    /// The time and the date on a bar of this width. A small screen needs the room for programs.
    pub(super) fn bar_clock(&self, width: f32) -> (String, String) {
        let (now, style) = (Now::read(), &self.style);
        let time =
            if style.seconds { now.time_with_seconds(style.half_days) } else { now.time(style.half_days) };
        let is_small = (width < 1200.0 || self.is_one_line()) && style.bar_form == dates::FULL;
        let form = if is_small { dates::SHORT } else { &style.bar_form };
        let has_room = if self.is_one_line() { width >= 1000.0 } else { !self.is_bar_small() };
        let date = if style.bar_date && has_room { now.date(form, &self.language) } else { String::new() };
        (time, date)
    }

    /// Whether the bar is so small that nobody could read its second line.
    pub(super) fn is_bar_small(&self) -> bool {
        self.bar_now().zoom() < 0.9
    }

    /// A small bar above or below has one line, with letters and signs that are larger beside its height, so
    /// that they can be read all the same.
    pub(super) fn is_one_line(&self) -> bool {
        self.is_bar_small() && !self.bar_now().edge.is_upright()
    }

    pub(super) fn shows_percent(&self) -> bool {
        self.style.bar_percent && (self.is_one_line() || !self.is_bar_small())
    }

    /// Where the percentage begins behind the start of the battery.
    fn before_percent(&self) -> f32 {
        if self.is_one_line() { 35.0 } else { 30.0 }
    }

    fn percent_style(&self) -> TextStyle {
        TextStyle::new(if self.is_one_line() { 15.0 } else { 12.5 }).max_lines(1)
    }

    /// How wide the time and the date are, below each other or in one line.
    pub(super) fn width_of_clock(&self, ui: &mut Ui, (time, date): &(String, String)) -> f32 {
        if !self.is_one_line() {
            return width_of(ui, time, &bar_time_style(), 400.0).max(width_of(ui, date, &DATE_BELOW, 400.0));
        }
        let gap = if date.is_empty() { 0.0 } else { BESIDE_DATE };
        width_of(ui, time, &TIME_IN_LINE, 400.0) + gap + width_of(ui, date, &DATE_IN_LINE, 400.0)
    }

    /// How much more room the network and the sound take with what stands beside them.
    fn after_signs(&self, ui: &mut Ui) -> [f32; 2] {
        self.beside_signs().map(|text| {
            if text.is_empty() { 0.0 } else { width_of(ui, &text, &self.percent_style(), 170.0) + 12.0 }
        })
    }

    /// Where the network, the sound and the battery end: the clock stands right beside them.
    pub(super) fn end_of_signs(&self, ui: &mut Ui) -> f32 {
        let more: f32 = self.after_signs(ui).iter().sum();
        more + match self.battery {
            None => BATTERY - 8.0,
            Some((level, _)) if self.shows_percent() => {
                BATTERY
                    + self.before_percent()
                    + width_of(ui, &format!("{level}%"), &self.percent_style(), 60.0)
            }
            Some(_) => BATTERY + 26.0,
        }
    }

    /// How much of the bar its end needs for these texts, which are the time and the date.
    pub(super) fn width_of_status(&self, ui: &mut Ui, texts: &(String, String)) -> f32 {
        self.end_of_signs(ui) + BESIDE_CLOCK + self.width_of_clock(ui, texts) + 12.0
    }

    /// The end of the bar: the network, the sound, the battery and the clock. Tells where the sound is.
    pub(super) fn show_status(&self, ui: &mut Ui, status: Rect, texts: &(String, String)) -> Rect {
        let sound = self.show_signs_of_bar(ui, status);
        let left = status.min.x + self.end_of_signs(ui) + BESIDE_CLOCK;
        let line = rect(left - BESIDE_CLOCK / 2.0, status.min.y + 9.0, 0.0, 26.0);
        let line = self.turn(status, line);
        let separator = ui.surface.separator();
        ui.painter().line(line.min, line.max, 1.0, separator);
        self.show_bar_clock(ui, status, left, texts);
        sound
    }

    /// The network, the sound and the battery.
    pub(super) fn show_signs_of_bar(&self, ui: &mut Ui, status: Rect) -> Rect {
        let color = ui.surface.text();
        let size = if self.is_one_line() { 21.0 } else { 18.0 };
        let (texts, after) = (self.beside_signs(), self.after_signs(ui));
        let side = if self.language.starts_right() { 1.0 } else { 0.0 };
        let mut sound = status;
        for index in 0..2 {
            let left = status.min.x + 12.0 + 28.0 * index as f32 + if index == 0 { 0.0 } else { after[0] };
            sound = self.turn(status, rect(left, status.min.y, 20.0, BUTTON));
            if after[index] > 0.0 {
                let place = rect(left + 25.0, status.min.y, after[index] - 11.0, BUTTON);
                write(ui, self.turn(status, place), &texts[index], self.percent_style(), color, side);
            }
            if index == 0 {
                self.show_network_sign(ui, sound.center(), size, color);
            } else {
                ui.painter().icon(sound.center(), size, self.volume_icon(), color);
            }
        }
        if let Some((level, charging)) = self.battery {
            let place = |left: f32, width: f32| {
                rect(status.min.x + BATTERY + after[0] + after[1] + left, status.min.y, width, BUTTON)
            };
            show_battery(ui, self.turn(status, place(0.0, 26.0)), level, charging);
            if self.shows_percent() {
                let place = self.turn(status, place(self.before_percent(), 60.0));
                write(ui, place, &format!("{level}%"), self.percent_style(), color, side);
            }
        }
        sound
    }

    /// The clock, from this place to the end.
    pub(super) fn show_bar_clock(
        &self,
        ui: &mut Ui,
        status: Rect,
        left: f32,
        (time, date): &(String, String),
    ) {
        let color = ui.surface.text();
        let right = |top: f32, height: f32| {
            let place =
                Rect::from_min_max(vec2(left, status.min.y + top), vec2(status.max.x - 12.0, status.min.y));
            rect(place.min.x, place.min.y, place.width(), height)
        };
        let side = if self.language.starts_right() { 0.0 } else { 1.0 };
        if self.is_one_line() {
            let quiet = ui.surface.secondary();
            let whole = right(0.0, BUTTON);
            write(ui, self.turn(status, whole), time, TIME_IN_LINE, color, side);
            let wide = width_of(ui, date, &DATE_IN_LINE, 400.0);
            let before = rect(whole.min.x, whole.min.y, wide, whole.height());
            return write(ui, self.turn(status, before), date, DATE_IN_LINE, quiet, 1.0 - side);
        }
        let place = if !date.is_empty() { right(4.0, 19.0) } else { right(0.0, BUTTON) };
        write(ui, self.turn(status, place), time, bar_time_style(), color, side);
        let quiet = ui.surface.secondary();
        if !date.is_empty() {
            write(ui, self.turn(status, right(22.0, 17.0)), date, TextStyle::new(12.0), quiet, side);
        }
    }

    pub(super) fn volume_icon(&self) -> Icon {
        Self::sound_sign(self.volume, self.muted, false)
    }
}

pub(super) fn percent(part: f32) -> String {
    format!("{:.0}%", part * 100.0)
}

/// The names of the windows on the bar.
fn bar_text() -> TextStyle {
    TextStyle::new(13.5).max_lines(1)
}

pub(super) fn bar_time_style() -> TextStyle {
    TextStyle::new(14.0).weight(Weight::Bold).max_lines(1)
}

/// A battery that is as full as the real one: green while it is charged, red when it is low.
pub fn show_battery(ui: &mut Ui, place: Rect, level: u32, charging: bool) {
    let line = ui.surface.text();
    let center = place.center();
    let case = Rect::from_center_size(center - vec2(1.5, 0.0), vec2(23.0, 13.0));
    ui.painter().stroke(case, 4.0, 1.4, line);
    ui.painter().fill(rect(case.max.x + 1.2, center.y - 2.5, 2.0, 5.0), 1.0, line);
    let inner = case.shrink(2.6);
    let color = match level {
        _ if charging => Color::hex(0x2FA866),
        0..20 => ui.ctx.theme.danger,
        _ => line,
    };
    // Even an almost empty battery shows that there is something left.
    let width = (inner.width() * level as f32 / 100.0).max(1.5);
    ui.painter().fill(rect(inner.min.x, inner.min.y, width, inner.height()), 1.8, color);
    if charging {
        ui.painter().icon(case.center(), 11.0, icons::BOLT, line);
    }
}

/// Some windows have no title but the name of their program, such as "foot".
pub(super) fn name_of<'a>(window: &'a Window, app: &'a App) -> &'a str {
    let has_title = !window.title.is_empty() && !window.title.eq_ignore_ascii_case(&window.app);
    if has_title { &window.title } else { &app.name }
}
