//! A view that is open gets another size or another place. Both go to the compositor with the picture that
//! belongs to them, or the old picture would be seen in the new place until the next one is drawn.

use super::*;

/// How far a view is on its way to another size.
#[derive(Debug, Default, PartialEq)]
pub(super) struct Fit {
    /// Something is set, and waits for its picture.
    is_wanted: bool,
    /// The sizes that the compositor can still answer with, though the view has another one now.
    before: Vec<(u32, u32)>,
}

impl Fit {
    /// The view gets another size than `now`, or another place.
    fn want(&mut self, now: (u32, u32)) {
        if !self.is_wanted && !self.before.contains(&now) {
            self.before.push(now);
        }
        self.is_wanted = true;
    }

    /// Its picture was sent.
    pub(super) fn sent(&mut self) {
        self.is_wanted = false;
    }

    /// Whether what the compositor answers has to be drawn. `now` is the size that the view has. It answers all
    /// views whenever one of them changes, so an answer can come that knows nothing of the new size yet.
    fn takes(&mut self, now: (u32, u32), answer: (u32, u32)) -> bool {
        if self.is_wanted {
            return false;
        }
        if self.before.is_empty() {
            return true;
        }
        if answer != now && self.before.contains(&answer) {
            return false;
        }
        self.before.clear();
        answer != now
    }
}

/// A side of 0 is as long as the compositor wants, and stays as it is.
fn filled(size: (u32, u32), now: (u32, u32)) -> (u32, u32) {
    let side = |new: u32, now: u32| if new == 0 { now } else { new };
    (side(size.0, now.0).max(1), side(size.1, now.1).max(1))
}

impl Pane {
    /// Sends what was set, unless a picture will do that.
    pub(super) fn say(&self) {
        if !self.fit.is_wanted {
            self.surface.commit();
        }
    }

    /// Whether what the compositor says about the size of this view changes nothing.
    pub(super) fn knows(&mut self, answer: (u32, u32)) -> bool {
        let is_known = self.canvas.is_some() && !self.fit.takes(self.size, filled(answer, self.size));
        if is_known {
            // The answer to the compositor waits for that.
            self.say();
        }
        is_known
    }

    /// It has another scale now, which has to wait for its picture too.
    pub(super) fn scaled(&mut self) {
        if self.canvas.is_some() && !things::is_thing(self.spot.view) {
            self.fit.want(self.size);
        }
    }
}

impl Desktop {
    /// Whether a view is there, and not on its way out.
    pub(super) fn is_open(&self, view: View) -> bool {
        self.panes.iter().any(|pane| pane.spot.view == view && !pane.leaving)
    }

    /// Gives a view the size that the shell wants for it. `set` sets what else changes with it, such as its place.
    pub(super) fn fit(&mut self, spot: Spot, set: impl FnOnce(&Self, &Pane)) {
        let Some(index) = self.panes.iter().position(|pane| pane.spot == spot) else { return };
        let size = self.shell.size(spot.view);
        let pane = &self.panes[index];
        pane.layer.set_size(size.0, size.1);
        set(self, pane);
        let pane = &mut self.panes[index];
        // What a window covers gets no picture before it is seen again.
        let is_covered = things::is_thing(spot.view) && !pane.drawn.is_some_and(|(_, is_shown)| is_shown);
        let (Some(canvas), Some(gpu)) = (&mut pane.canvas, &self.gpu) else { return pane.surface.commit() };
        if is_covered {
            return pane.say();
        }
        let size = filled(pane.layer.grown(size), pane.size);
        pane.fit.want(pane.size);
        pane.size = size;
        pane.due = Some(Instant::now());
        let pixels = (size.0 * pane.scale as u32, size.1 * pane.scale as u32);
        if (canvas.config.width, canvas.config.height) != pixels {
            (canvas.config.width, canvas.config.height) = pixels;
            canvas.target.configure(&gpu.device, &canvas.config);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: (u32, u32) = (392, 646);
    const B: (u32, u32) = (392, 746);
    const C: (u32, u32) = (392, 700);

    /// A view that had the first of these sizes, then the next ones, each with its picture.
    fn sent(sizes: &[(u32, u32)]) -> Fit {
        let mut fit = Fit::default();
        for size in sizes {
            fit.want(*size);
            fit.sent();
        }
        fit
    }

    #[test]
    fn an_answer_that_was_expected_draws_nothing() {
        let mut fit = sent(&[A]);
        assert!(!fit.takes(B, B));
        assert_eq!(fit, Fit::default());
    }

    #[test]
    fn a_late_answer_changes_nothing() {
        let mut fit = Fit::default();
        fit.want(A);
        assert!(!fit.takes(B, A));
        fit.sent();
        assert!(!fit.takes(B, A));
        // Another size before there was an answer: those to both sizes before can still come.
        fit.want(B);
        fit.sent();
        assert!(!fit.takes(C, A) && !fit.takes(C, B) && !fit.takes(C, C));
        assert_eq!(fit, Fit::default());
    }

    #[test]
    fn two_wishes_before_a_picture_remember_the_first_size() {
        let mut fit = Fit::default();
        fit.want(A);
        fit.want(B);
        assert_eq!(fit, Fit { is_wanted: true, before: vec![A] });
    }

    #[test]
    fn a_new_place_alone_settles_too() {
        let mut fit = sent(&[A]);
        assert!(!fit.takes(A, A));
        assert_eq!(fit, Fit::default());
    }

    #[test]
    fn what_the_compositor_wants_itself_is_drawn() {
        assert!(Fit::default().takes(A, B));
        let mut fit = sent(&[A]);
        assert!(fit.takes(B, C));
        assert_eq!(fit, Fit::default());
    }

    #[test]
    fn a_side_without_a_size_stays() {
        assert_eq!(filled((0, 46), (1366, 40)), (1366, 46));
        assert_eq!(filled((0, 0), (0, 0)), (1, 1));
    }
}
