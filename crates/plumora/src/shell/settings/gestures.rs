//! The page for the corners of the screen, the fingers on the touchpad and the edges of a touchscreen.

use super::*;
use crate::reactions::{CORNERS, EDGES, FINGERS, GESTURES, Reaction, USUAL, WAYS};

/// Of the ways with three fingers, those that most people come for.
const FIRST: usize = 4;

impl Shell {
    pub(super) fn gestures_page(&self, card: Add) {
        let reactions = |acts: Vec<Act>| acts.into_iter().filter_map(|act| self.reaction_row(act));
        let mut rows = self.rows([Act::HotCorner]);
        if self.style.hot_corner {
            rows.extend(reactions((0..CORNERS.len()).map(Act::Corner).collect()));
            rows.extend(self.row(Act::CornerDelay));
        }
        card(rows, Some(Word::HotCornersNote));
        let mut rows = self.rows([Act::Swipe]);
        if self.style.swipe {
            rows.extend(reactions((0..WAYS.len()).map(Act::Gesture).collect()));
        }
        card(rows, None);
        if self.style.swipe {
            for more in 1..FINGERS.len() {
                let first = WAYS.len() * more;
                card(reactions((first..first + WAYS.len()).map(Act::Gesture).collect()).collect(), None);
            }
        }
        card(reactions((0..EDGES.len()).map(Act::TouchEdge).collect()).collect(), Some(Word::TouchEdgesNote));
    }

    /// Whether a row of this page is only there after a click.
    pub(super) fn is_rare(act: Act) -> bool {
        matches!(act, Act::Gesture(FIRST..) | Act::TouchEdge(_))
    }

    pub(super) fn reaction_of(&self, act: Act) -> Option<&Reaction> {
        match act {
            Act::Corner(index) => self.style.corner_actions.get(index),
            Act::Gesture(index) => self.style.gestures.get(index),
            Act::TouchEdge(index) => self.style.touch_edges.get(index),
            _ => None,
        }
    }

    fn reaction_row(&self, act: Act) -> Option<Row> {
        let now = self.reaction_of(act)?;
        let now = match now {
            Reaction::Usual(index) => self.name(USUAL[*index].word),
            Reaction::Start(id) => self.app_name(id),
        };
        Some(Row::List(self.name_of_trigger(act), now, act))
    }

    /// Such as "Swipe left · 3".
    pub(super) fn name_of_trigger(&self, act: Act) -> String {
        match act {
            Act::Corner(index) => format!("{} {}", self.say(Word::CornerActions), CORNERS[index].1),
            Act::Gesture(index) => {
                format!("{} \u{b7} {}", self.say(WAYS[index % WAYS.len()].1), FINGERS[index / WAYS.len()])
            }
            Act::TouchEdge(index) => {
                format!("{} \u{b7} {}", self.say(Word::TouchEdges), self.say(EDGES[index].1))
            }
            _ => String::new(),
        }
    }

    /// Takes what was chosen in the list: first `USUAL`, then the programs.
    pub(super) fn take_reaction(&mut self, act: Act, index: usize) {
        let new = match index.checked_sub(USUAL.len()) {
            None => Reaction::Usual(index),
            Some(app) => match self.nameable_apps().nth(app) {
                Some(app) => Reaction::Start(app.id.clone()),
                None => return,
            },
        };
        let place = match act {
            Act::Corner(index) => self.style.corner_actions.get_mut(index),
            Act::Gesture(index) => self.style.gestures.get_mut(index),
            Act::TouchEdge(index) => self.style.touch_edges.get_mut(index),
            _ => None,
        };
        if let Some(place) = place {
            *place = new;
            self.later(act);
        }
    }

    /// A small drawing of where it is or how the fingers move.
    pub(super) fn sign_of_place(&self, ui: &mut Ui, place: Rect, act: Act) {
        let (line, accent) = (ui.surface.text(), ui.ctx.theme.accent);
        let glass = Rect::from_center_size(place.center(), vec2(28.0, 20.0));
        match act {
            Act::Corner(index) => {
                ui.painter().stroke(glass, 4.0, 1.4, line);
                let x = if index % 2 == 0 { glass.min.x + 4.0 } else { glass.max.x - 4.0 };
                let y = if index < 2 { glass.min.y + 4.0 } else { glass.max.y - 4.0 };
                let mark = Rect::from_center_size(vec2(x, y), Vec2::splat(9.0));
                ui.painter().fill(mark, Corners::Capsule, accent);
            }
            Act::TouchEdge(index) => {
                ui.painter().stroke(glass, 4.0, 1.4, line);
                let mark = match index {
                    0 => rect(glass.min.x - 1.0, glass.min.y + 3.0, 4.0, 14.0),
                    1 => rect(glass.max.x - 3.0, glass.min.y + 3.0, 4.0, 14.0),
                    2 => rect(glass.min.x + 6.0, glass.min.y - 1.0, 16.0, 4.0),
                    _ => rect(glass.min.x + 6.0, glass.max.y - 3.0, 16.0, 4.0),
                };
                ui.painter().fill(mark, Corners::Capsule, accent);
            }
            Act::Gesture(index) if index < GESTURES => {
                let icon = [
                    icons::ARROW_LEFT,
                    icons::ARROW_RIGHT,
                    icons::ARROW_UP,
                    icons::ARROW_DOWN,
                    icons::COLLAPSE,
                    icons::EXPAND,
                    icons::HAND,
                ][index % WAYS.len()];
                ui.painter().icon(place.center() - vec2(0.0, 5.0), 18.0, icon, line);
                let fingers = FINGERS[index / WAYS.len()];
                let start = place.center().x - 3.0 * (fingers - 1) as f32;
                for finger in 0..fingers {
                    let at = vec2(start + 6.0 * finger as f32, place.max.y - 3.0);
                    ui.painter().fill(Rect::from_center_size(at, Vec2::splat(4.0)), Corners::Capsule, accent);
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_chosen_belongs_to_one_place() {
        let mut foot = App::unknown("foot", "Foot", None);
        foot.id = "foot".to_string();
        let mut shell = Shell { language: Language::new(0), apps: vec![foot], ..Default::default() };
        shell.act(Act::Gesture(8), USUAL.len());
        shell.act(Act::Corner(3), 5);
        shell.act(Act::TouchEdge(1), 1);
        assert_eq!(shell.style.gestures[8], Reaction::Start("foot".to_string()));
        assert_eq!(shell.style.corner_actions[3], Reaction::of("lock"));
        assert_eq!(shell.style.touch_edges[1], Reaction::of("overview"));
        assert_eq!(shell.name_of_trigger(Act::Gesture(8)), "Swipe right \u{b7} 4");
        // The first ones stay as they were, and a program that has gone meanwhile changes nothing.
        let before = shell.style.clone();
        shell.act(Act::Gesture(0), 99);
        assert_eq!(shell.style, before);
        assert_eq!(shell.style.gestures[..3], Style::default().gestures[..3]);
        for act in [Act::Corner(3), Act::Gesture(GESTURES - 1), Act::TouchEdge(3)] {
            assert_eq!(shell.offers(act).len(), USUAL.len() + 1);
        }
    }

    #[test]
    fn only_what_can_be_kept_is_offered() {
        let app = |id: &str| {
            let mut app = App::unknown(id, id, None);
            app.id = id.to_string();
            app
        };
        let apps = vec![app("wine-Programs-Note Pad"), app("foot")];
        let mut shell = Shell { language: Language::new(0), apps, ..Default::default() };
        assert_eq!(shell.offers(Act::Corner(0)).len(), USUAL.len() + 1);
        shell.act(Act::Corner(0), USUAL.len());
        assert_eq!(shell.style.corner_actions[0], Reaction::Start("foot".to_string()));
        assert_eq!(shell.offers(Act::Key(1)).len(), 2);
        shell.act(Act::Key(1), 1);
        assert_eq!(shell.settings.hands.keys[1], "foot");
    }
}
