//! The page on which the bars are arranged: where they are, and what stands on them.

use super::*;
use crate::bars::{Bar, Edge, HIDINGS, LARGEST, Part, Parts, SMALLEST};
use alovira::access::{AccessNode, Role};

/// What the edges are called, in the order of `Edge::ALL`.
const EDGES: [Word; 4] = [Word::Below, Word::Above, Word::AtLeft, Word::AtRight];
/// The desktop in small, and how thick its edges are for the pointer and the finger.
pub(super) const SCREEN_ROW: f32 = small::DESKTOP + 24.0;
const THICK: f32 = 28.0;
/// A part on the page, and the line in which it stands.
const CHIP: f32 = 36.0;
const LINE: f32 = 44.0;
/// Above and below them all.
const AROUND: f32 = 8.0;
/// Where the parts begin, behind the name of their group.
const NAMES: f32 = 118.0;

/// What a row of this page changes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OfBar {
    Edge,
    Hiding,
    Size,
    /// Whether the chosen screen has bars of its own.
    Own,
    Remove,
    Usual,
}

/// What the page shows.
#[derive(Default)]
pub(super) struct Arranging {
    /// The screen whose own bars are shown. Without a name it is those of all.
    screen: String,
    edge: Edge,
    part: Option<(usize, usize)>,
}

/// How high the row with the parts of a bar is, where it is so wide.
pub(super) fn height_of_parts(parts: &Parts, width: f32) -> f32 {
    let lines: usize = parts.0.iter().map(|group| lines_of(group.len(), width)).sum();
    let missing = Part::ALL.into_iter().filter(|part| parts.can_have(*part)).count();
    2.0 * AROUND + LINE * (lines + 1 + missing.div_ceil(2)) as f32
}

/// The letters of the parts.
fn part_style() -> TextStyle {
    TextStyle::new(13.0).max_lines(1)
}

/// How many parts stand beside each other, and in how many lines they stand.
fn in_a_line(width: f32) -> usize {
    (((width - 10.0 - NAMES - 16.0) / (CHIP + 6.0)) as usize).max(1)
}

fn lines_of(count: usize, width: f32) -> usize {
    count.div_ceil(in_a_line(width)).max(1)
}

impl Shell {
    /// The names of the screens that can have bars.
    fn screens_with_bars(&self) -> Vec<String> {
        let there = self.outputs.iter().filter(|output| Some(output.number) != self.stage);
        there.map(|output| output.name.clone()).filter(|name| !name.is_empty()).collect()
    }

    /// The screen that is chosen, if it is there.
    fn arranged_screen(&self) -> Option<String> {
        let wanted = &self.settings.arranging.screen;
        self.screens_with_bars().into_iter().find(|name| name == wanted)
    }

    fn has_own_bars(&self, screen: &str) -> bool {
        self.style.own_bars.iter().any(|(name, _)| name == screen)
    }

    /// The bars that the page shows.
    fn arranged(&self) -> Vec<Bar> {
        let screen = self.arranged_screen();
        let own = screen.and_then(|screen| self.style.own_bars.iter().find(|(name, _)| *name == screen));
        own.map_or_else(|| self.style.bars(), |(_, bars)| bars.clone())
    }

    fn arrange_bars(&mut self, bars: Vec<Bar>) {
        let own = match self.arranged_screen() {
            Some(screen) => self.style.own_bars.iter_mut().find(|(name, _)| *name == screen),
            None => None,
        };
        match own {
            Some((_, own)) => *own = bars,
            None => self.style.set_bars(bars),
        }
        self.later(Act::BarParts);
    }

    /// The place of the bar that is chosen, or of the first one.
    fn arranged_bar(&self, bars: &[Bar]) -> usize {
        bars.iter().position(|bar| bar.edge == self.settings.arranging.edge).unwrap_or(0)
    }

    pub(super) fn bar_parts_page(&self, card: Add) {
        let screens = self.screens_with_bars();
        if screens.len() > 1 || self.style.bar_screens != 0 || !self.style.own_bars.is_empty() {
            let mut rows = self.rows([Act::BarScreens]);
            let chosen = self.arranged_screen();
            let mut of = vec![(self.name(Word::AllScreens), chosen.is_none())];
            of.extend(screens.into_iter().map(|name| (name.clone(), Some(name) == chosen)));
            rows.push(Row::Pick(Word::OwnBars, of, Act::OwnBars));
            if let Some(screen) = &chosen {
                rows.push(Row::Switch(Word::OwnBarsHere, self.has_own_bars(screen), Act::OfBar(OfBar::Own)));
            }
            card(rows, None);
            // It has those of all, which are changed there.
            if chosen.is_some_and(|screen| !self.has_own_bars(&screen)) {
                return;
            }
        }
        card(vec![Row::Bars], Some(Word::BarsNote));
        let bars = self.arranged();
        if let Some(bar) = bars.get(self.arranged_bar(&bars)) {
            let edges =
                Edge::ALL.into_iter().zip(EDGES).map(|(edge, word)| (self.name(word), edge == bar.edge));
            let mut hides = Vec::new();
            for (index, (_, label)) in HIDINGS.iter().enumerate() {
                hides.push((self.name_of_label(label), index == bar.hides));
            }
            let size = (bar.size - SMALLEST) as f32 / (LARGEST - SMALLEST) as f32;
            let mut rows = vec![
                Row::Pick(Word::BarPlace, edges.collect(), Act::OfBar(OfBar::Edge)),
                Row::Pick(Word::BarHides, hides, Act::OfBar(OfBar::Hiding)),
                Row::Slide(Word::BarSize, size, format!("{} px", bar.size), Act::OfBar(OfBar::Size)),
            ];
            if bars.len() > 1 || self.arranged_screen().is_some() {
                rows.push(Row::Button(icons::TRASH, Word::RemoveBar, Act::OfBar(OfBar::Remove)));
            }
            card(rows, None);
            card(vec![Row::BarParts(bar.parts.clone())], Some(Word::ArrangeBarNote));
        }
        card(vec![Row::Button(icons::UNDO, Word::UsualBar, Act::OfBar(OfBar::Usual))], None);
    }

    pub(super) fn act_on_bars(&mut self, act: Act, index: usize) -> bool {
        let screens = self.screens_with_bars();
        let mut bars = self.arranged();
        let place = self.arranged_bar(&bars);
        match act {
            Act::OwnBars => {
                let name = index.checked_sub(1).and_then(|index| screens.get(index));
                self.settings.arranging =
                    Arranging { screen: name.cloned().unwrap_or_default(), ..Arranging::default() };
            }
            Act::OfBar(OfBar::Own) => {
                let Some(screen) = self.arranged_screen() else { return true };
                if self.has_own_bars(&screen) {
                    self.style.own_bars.retain(|(name, _)| *name != screen);
                } else {
                    self.style.own_bars.push((screen, bars));
                }
                self.later(Act::OwnBars);
            }
            Act::OfBar(OfBar::Edge) => {
                let Some(edge) = Edge::ALL.get(index).copied().filter(|_| place < bars.len()) else {
                    return true;
                };
                // One that is there already changes its place with it.
                let before = bars[place].edge;
                if let Some(other) = bars.iter_mut().find(|bar| bar.edge == edge) {
                    other.edge = before;
                }
                bars[place].edge = edge;
                self.settings.arranging.edge = edge;
                self.arrange_bars(bars);
            }
            Act::OfBar(OfBar::Hiding) if index < HIDINGS.len() && place < bars.len() => {
                bars[place].hides = index;
                self.arrange_bars(bars);
            }
            Act::OfBar(OfBar::Remove) if place < bars.len() => {
                bars.remove(place);
                self.settings.arranging.part = None;
                self.arrange_bars(bars);
            }
            Act::OfBar(OfBar::Usual) => {
                let usual = Style::default();
                let style = &mut self.style;
                (style.bar_above, style.bar_hides, style.bar_size) =
                    (usual.bar_above, usual.bar_hides, usual.bar_size);
                (style.bar_middle, style.bar_parts) = (usual.bar_middle, usual.bar_parts);
                (style.bar_screens, style.more_bars, style.own_bars) =
                    (usual.bar_screens, usual.more_bars, usual.own_bars);
                self.settings.arranging = Arranging::default();
                self.later(Act::BarParts);
            }
            Act::OfBar(_) => {}
            _ => return false,
        }
        true
    }

    /// The hand has put the size of the chosen bar there.
    pub(super) fn slide_bar(&mut self, to: f32) {
        let mut bars = self.arranged();
        let place = self.arranged_bar(&bars);
        let size = SMALLEST + (to.clamp(0.0, 1.0) * (LARGEST - SMALLEST) as f32).round() as u32;
        if let Some(bar) = bars.get_mut(place).filter(|bar| bar.size != size) {
            bar.size = size;
            self.arrange_bars(bars);
        }
    }

    /// The desktop in small: a click on an edge chooses the bar that is there, or puts one there.
    pub(super) fn show_bars(&mut self, ui: &mut Ui, row: Rect) {
        let mut bars = self.arranged();
        let chosen = bars.get(self.arranged_bar(&bars)).map(|bar| bar.edge);
        let own = self.arranged_screen();
        let own = own.and_then(|name| self.outputs.iter().find(|output| output.name == name));
        let screen = own.map_or(self.here, |output| output.number);
        // This page can show other bars than this screen has.
        let kept = (self.style.own_bars.clone(), self.style.bar_screens);
        if own.is_none() {
            (self.style.own_bars, self.style.bar_screens) = (Vec::new(), 0);
        }
        let (desktop, places) = self.show_small(ui, row, screen);
        (self.style.own_bars, self.style.bar_screens) = kept;
        self.follow_small_clock(ui);
        for (edge, word) in Edge::ALL.into_iter().zip(EDGES) {
            // Those at the sides stand between the others.
            let side =
                rect(desktop.min.x, desktop.min.y + THICK, THICK, (desktop.height() - 2.0 * THICK).max(0.0));
            let place = match edge {
                Edge::Bottom => rect(desktop.min.x, desktop.max.y - THICK, desktop.width(), THICK),
                Edge::Top => rect(desktop.min.x, desktop.min.y, desktop.width(), THICK),
                Edge::Left => side,
                Edge::Right => rect(desktop.max.x - THICK, side.min.y, THICK, side.height()),
            };
            let r = spot(ui, ("bar at", edge), place, false);
            let is_there = bars.iter().any(|bar| bar.edge == edge);
            let is_chosen = chosen == Some(edge);
            let accent = ui.ctx.theme.accent;
            if !is_there {
                let sign = Rect::from_center_size(place.center(), Vec2::splat(18.0));
                ui.painter().fill(sign, Corners::Capsule, accent);
                ui.painter().icon(sign.center(), 11.0, icons::PLUS, accent.contrasting());
            } else if let Some((_, bar)) = places.iter().find(|(known, _)| is_chosen && *known == edge) {
                ui.painter().stroke(bar.expand(2.5), 6.0, 2.0, accent);
            }
            let name = format!("{}: {}", self.say(Word::BarPage), self.say(word));
            ui.describe(|| {
                AccessNode::new(r.id, Role::Button, r.rect, name).toggled(is_there).selected(is_chosen)
            });
            if r.clicked {
                self.settings.arranging.edge = edge;
                self.settings.arranging.part = None;
                if !is_there {
                    bars.push(Bar { edge, parts: Parts::of_another(), ..Bar::default() });
                    return self.arrange_bars(bars);
                }
            }
        }
    }

    /// The parts of the chosen bar in their groups. One that is chosen can be moved or taken away, and those
    /// that are not there can be added.
    pub(super) fn show_bar_parts(&mut self, ui: &mut Ui, row: Rect, parts: &Parts) {
        let mut new = None;
        let top = self.show_groups(ui, row, parts, &mut new);
        if new.is_none() {
            self.show_ways_of_part(ui, row, top, parts, &mut new);
        }
        self.show_missing_parts(ui, row, top + LINE, parts, &mut new);
        if let Some(parts) = new.filter(|new| new.all().next().is_some()) {
            let mut bars = self.arranged();
            let place = self.arranged_bar(&bars);
            if let Some(bar) = bars.get_mut(place) {
                bar.parts = parts;
                self.arrange_bars(bars);
            }
        }
    }

    /// The groups of a bar, each with its parts. Says where the next thing begins.
    fn show_groups(&mut self, ui: &mut Ui, row: Rect, parts: &Parts, new: &mut Option<Parts>) -> f32 {
        let quiet = ui.surface.secondary();
        let count = in_a_line(row.width() + 10.0);
        let mut chosen = self.settings.arranging.part;
        let mut top = row.min.y + AROUND;
        let names = [Word::AtStart, Word::InMiddle, Word::AtEnd];
        for (group, name) in names.into_iter().enumerate() {
            let high = LINE * parts.0[group].len().div_ceil(count).max(1) as f32;
            let whole = rect(row.min.x + 8.0, top, row.width() - 16.0, high).shrink(2.0);
            // A click beside its parts brings the chosen one here.
            let r = spot(ui, ("group", group), whole, false);
            ui.describe(|| AccessNode::new(r.id, Role::Button, r.rect, self.say(name)));
            let text = self.turn(row, rect(row.min.x + 16.0, top, NAMES - 8.0, LINE));
            self.write(ui, text, self.say(name), part_style(), quiet);
            for (index, part) in parts.0[group].iter().enumerate() {
                let (line, column) = (index / count, index % count);
                let left = row.min.x + 16.0 + NAMES + (CHIP + 6.0) * column as f32;
                let place = rect(left, top + LINE * line as f32 + (LINE - CHIP) / 2.0, CHIP, CHIP);
                let is_chosen = chosen == Some((group, index));
                if self.show_chip(ui, self.turn(row, place), (group, index), *part, is_chosen) {
                    chosen = Some((group, index));
                }
            }
            if r.clicked
                && let Some(from) = chosen
            {
                let mut moved = parts.clone();
                chosen = Some(moved.carry(from, (group, usize::MAX)));
                *new = Some(moved);
            }
            top += high;
        }
        self.settings.arranging.part = chosen;
        top
    }

    /// What can be done with the chosen part, and its name.
    fn show_ways_of_part(
        &mut self,
        ui: &mut Ui,
        row: Rect,
        top: f32,
        parts: &Parts,
        new: &mut Option<Parts>,
    ) {
        let at = |(group, index): (usize, usize)| parts.0.get(group).and_then(|group| group.get(index));
        let Some(from) = self.settings.arranging.part else { return };
        let Some(part) = at(from) else { return };
        let line = rect(row.min.x + 16.0, top + (LINE - CHIP) / 2.0, row.width() - 32.0, CHIP);
        let mut ways = [
            (icons::ARROW_LEFT, Word::ToLeft),
            (icons::ARROW_RIGHT, Word::ToRight),
            (icons::TRASH, Word::Remove),
        ];
        // From right to left the way back is the one to the right.
        if self.language.starts_right() {
            ways.swap(0, 1);
        }
        for (index, (icon, word)) in ways.into_iter().enumerate() {
            let place = rect(line.min.x + (CHIP + 6.0) * index as f32, line.min.y, CHIP, CHIP);
            let place = self.turn(row, place);
            let (r, ink) = tile(ui, ("part way", index), place, false);
            ui.painter().icon(place.center(), 17.0, icon, ink);
            ui.describe(|| AccessNode::new(r.id, Role::Button, r.rect, self.say(word)));
            if r.clicked {
                let mut moved = parts.clone();
                self.settings.arranging.part = if index == 2 {
                    moved.0[from.0].remove(from.1);
                    None
                } else {
                    Some(moved.step(from, index == 1))
                };
                *new = Some(moved);
            }
        }
        let text = rect(line.min.x + 3.0 * CHIP + 30.0, line.min.y, line.width() - 3.0 * CHIP - 30.0, CHIP);
        let color = ui.surface.text();
        self.write(ui, self.turn(row, text), self.say(part.word()), part_style(), color);
    }

    /// The parts that the bar does not have yet.
    fn show_missing_parts(
        &mut self,
        ui: &mut Ui,
        row: Rect,
        top: f32,
        parts: &Parts,
        new: &mut Option<Parts>,
    ) {
        let color = ui.surface.text();
        let missing = Part::ALL.into_iter().filter(|part| parts.can_have(*part));
        for (index, part) in missing.enumerate() {
            let wide = (row.width() - 32.0 - 8.0) / 2.0;
            let left = row.min.x + 16.0 + (wide + 8.0) * (index % 2) as f32;
            let place = rect(left, top + LINE * (index / 2) as f32 + (LINE - CHIP) / 2.0, wide, CHIP);
            let place = self.turn(row, place);
            let r = spot(ui, ("add part", part.name()), place, true);
            let of =
                |left: f32, wide: f32| self.turn(place, rect(place.min.x + left, place.min.y, wide, CHIP));
            self.draw_part(ui, of(4.0, CHIP), part, color);
            self.write(ui, of(CHIP + 10.0, wide - CHIP - 44.0), self.say(part.word()), part_style(), color);
            let accent = ui.ctx.theme.accent;
            ui.painter().icon(of(wide - 30.0, 24.0).center(), 15.0, icons::PLUS, accent);
            let name = format!("{}: {}", self.say(Word::AddPart), self.say(part.word()));
            ui.describe(|| AccessNode::new(r.id, Role::Button, r.rect, name));
            if r.clicked {
                let mut more = parts.clone();
                // Behind the chosen one, or at the end of the first group.
                let chosen = self.settings.arranging.part;
                let (group, index) = chosen.map_or((0, usize::MAX), |(group, index)| (group, index + 1));
                let index = index.min(more.0[group].len());
                more.0[group].insert(index, part);
                (self.settings.arranging.part, *new) = (Some((group, index)), Some(more));
            }
        }
    }

    fn show_chip(&self, ui: &mut Ui, place: Rect, at: (usize, usize), part: Part, on: bool) -> bool {
        let (r, ink) = tile(ui, ("part", at), place, on);
        self.draw_part(ui, place, part, ink);
        ui.describe(|| AccessNode::new(r.id, Role::Button, r.rect, self.say(part.word())).selected(on));
        r.clicked
    }

    /// The picture of a part.
    fn draw_part(&self, ui: &mut Ui, place: Rect, part: Part, ink: Color) {
        let picture_place = Rect::from_center_size(place.center(), Vec2::splat(24.0));
        let drawing = match part {
            Part::Start => {
                if let Some(logo) = picture(ui, &self.logo_file(64)) {
                    ui.painter().image(picture_place, 0.0, logo);
                }
                return;
            }
            Part::Line => {
                let half = vec2(0.0, 9.0);
                return ui.painter().line(place.center() - half, place.center() + half, 1.5, ink);
            }
            Part::Tray => return ui.painter().icon(place.center(), 17.0, icons::CHEVRON_UP, ink),
            Part::Space => return ui.painter().icon(place.center(), 17.0, icons::SPACE, ink),
            Part::Overview => "overview",
            Part::Programs => "program",
            Part::Spaces => "workspaces",
            Part::Doing => "timer",
            Part::Signs => "network",
            Part::Clock => "clock",
            Part::Desktop => "folder-desktop",
        };
        show_drawing(ui, picture_place, drawing);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alovira::context::{Context, Viewport};
    use alovira::input::{Event, Key, Touch};

    fn with_screens() -> Shell {
        let mut shell = Shell::default();
        for (number, name) in [(1, "DP-1"), (2, "DP-2")] {
            shell.output(number).name = name.to_string();
        }
        shell
    }

    #[test]
    fn a_screen_gets_bars_of_its_own_and_gives_them_back() {
        let mut shell = with_screens();
        shell.act(Act::OwnBars, 2);
        assert_eq!(shell.arranged_screen().as_deref(), Some("DP-2"));
        shell.act(Act::OfBar(OfBar::Own), 0);
        shell.act(Act::OfBar(OfBar::Edge), 3);
        shell.slide_bar(1.0);
        assert_eq!(shell.style.own_bars[0].1, crate::bars::read_bars("right size=88"));
        assert_eq!(shell.style.bars(), [Bar::default()]);
        // It can be without any, while the other one has some.
        shell.act(Act::OfBar(OfBar::Remove), 0);
        assert_eq!((shell.bars_on(1).len(), shell.bars_on(2).len()), (1, 0));
        shell.act(Act::OfBar(OfBar::Own), 0);
        assert_eq!(shell.style, Style::default());
    }

    /// How somebody presses what is on the page.
    #[derive(Clone, Copy, Debug)]
    enum Hand {
        Pointer,
        Finger,
        Keys,
    }

    /// Draws the parts of the only bar, and tells what is there for those who cannot see it.
    fn draw(shell: &mut Shell, ctx: &mut Context, events: Vec<Event>) -> Vec<AccessNode> {
        ctx.theme = theme(shell);
        ctx.set_accessibility(true);
        let size = Viewport::new(vec2(700.0, 500.0), 1.0);
        let output = ctx.run(size, 0.0, events, |ctx| {
            Ui::root(ctx, |ui| {
                let parts = shell.style.bars()[0].parts.clone();
                shell.show_bar_parts(ui, rect(0.0, 0.0, 700.0, 500.0), &parts);
            })
        });
        output.access.unwrap_or_default()
    }

    fn press(shell: &mut Shell, ctx: &mut Context, hand: Hand, name: &str) {
        let nodes = draw(shell, ctx, Vec::new());
        // A group comes before its parts, and no part is called as one.
        let node = nodes.iter().find(|node| node.name == name);
        let node = node.unwrap_or_else(|| panic!("there is no {name}")).clone();
        // Beside the parts of a group.
        let at = vec2(node.rect.max.x - 6.0, node.rect.center().y);
        let steps = match hand {
            Hand::Pointer => vec![Event::PointerMoved(at), Event::PointerDown, Event::PointerUp],
            Hand::Finger => vec![Event::Touch(Touch::Down, at), Event::Touch(Touch::Up, at)],
            Hand::Keys => {
                let mut left = 60;
                while ctx.focus() != Some(node.id) {
                    draw(shell, ctx, vec![Event::Key(Key::Tab)]);
                    left -= 1;
                    assert!(left > 0, "Tab does not come to {name}");
                }
                vec![Event::Key(Key::Enter)]
            }
        };
        steps.into_iter().for_each(|step| _ = draw(shell, ctx, vec![step]));
    }

    #[test]
    fn parts_are_arranged_with_the_pointer_a_finger_and_keys() {
        for hand in [Hand::Pointer, Hand::Finger, Hand::Keys] {
            let (mut shell, mut ctx) =
                (Shell { language: Language::new(0), ..Default::default() }, Context::default());
            shell.style.bar_parts = Parts::read("start,overview,line//clock");
            let word = |word: Word| Language::new(0).say(word).to_string();
            let mut step = |name: String, wanted: &str| {
                press(&mut shell, &mut ctx, hand, &name);
                assert_eq!(shell.style.bar_parts.text(), wanted, "{hand:?}: {name}");
            };
            let usual = "start,overview,line//clock";
            step(word(Part::Overview.word()), usual);
            step(word(Word::ToRight), "start,line,overview//clock");
            step(word(Word::ToRight), "start,line/overview/clock");
            step(word(Word::ToLeft), "start,line,overview//clock");
            step(word(Word::AtEnd), "start,line//clock,overview");
            step(word(Word::Remove), "start,line//clock");
            step(
                format!("{}: {}", word(Word::AddPart), word(Part::Desktop.word())),
                "start,line,desktop//clock",
            );
            step(word(Word::Remove), "start,line//clock");
        }
    }

    #[test]
    fn the_last_bar_stays() {
        let mut shell = with_screens();
        shell.act(Act::OfBar(OfBar::Remove), 0);
        assert_eq!(shell.style.bars().len(), 1);
        shell.style.own_bars = crate::bars::read_own_bars("DP-1: none | DP-2: none");
        assert_eq!((shell.bars_on(1).len(), shell.bars_on(2).len()), (1, 0));
        // The main screen goes, and the other one has none of its own.
        shell.outputs.remove(0);
        assert_eq!(shell.bars_on(2).len(), 1);
    }

    #[test]
    fn two_bars_change_their_places() {
        let mut shell = Shell::default();
        shell.style.more_bars = crate::bars::read_bars("top size=44");
        shell.settings.arranging.edge = Edge::Top;
        shell.act(Act::OfBar(OfBar::Edge), 0);
        let edges: Vec<(Edge, u32)> = shell.style.bars().iter().map(|bar| (bar.edge, bar.size)).collect();
        assert_eq!(edges, [(Edge::Top, 56), (Edge::Bottom, 44)]);
        shell.act(Act::OfBar(OfBar::Hiding), 2);
        assert_eq!(shell.style.bars()[1].hides, 2);
        shell.act(Act::OfBar(OfBar::Usual), 0);
        assert_eq!(shell.style, Style::default());
    }
}
