//! What stands on a bar, one part after the other, and the parts that are not in `bar`.

use super::bars::Rail;
use super::*;
use crate::bars::{Bar, Part, Parts};
use alovira::access::Role;

/// Between two parts.
const BETWEEN: f32 = 4.0;
/// The button of the start menu, a line between parts, and a free place.
const START: f32 = 48.0;
const LINE: f32 = 8.0;
const SPACE: f32 = 20.0;
/// A workspace.
const PLACE: f32 = 32.0;
/// The same on a bar with one line, and the edge of the rail that holds them.
const WIDE_PLACE: f32 = 46.0;
const INSIDE: f32 = 3.0;
/// A sign on a bar at the side, and the level of the battery below it.
const SIGN: f32 = 26.0;
const LEVEL: f32 = 13.0;
/// The lines of the clock there.
const TIME: f32 = 17.0;
const DATE: f32 = 15.0;
/// Above and below them.
const AROUND: f32 = 6.0;

/// Something that shows up on the bar only while it goes on: what it needs on a bar that is so long, or
/// nothing, and how it is drawn. A bar at the side gives it no more than a button.
type Doing = (fn(&Shell, f32) -> f32, fn(&mut Shell, &mut Ui, Rect));

/// Those that there are, in their order on the bar.
const DOINGS: [Doing; 7] = [
    (|shell, _| if shell.prints_something() { BUTTON } else { 0.0 }, Shell::show_print_sign),
    (
        |_, long| ai::width(ai::task().as_ref(), long) - BETWEEN,
        |shell, ui, place| shell.show_ai(ui, place, ai::task().as_ref()),
    ),
    (|shell, _| if shell.is_awake() { energy::WIDTH - BETWEEN } else { 0.0 }, Shell::show_cup),
    (|shell, _| if shell.stage.is_some() { stage::WIDTH - BETWEEN } else { 0.0 }, Shell::show_stage),
    (|shell, _| if shell.timer.is_some() { timer::WIDTH - BETWEEN } else { 0.0 }, Shell::show_timer),
    // Whoever has a touchscreen may have no other keyboard.
    (|shell, _| if shell.has_touch && shell.can_type { BUTTON } else { 0.0 }, Shell::show_board_button),
    (|shell, _| shell.width_of_watchers(), Shell::show_watchers),
];

fn name_style() -> TextStyle {
    TextStyle::new(15.0).weight(Weight::Bold).max_lines(1)
}

/// A workspace as a small screen on its stand, with its number. The one that is shown has the accent.
fn show_screen(ui: &mut Ui, center: Vec2, wide: f32, number: u32, on: f32) {
    let (text, accent) = (ui.surface.text(), ui.ctx.theme.accent);
    let quiet = ui.surface.secondary();
    let color = if on > 0.5 { accent } else { quiet };
    let part = wide / 32.0;
    let screen = Rect::from_center_size(center - vec2(0.0, 2.0 * part), vec2(wide, 21.0 * part));
    let foot = screen.max.y + 3.6 * part;
    ui.painter().line(vec2(center.x, screen.max.y), vec2(center.x, foot), 3.0 * part, color);
    let half = 5.5 * part;
    ui.painter().line(vec2(center.x - half, foot), vec2(center.x + half, foot), 1.8 * part, color);
    ui.painter().fill(screen, 5.0 * part, accent.fade(on));
    ui.painter().stroke(screen.shrink(0.8 * part), 4.4 * part, 1.6 * part, color);
    let ink = if on > 0.5 { accent.contrasting() } else { text };
    let style = TextStyle::new(14.5 * part).weight(Weight::Bold).max_lines(1);
    write(ui, screen, &number.to_string(), style, ink, 0.5);
}

fn word_style() -> TextStyle {
    TextStyle::new(14.5).max_lines(1)
}

/// What is drawn in one piece.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Piece {
    Part(Part),
    /// The signs with the clock right behind them, which are one button.
    Status,
    Doing(usize),
    /// What an extension shows, by its place among them.
    Extra(usize),
    /// Beside the workspaces the window in front, and beside the clock the next appointment of the day.
    Front,
    Plan,
}

/// The pieces of the three groups of a bar, with what each needs along it.
type Pieces = [Vec<(Piece, f32)>; 3];

/// Takes away what people miss least until the rest has room.
fn thin_out(pieces: &mut Pieces, room: f32) {
    use Part::*;
    const LEAST: [Part; 6] = [Space, Line, Desktop, Spaces, Overview, Signs];
    let needs = |pieces: &Pieces| pieces.iter().flatten().map(|(_, long)| long + BETWEEN).sum::<f32>();
    for piece in [Piece::Front, Piece::Plan] {
        if needs(pieces) > room {
            pieces.iter_mut().for_each(|group| group.retain(|(known, _)| *known != piece));
        }
    }
    for part in LEAST {
        while needs(pieces) > room {
            let is_it = |(piece, _): &(Piece, f32)| *piece == Piece::Part(part);
            let Some(group) = pieces.iter_mut().rev().find(|group| group.iter().any(is_it)) else { break };
            let place = group.iter().rposition(is_it).unwrap_or(0);
            group.remove(place);
        }
    }
}

/// Where the groups begin on a bar that is so long, from what they need.
fn starts(long: f32, needs: [f32; 3]) -> [f32; 3] {
    let end = if needs[2] > 0.0 { long - needs[2] + BETWEEN } else { long };
    let middle = ((long - needs[1]) / 2.0).min(end - 2.0 - needs[1]).max(needs[0]);
    [0.0, middle, end]
}

impl Shell {
    fn pieces(&self, ui: &mut Ui, parts: &Parts, rail: Rail, texts: &(String, String)) -> Pieces {
        let mut of_group = |group: &Vec<Part>| {
            let mut pieces = Vec::new();
            let mut parts = group.iter().peekable();
            while let Some(part) = parts.next() {
                let long = match part {
                    Part::Start => START,
                    Part::Overview | Part::Desktop => BUTTON,
                    Part::Line => LINE,
                    Part::Space => SPACE,
                    Part::Spaces if self.is_one_line() => {
                        let cells = self.names_of_spaces(ui);
                        let cells: f32 = cells.iter().map(|(_, wide)| wide).sum();
                        self.before_spaces(ui) + cells + 2.0 * INSIDE
                    }
                    Part::Spaces => PLACE * self.spaces_here().count() as f32,
                    Part::Signs if parts.next_if(|next| **next == Part::Clock).is_some() => {
                        let long =
                            if rail.upright { self.high_status() } else { self.width_of_status(ui, texts) };
                        pieces.push((Piece::Status, long));
                        pieces.extend(self.width_of_plan(ui).map(|long| (Piece::Plan, long)));
                        continue;
                    }
                    Part::Signs if rail.upright => self.high_signs(),
                    Part::Signs => self.end_of_signs(ui) + 12.0,
                    Part::Clock if rail.upright => self.high_clock(),
                    Part::Clock => self.width_of_clock(ui, texts) + 24.0,
                    Part::Doing => {
                        for (index, (needs, _)) in DOINGS.iter().enumerate() {
                            let long = needs(self, if rail.upright { 0.0 } else { rail.long() });
                            let long = if rail.upright { long.min(BUTTON) } else { long };
                            pieces.extend((long > 0.0).then_some((Piece::Doing(index), long)));
                        }
                        let extras = self.extras_on_bar(ui, rail.long(), rail.upright);
                        pieces.extend(extras.into_iter().map(|(index, long)| (Piece::Extra(index), long)));
                        continue;
                    }
                    // They share what is left.
                    Part::Programs | Part::Tray => 0.0,
                };
                pieces.push((Piece::Part(*part), long));
                pieces.extend(match part {
                    Part::Spaces => self.width_of_front(ui).map(|long| (Piece::Front, long)),
                    Part::Clock => self.width_of_plan(ui).map(|long| (Piece::Plan, long)),
                    _ => None,
                });
            }
            pieces
        };
        [0, 1, 2].map(|group| of_group(&parts.0[group]))
    }

    /// The parts of a bar in their places.
    pub(super) fn show_parts(&mut self, ui: &mut Ui, bar: &Bar, rail: Rail) {
        let long = rail.long();
        // The time stays visible on a narrow screen: first the names go, then the last programs.
        let texts = self.bar_clock(long);
        let mut pieces = self.pieces(ui, &bar.parts, rail, &texts);
        let (programs, tray) = (Piece::Part(Part::Programs), Piece::Part(Part::Tray));
        let has_programs = bar.parts.has(Part::Programs);
        thin_out(&mut pieces, long - if has_programs { BUTTON } else { 0.0 });
        let needs = |group: &Vec<(Piece, f32)>| -> f32 {
            let fixed = group.iter().filter(|(piece, _)| *piece != programs && *piece != tray);
            fixed.map(|(_, long)| long + BETWEEN).sum()
        };
        let used: f32 = pieces.iter().map(needs).sum();
        let mut free = long - used + if pieces[2].is_empty() { 0.0 } else { BETWEEN - 2.0 };
        let mut signs = tray::Shown::default();
        if bar.parts.has(Part::Tray) {
            signs = self.divide_tray(ui, rail, free + if has_programs { 0.0 } else { tray::FOR_PROGRAMS });
            free -= signs.width;
        }
        let row = if has_programs { self.programs_for(ui, free, rail.upright) } else { Row::default() };
        for group in &mut pieces {
            for (piece, long) in group.iter_mut() {
                if *piece == programs {
                    *long = row.width - BETWEEN;
                } else if *piece == tray {
                    *long = signs.width - BETWEEN;
                }
            }
            group.retain(|(_, long)| *long > 0.0);
        }
        let all = [0, 1, 2].map(|group| pieces[group].iter().map(|(_, long)| long + BETWEEN).sum());
        let (mut has_row, mut has_signs) = (false, false);
        self.extras.places.remove(&self.bar_here());
        for (group, mut start) in pieces.into_iter().zip(starts(long, all)) {
            for (piece, long) in group {
                match piece {
                    Piece::Part(Part::Programs) => {
                        has_row = true;
                        self.show_programs(ui, rail, start, &row);
                    }
                    Piece::Part(Part::Tray) => {
                        has_signs = true;
                        self.show_tray(ui, rail, start, &signs);
                    }
                    _ => {
                        let place = self.on_rail(rail, start, long);
                        self.draw_piece(ui, piece, rail, place, &texts);
                    }
                }
                start += long + BETWEEN;
            }
        }
        // What is no longer there leaves nothing behind.
        if !has_row {
            self.show_programs(ui, rail, 0.0, &Row::default());
        }
        if !has_signs {
            self.show_tray(ui, rail, 0.0, &tray::Shown::default());
        }
        extras::tidy_images(ui);
    }

    fn draw_piece(&mut self, ui: &mut Ui, piece: Piece, rail: Rail, place: Rect, texts: &(String, String)) {
        match piece {
            Piece::Doing(index) => (DOINGS[index].1)(self, ui, place),
            Piece::Extra(index) => self.show_extra_on_bar(ui, rail, place, index),
            Piece::Front => self.show_front(ui, place),
            Piece::Plan => self.show_plan_on_bar(ui, place),
            Piece::Status | Piece::Part(Part::Signs | Part::Clock) => {
                self.show_panel_button(ui, piece, rail, place, texts);
            }
            Piece::Part(Part::Start) => self.show_start_button(ui, place),
            Piece::Part(Part::Overview) => self.show_overview_button(ui, place),
            Piece::Part(Part::Spaces) => self.show_spaces(ui, rail, place),
            Piece::Part(Part::Desktop) => self.show_desktop_button(ui, place),
            Piece::Part(Part::Line) => {
                let color = ui.surface.separator();
                if rail.upright {
                    let middle = place.min.y + LINE / 2.0;
                    let ends = (vec2(place.min.x + 9.0, middle), vec2(place.max.x - 9.0, middle));
                    ui.painter().line(ends.0, ends.1, 1.0, color);
                } else {
                    // One point wide, so that it also stands in its middle when it is mirrored.
                    let line = rect(place.min.x + LINE / 2.0, place.min.y, 1.0, BUTTON);
                    let line = self.turn(place, line);
                    ui.painter().line(line.min + vec2(0.0, 9.0), line.min + vec2(0.0, 35.0), 1.0, color);
                }
            }
            Piece::Part(Part::Space | Part::Programs | Part::Tray | Part::Doing) => {}
        }
    }

    /// What opens the panel: the network, the sound and the battery, the clock, or both.
    fn show_panel_button(
        &mut self,
        ui: &mut Ui,
        piece: Piece,
        rail: Rail,
        place: Rect,
        texts: &(String, String),
    ) {
        let name = if piece == Piece::Part(Part::Clock) { "bar clock" } else { "quick" };
        let r = spot(ui, name, place, self.is_open_here(View::Quick));
        self.tell_status(ui, &r, texts);
        let sound = match piece {
            _ if rail.upright => self.show_upright(ui, piece, place),
            Piece::Status => Some(self.show_status(ui, place, texts)),
            Piece::Part(Part::Signs) => Some(self.show_signs_of_bar(ui, place)),
            _ => {
                self.show_bar_clock(ui, place, place.min.x + 12.0, texts);
                None
            }
        };
        if let Some(sound) = sound {
            self.bars.sounds.insert(self.bar_here(), sound.expand(4.0));
        }
        if r.clicked {
            self.toggle(View::Quick);
        }
    }

    fn high_signs(&self) -> f32 {
        let level = if self.shows_percent() { LEVEL } else { 0.0 };
        2.0 * AROUND + 2.0 * SIGN + if self.battery.is_some() { SIGN + level } else { 0.0 }
    }

    fn high_clock(&self) -> f32 {
        let (time, date) = self.upright_clock();
        2.0 * AROUND + TIME * time.len() as f32 + if date.is_empty() { 0.0 } else { DATE }
    }

    fn high_status(&self) -> f32 {
        self.high_signs() + self.high_clock()
    }

    /// The time in short lines, and the day.
    fn upright_clock(&self) -> (Vec<String>, String) {
        let (now, style) = (Now::read(), &self.style);
        let time = now.time(style.half_days);
        let mut lines: Vec<String> = time.split(' ').map(str::to_string).collect();
        if style.seconds {
            let time = now.time_with_seconds(false);
            lines.insert(1, time.rsplit(':').next().unwrap_or_default().to_string());
        }
        let form = if matches!(self.language.code(), "ja" | "ko" | "zh") { "M/d" } else { "d MMM" };
        (
            lines,
            if style.bar_date && !self.is_bar_small() {
                now.date(form, &self.language)
            } else {
                String::new()
            },
        )
    }

    /// The same parts on a bar at the side: one below the other. Tells where the sound is.
    fn show_upright(&self, ui: &mut Ui, piece: Piece, place: Rect) -> Option<Rect> {
        let color = ui.surface.text();
        let mut top = place.min.y + AROUND;
        let mut line = |height: f32| {
            top += height;
            rect(place.min.x, top - height, place.width(), height)
        };
        let mut sound = None;
        if piece != Piece::Part(Part::Clock) {
            self.show_network_sign(ui, line(SIGN).center(), 18.0, color);
            let of_sound = line(SIGN);
            ui.painter().icon(of_sound.center(), 18.0, self.volume_icon(), color);
            sound = Some(of_sound);
            if let Some((level, charging)) = self.battery {
                show_battery(ui, line(SIGN), level, charging);
                if self.shows_percent() {
                    let style = TextStyle::new(11.0).max_lines(1);
                    write(ui, line(LEVEL), &format!("{level}%"), style, color, 0.5);
                }
            }
        }
        if piece == Piece::Status {
            let (separator, middle) = (ui.surface.separator(), line(2.0 * AROUND).center().y);
            let ends = (vec2(place.min.x + 9.0, middle), vec2(place.max.x - 9.0, middle));
            ui.painter().line(ends.0, ends.1, 1.0, separator);
        }
        if piece != Piece::Part(Part::Signs) {
            let (time, date) = self.upright_clock();
            for (index, text) in time.iter().enumerate() {
                let style = if index == 0 { bar_time_style() } else { TextStyle::new(12.0).max_lines(1) };
                label(ui, line(TIME), text, style, color, 0.5);
            }
            let quiet = ui.surface.secondary();
            label(ui, line(DATE), &date, TextStyle::new(11.0).max_lines(1), quiet, 0.5);
        }
        sound
    }

    /// The names that the person has given to the workspaces, for a bar with one line, and how wide each is.
    fn names_of_spaces(&self, ui: &mut Ui) -> Vec<(String, f32)> {
        let known = self.style.space_names.clone();
        let name = |space: &Space| known.get((space.number as usize).wrapping_sub(1)).cloned();
        let names: Vec<String> = self.spaces_here().map(|space| name(space).unwrap_or_default()).collect();
        let wide = |ui: &mut Ui, name: &str| match name {
            "" => WIDE_PLACE,
            name => WIDE_PLACE + width_of(ui, name, &name_style(), 120.0) + 8.0,
        };
        names.into_iter().map(|name| (name.clone(), wide(ui, &name))).collect()
    }

    /// The room for the word that tells what the numbers are, where there is some.
    fn before_spaces(&self, ui: &mut Ui) -> f32 {
        if !self.tells_more() || self.spaces_here().next().is_none() {
            return 0.0;
        }
        width_of(ui, self.say(Word::SpacesPage), &word_style(), 160.0) + 20.0
    }

    /// The workspaces of this screen, each with its number.
    fn show_spaces(&mut self, ui: &mut Ui, rail: Rail, place: Rect) {
        let spaces: Vec<Space> = self.spaces_here().cloned().collect();
        let mut chosen = None;
        let in_line = self.is_one_line();
        // One rail holds them together, as in the overview.
        if in_line && !spaces.is_empty() {
            let ground = ui.surface.fill();
            let around = rect(place.min.x, place.center().y - 18.0, place.width(), 36.0);
            ui.painter().fill(around, 11.0, ground);
        }
        let names = if in_line { self.names_of_spaces(ui) } else { Vec::new() };
        let before = if in_line { self.before_spaces(ui) } else { 0.0 };
        if before > 0.0 {
            // Numbers alone do not tell what they count.
            let quiet = ui.surface.secondary();
            let text = rect(place.min.x + 13.0, place.min.y, before - 20.0, place.height());
            self.write(ui, self.turn(place, text), self.say(Word::SpacesPage), word_style(), quiet);
        }
        let mut left = place.min.x + INSIDE + before;
        for (index, space) in spaces.iter().enumerate() {
            let start = PLACE * index as f32;
            let whole = if rail.upright {
                rect(place.min.x, place.min.y + start, place.width(), PLACE)
            } else {
                self.turn(place, rect(place.min.x + start, place.min.y, PLACE, BUTTON))
            };
            let mut cell = Rect::from_center_size(whole.center(), Vec2::splat(PLACE - 3.0));
            if in_line {
                let (wide, high) = (names[index].1, 36.0 - 2.0 * INSIDE);
                cell = self.turn(place, rect(left, place.center().y - high / 2.0, wide, high));
                left += wide;
            }
            let r = spot(ui, ("bar space", space.number), cell, false);
            let accent = ui.ctx.theme.accent;
            let on = ui.ctx.animate(r.id.with("on"), if space.active { 1.0 } else { 0.0 }, Motion::SMOOTH);
            let on = on.clamp(0.0, 1.0);
            ui.painter().fill(cell, 8.0, accent.fade(0.16 * on));
            let name = names.get(index).map_or("", |(name, _)| name.as_str());
            let mut sign = cell;
            if !name.is_empty() {
                sign = self.turn(cell, rect(cell.min.x, cell.min.y, WIDE_PLACE, cell.height()));
                let text = rect(cell.min.x + WIDE_PLACE - 2.0, cell.min.y, cell.width(), cell.height());
                let text = Rect::from_min_max(text.min, vec2(cell.max.x - 8.0, cell.max.y));
                let color = ui.surface.text();
                self.write(ui, self.turn(cell, text), name, name_style(), color);
            }
            show_screen(ui, sign.center(), if in_line { 32.0 } else { 25.0 }, space.number, on);
            let names = &self.style.space_names;
            let name = names.get((space.number as usize).wrapping_sub(1)).filter(|name| !name.is_empty());
            let name =
                name.cloned().unwrap_or_else(|| format!("{} {}", self.say(Word::SpacesPage), space.number));
            told::tell(ui, (r.id, r.rect), Role::Button, &name, |node| node.selected(space.active));
            if r.clicked && !space.active {
                chosen = Some(Wish::Go(space.screen, space.number));
            }
        }
        self.wishes.extend(chosen);
    }

    /// Puts all windows away, or brings back those that it has put away.
    fn show_desktop_button(&mut self, ui: &mut Ui, place: Rect) {
        let r = spot(ui, "show desktop", place, false);
        let sign = lively(ui, &r, Rect::from_center_size(place.center(), Vec2::splat(28.0)));
        show_drawing(ui, sign, "folder-desktop");
        named(ui, &r, self.say(Word::ShowDesktop));
        if r.clicked {
            self.clear_desktop();
        }
    }

    pub(super) fn clear_desktop(&mut self) {
        self.open = None;
        let seen: Vec<u32> = self
            .windows_here()
            .filter(|window| !window.hidden && !window.away)
            .map(|window| window.number)
            .collect();
        if !seen.is_empty() {
            self.wishes.extend(seen.iter().copied().map(Wish::Minimize));
            self.bars.cleared = seen;
            return;
        }
        let cleared = std::mem::take(&mut self.bars.cleared);
        let is_hidden =
            |number: &u32| self.windows.iter().any(|window| window.number == *number && window.hidden);
        let back: Vec<Wish> = cleared.into_iter().filter(is_hidden).map(Wish::Activate).collect();
        self.wishes.extend(back);
    }

    fn show_board_button(&mut self, ui: &mut Ui, place: Rect) {
        let r = spot(ui, "board", place, self.board.is_some());
        told::tell(ui, (r.id, r.rect), Role::Button, self.say(Word::ScreenKeys), |node| {
            node.toggled(self.board.is_some())
        });
        let color = ui.surface.text();
        ui.painter().icon(place.center(), 19.0, icons::KEYBOARD, color);
        if r.clicked {
            self.toggle_board();
        }
    }

    /// Whether a program or a sign is at this point of the bar, which has choices of its own.
    pub(super) fn has_own_choices(&self, at: Vec2) -> bool {
        let of_programs = self.places.get(&self.bar_here());
        of_programs.is_some_and(|all| all.iter().any(|(place, _)| place.contains(at))) || self.has_sign_at(at)
    }
}

/// The programs on a bar: which of them have room, the widths of their names, and what they need together.
#[derive(Default)]
pub(super) struct Row {
    pub shown: Vec<(App, Option<Window>)>,
    pub names: Vec<f32>,
    pub width: f32,
}

#[cfg(test)]
mod tests {
    use super::super::tests::frame;
    use super::*;
    use crate::bars::Edge;
    use alovira::input::Event;

    fn on(edge: Edge, parts: &str) -> Shell {
        let style = Style { bar_above: edge as usize, bar_parts: Parts::read(parts), ..Style::default() };
        let space = |number| Space { number, active: number == 1, ..Default::default() };
        Shell {
            screen: (1280, 768),
            language: Language::new(0),
            spaces: vec![space(1), space(2)],
            style,
            ..Default::default()
        }
    }

    /// Draws the bar and clicks there.
    fn click(shell: &mut Shell, at: Vec2) {
        let mut ctx = Context::default();
        shell.bars.now = shell.style.bars()[0].edge;
        for events in
            [vec![], vec![Event::PointerMoved(at)], vec![Event::PointerDown], vec![Event::PointerUp]]
        {
            _ = frame(shell, &mut ctx, View::Bar, events);
        }
    }

    #[test]
    fn the_groups_stand_at_both_ends_and_in_the_middle() {
        assert_eq!(starts(1000.0, [112.0, 0.0, 204.0]), [0.0, 500.0, 800.0]);
        assert_eq!(starts(1000.0, [112.0, 200.0, 204.0]), [0.0, 400.0, 800.0]);
        // One that is long goes to the side where there is room, and never over the start.
        assert_eq!(starts(1000.0, [100.0, 600.0, 304.0])[1], 100.0);
        assert_eq!(starts(1000.0, [400.0, 300.0, 0.0]), [0.0, 400.0, 1000.0]);
        assert_eq!(starts(300.0, [200.0, 300.0, 204.0])[1], 200.0);
    }

    #[test]
    fn a_short_bar_keeps_what_counts_most() {
        let of = |parts: &[Part]| -> Vec<(Piece, f32)> {
            parts.iter().map(|part| (Piece::Part(*part), 40.0)).collect()
        };
        use Part::*;
        let all = || [of(&[Start, Overview, Line]), of(&[Spaces, Space]), of(&[Desktop, Clock])];
        let mut pieces = all();
        thin_out(&mut pieces, 1000.0);
        assert_eq!(pieces, all());
        thin_out(&mut pieces, 200.0);
        assert_eq!(pieces, [of(&[Start, Overview]), of(&[Spaces]), of(&[Clock])]);
        thin_out(&mut pieces, 0.0);
        assert_eq!(pieces, [of(&[Start]), of(&[]), of(&[Clock])]);
    }

    #[test]
    fn every_part_can_be_used_at_every_edge() {
        for edge in Edge::ALL {
            let mut shell = on(edge, "start,overview//clock");
            let long = |at: f32| if edge.is_upright() { vec2(38.0, at) } else { vec2(at, 38.0) };
            // The view is as long as in `frame`: 1280 points, or 76 at the side, where only the first part is.
            click(&mut shell, long(40.0));
            assert_eq!(shell.open, Some(View::Start), "{edge:?}");
        }
        let mut shell = on(Edge::Top, "workspaces,desktop//clock");
        click(&mut shell, vec2(18.0 + 28.0 + 14.0, 38.0));
        assert!(matches!(shell.wishes[..], [Wish::Go(0, 2)]));
        click(&mut shell, vec2(1240.0, 38.0));
        assert_eq!(shell.open, Some(View::Quick));
    }

    #[test]
    fn the_small_screens_of_a_bar_with_one_line_can_be_used() {
        for language in [Language::new(0), Language::new(2)] {
            let mirrored = language.starts_right();
            let mut shell = on(Edge::Top, "workspaces//clock");
            (shell.style.bar_size, shell.language) = (44, language);
            // Without room for more than its parts, the screens are at the start.
            shell.screen = (800, 600);
            assert!(shell.is_one_line() && !shell.tells_more());
            let second = 18.0 + INSIDE + 1.5 * WIDE_PLACE;
            click(&mut shell, vec2(if mirrored { 1280.0 - second } else { second }, 38.0));
            assert!(matches!(shell.wishes[..], [Wish::Go(0, 2)]), "{mirrored}");
            shell.screen = (1920, 1080);
            assert!(shell.tells_more());
            shell.style.bar_parts = Parts::read("workspaces,programs//clock");
            assert!(shell.is_one_line() && !shell.tells_more());
        }
    }

    #[test]
    fn the_used_window_stays_on_an_upright_bar() {
        let of = |used: u32| -> Vec<Window> {
            let window = |number| Window {
                number,
                app: format!("program {number}"),
                active: number == used,
                ..Default::default()
            };
            (1..=12).map(window).collect()
        };
        let mut ctx = Context::default();
        for used in [1, 4, 5, 12] {
            let mut shell = Shell { windows: of(used), ..on(Edge::Left, "programs") };
            ctx.theme = theme(&shell);
            let size = alovira::context::Viewport::new(vec2(76.0, 300.0), 1.0);
            let mut row = Row::default();
            _ = ctx.run(size, 0.0, Vec::new(), |ctx| {
                Ui::root(ctx, |ui| row = shell.programs_for(ui, 4.0 * 48.0, true));
            });
            let shown: Vec<u32> =
                row.shown.iter().filter_map(|(_, window)| Some(window.as_ref()?.number)).collect();
            assert_eq!((row.shown.len(), row.width), (4, 4.0 * 48.0));
            assert!(shown.contains(&used), "{used} is not in {shown:?}");
            // None has the focus: they stand as they came.
            shell.windows.iter_mut().for_each(|window| window.active = false);
        }
    }

    #[test]
    fn the_desktop_is_shown_and_hidden_again() {
        let window = |number, hidden| Window { number, hidden, ..Default::default() };
        let mut shell = Shell {
            windows: vec![window(1, false), window(2, true), window(3, false)],
            ..Default::default()
        };
        shell.clear_desktop();
        assert!(matches!(shell.wishes[..], [Wish::Minimize(1), Wish::Minimize(3)]));
        shell.wishes.clear();
        shell.windows.iter_mut().for_each(|window| window.hidden = true);
        // One is gone meanwhile, and the second was away before.
        shell.windows.remove(0);
        shell.clear_desktop();
        assert!(matches!(shell.wishes[..], [Wish::Activate(3)]));
        shell.wishes.clear();
        shell.clear_desktop();
        assert!(shell.wishes.is_empty());
    }

    #[test]
    fn a_click_on_the_free_bar_offers_to_arrange_it() {
        let mut shell = on(Edge::Bottom, "start//clock");
        let mut ctx = Context::default();
        for events in [vec![], vec![Event::PointerMoved(vec2(600.0, 38.0))], vec![Event::SecondaryClick]] {
            _ = frame(&mut shell, &mut ctx, View::Bar, events);
        }
        assert_eq!(shell.open, Some(View::Choices));
        assert!(matches!(shell.choices, Some(choices::Choices::Bar { .. })));
    }
}
