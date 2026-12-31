//! Bars that go away while nobody uses them.

use std::time::{Duration, Instant};

use plumora_look::settings::Hides;
use plumora_look::surface::{Screen, Space, Window};

/// So long a bar stays when the pointer has left it: it may only have slipped.
const REST: Duration = Duration::from_millis(400);

/// Whether a bar has to go away while nobody points at it.
pub fn goes(hides: Hides, screen: &Screen, windows: &[Window], spaces: &[Space]) -> bool {
    match hides {
        Hides::Never => false,
        _ if windows.iter().any(|window| window.calls) => false,
        Hides::Unused => true,
        Hides::Covered => windows
            .iter()
            .any(|window| (window.filled || window.fullscreen) && !window.hidden && is_seen(window, screen, spaces)),
    }
}

/// Whether a window is on the workspace that this screen shows.
pub fn is_seen(window: &Window, screen: &Screen, spaces: &[Space]) -> bool {
    let shown = |space: &Space| space.screen == screen.id && space.active && space.number == window.space;
    !window.aside && window.screen == screen.name && (window.everywhere || spaces.iter().any(shown))
}

/// When a bar was used for the last time.
#[derive(Debug, Default)]
pub struct Away {
    left: Option<Instant>,
}

impl Away {
    /// Whether it is away at `now`, and how long it still stays.
    pub fn follow(&mut self, goes: bool, is_used: bool, now: Instant) -> (bool, Option<Duration>) {
        if !goes || is_used {
            self.left = Some(now);
            return (false, None);
        }
        let rest = self.left.map_or(Duration::ZERO, |left| REST.saturating_sub(now.duration_since(left)));
        (rest.is_zero(), (!rest.is_zero()).then_some(rest))
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use plumora_look::settings::{Bar, Hides};
    use plumora_look::surface::{Screen, ScreenId, Window};

    use super::{Away, REST, goes};

    #[test]
    fn a_window_that_fills_the_screen_sends_a_bar_away() {
        let screen = Screen { id: ScreenId::default(), name: "DP-1".into(), size: None };
        let small = Window { everywhere: true, screen: "DP-1".into(), ..Window::default() };
        let full = Window { filled: true, ..small.clone() };
        let goes = |windows: &[Window]| goes(Bar::default().hides, &screen, windows, &[]);
        assert!(!goes(&[]) && !goes(std::slice::from_ref(&small)));
        assert!(goes(&[small.clone(), full.clone()]) && goes(&[Window { fullscreen: true, ..small.clone() }]));
        assert!(!goes(&[Window { hidden: true, ..full.clone() }]), "nobody sees it");
        assert!(!goes(&[Window { screen: "DP-2".into(), ..full.clone() }]), "it is on the other screen");
        assert!(!goes(&[full.clone(), Window { calls: true, ..small }]), "somebody has to see who calls");
        assert!(!super::goes(Hides::Never, &screen, &[full], &[]));
    }

    #[test]
    fn a_bar_waits_a_little_before_it_goes() {
        let (mut away, now) = (Away::default(), Instant::now());
        assert_eq!(away.follow(true, false, now), (true, None), "nobody has used it yet");
        assert_eq!(away.follow(true, true, now), (false, None));
        let later = now + Duration::from_millis(100);
        assert_eq!(away.follow(true, false, later), (false, Some(REST - Duration::from_millis(100))));
        assert_eq!(away.follow(true, false, now + REST), (true, None));
        assert_eq!(away.follow(false, false, now + REST), (false, None));
    }
}
