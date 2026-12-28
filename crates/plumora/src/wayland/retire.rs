//! What is out of use stays on the screen until the views that take its place have a picture. Otherwise there would
//! be nothing for a moment.

use super::*;

/// How long something stays for others that never get a picture. A busy computer without a graphics card has needed more
/// than half a second for a bar.
const LONGEST: Duration = Duration::from_secs(2);

/// Views that nobody uses any more, and those for which they stay.
pub(super) struct Retired {
    panes: Vec<Pane>,
    until: Vec<Spot>,
    since: Instant,
}

/// `is_shown` says of a view whether the compositor has shown it, and nothing if it is gone.
fn is_over(until: &[Spot], is_shown: impl Fn(Spot) -> Option<bool>, waited: Duration) -> bool {
    waited >= LONGEST || until.iter().all(|spot| is_shown(*spot) != Some(false))
}

impl Retired {
    pub(super) fn due(&self) -> Instant {
        self.since + LONGEST
    }
}

/// What has drawn the messages goes on with it in their next surface, or all of them would come in again.
pub(super) fn inherited(retired: &mut [Retired], spot: Spot) -> Option<Embedded> {
    let before = retired.iter_mut().filter(|retired| retired.until.contains(&spot));
    let mut panes = before.flat_map(|retired| &mut retired.panes);
    let pane = panes.find(|pane| spot.view == View::Popups && pane.spot == spot)?;
    pane.canvas.as_mut()?.ui.take()
}

impl Desktop {
    /// Takes views out of use, which stay on the screen until others are shown. Those can be opened after that.
    pub(super) fn retire(&mut self, spots: &[Spot], until: Vec<Spot>, handle: &QueueHandle<Self>) {
        // What has waited for these waits for the next ones.
        for retired in &mut self.retired {
            if retired.until.iter().any(|spot| spots.contains(spot)) {
                (retired.until, retired.since) = (until.clone(), Instant::now());
            }
        }
        let is_out = |pane: &mut Pane| spots.contains(&pane.spot) && pane.drawn.is_some();
        let panes: Vec<Pane> = self.panes.extract_if(.., is_out).collect();
        for pane in &panes {
            let nothing = self.compositor.create_region(handle, ());
            pane.surface.set_input_region(Some(&nothing));
            nothing.destroy();
            pane.layer.set_keyboard_interactivity(KeyboardInteractivity::None);
            pane.say();
        }
        // Those without a picture go at once, and all of them are forgotten.
        spots.iter().for_each(|spot| self.close(*spot));
        if !panes.is_empty() {
            self.retired.push(Retired { panes, until, since: Instant::now() });
        }
    }

    /// Whether something stays until this view is shown.
    pub(super) fn is_awaited(&self, spot: Spot) -> bool {
        self.retired.iter().any(|retired| retired.until.contains(&spot))
    }

    /// Lets go what is no longer needed.
    pub(super) fn follow_retired(&mut self) {
        let panes = &self.panes;
        let is_shown = |spot: Spot| {
            let pane = panes.iter().find(|pane| pane.spot == spot)?;
            Some(pane.drawn.is_some_and(|(_, is_shown)| is_shown))
        };
        let over = |retired: &mut Retired| is_over(&retired.until, is_shown, retired.since.elapsed());
        for retired in self.retired.extract_if(.., over).collect::<Vec<_>>() {
            retired.panes.into_iter().for_each(Pane::end);
            self.tidy = Some(Instant::now() + TIDY);
            // The windows get the room beside the new bars now, and not before the old ones have given theirs back.
            for spot in retired.until.into_iter().filter(|spot| spot.view == View::Bar) {
                if !self.is_awaited(spot) {
                    self.give_room(spot);
                }
            }
        }
    }

    /// The compositor has taken a surface away. Says whether it was one of these.
    pub(super) fn lose_retired(&mut self, layer: &layer_surface::ZwlrLayerSurfaceV1) -> bool {
        let is_it = |pane: &mut Pane| *pane.layer == *layer;
        let panes = self.retired.iter_mut().flat_map(|retired| retired.panes.extract_if(.., is_it));
        let lost: Vec<Pane> = panes.collect();
        let is_lost = !lost.is_empty();
        lost.into_iter().for_each(Pane::end);
        is_lost
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HERE: Spot = Spot { view: View::Bar, screen: 1, edge: crate::bars::Edge::Top };
    const THERE: Spot = Spot { view: View::Bar, screen: 1, edge: crate::bars::Edge::Left };

    #[test]
    fn it_waits_until_all_are_shown() {
        let waits = |here, there| {
            let is_shown = |spot| Some(if spot == HERE { here } else { there });
            !is_over(&[HERE, THERE], is_shown, Duration::ZERO)
        };
        assert!(waits(false, false) && waits(true, false) && waits(false, true));
        assert!(!waits(true, true));
    }

    #[test]
    fn one_that_is_gone_is_not_waited_for() {
        let is_shown = |spot| (spot == HERE).then_some(true);
        assert!(is_over(&[HERE, THERE], is_shown, Duration::ZERO));
        assert!(is_over(&[THERE], is_shown, Duration::ZERO));
    }

    #[test]
    fn nothing_waits_for_ever() {
        let waited = |time| is_over(&[HERE], |_| Some(false), Duration::from_millis(time));
        assert!(!waited(1999) && waited(2000));
    }
}
