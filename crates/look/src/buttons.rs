//! Which buttons the title of a window has, and at which end. Those who draw titles all ask here, so that every window
//! has the same.

use plumora_settings::{BUTTONS, End, FILL_BUTTON, HIDE_BUTTON, Settings};
use plumora_surface::FrameButton;
use plumora_words::Words;

pub(crate) const BUTTON: f32 = 32.0;
/// Between the buttons and the edge.
pub(crate) const BESIDE: f32 = 14.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Buttons {
    pub is_left: bool,
    pub hides: bool,
    pub fills: bool,
}

impl Buttons {
    pub fn of(settings: &Settings, words: &Words) -> Self {
        let is_left = match settings.get(&BUTTONS) {
            End::Usual => words.is_from_right(),
            end => end == End::Left,
        };
        Self { is_left, hides: settings.get(&HIDE_BUTTON), fills: settings.get(&FILL_BUTTON) }
    }

    /// From the end of the title on, at which the one that closes is.
    pub fn all(self) -> impl Iterator<Item = FrameButton> + Clone {
        let all = [(true, FrameButton::Close), (self.fills, FrameButton::Fill), (self.hides, FrameButton::Hide)];
        all.into_iter().filter(|(is_there, _)| *is_there).map(|(_, button)| button)
    }

    /// How many points of the top of a window of ours belong to them, on the left and on the right.
    pub fn room(self) -> (f32, f32) {
        let wide = self.all().count() as f32 * BUTTON + BESIDE;
        if self.is_left { (wide, 0.0) } else { (0.0, wide) }
    }
}

#[cfg(test)]
mod tests {
    use plumora_settings::Settings;
    use plumora_surface::FrameButton::{Close, Fill, Hide};
    use plumora_words::{Language, Words};

    use super::Buttons;

    #[test]
    fn the_buttons_are_where_lines_end_or_where_somebody_wants_them() {
        let of = |locale: &str, text: &str| {
            let buttons = Buttons::of(&Settings::read(text), &Words::of(Language::from_locale(locale)));
            (buttons.is_left, buttons.all().collect::<Vec<_>>())
        };
        assert_eq!(of("th_TH.UTF-8", ""), (false, vec![Close, Fill, Hide]));
        assert!(of("ar_EG.UTF-8", "").0);
        assert!(!of("ar_EG.UTF-8", "[windows]\nbuttons = \"right\"").0);
        assert_eq!(of("C", "[windows]\nbuttons = \"left\"\nhide_button = false"), (true, vec![Close, Fill]));
        let alone = Buttons { is_left: true, hides: false, fills: false };
        assert_eq!(alone.room(), (46.0, 0.0));
    }
}
