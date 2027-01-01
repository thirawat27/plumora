//! The preview beside the files: what is chosen, and what is in it.

use std::time::Duration;

use alovira::{TextStyle, Ui, Weight};
use plumora_look::words::to_say;
use plumora_look::{Desktop, told_text};

use crate::dialogs::preview::{facts_of, nothing};
use crate::lay::Lay;
use crate::notice::Notice;
use crate::over::{Aside, Preview};
use crate::small::write;
use crate::state::Files;

/// So much at least stays for the files.
const FILES: f32 = 320.0;
const LEAST: f32 = 240.0;
const MOST: f32 = 480.0;
/// It grows in steps, or a picture would be read again with every point.
const STEP: f32 = 40.0;
/// Who goes through the files with the keys does not want to wait for each of them, in seconds.
const PAUSE: f64 = 0.12;
const HEAD: f32 = 52.0;

/// How wide it is beside files that have so much room together with it, or nothing if that is too little.
fn wide_in(room: f32) -> Option<f32> {
    let wide = ((0.38 * room / STEP).floor() * STEP).clamp(LEAST, MOST);
    (room - wide >= FILES).then_some(wide)
}

impl Files {
    pub fn wide_of_aside(&self) -> Option<f32> {
        wide_in(self.room.width() - self.begin())
    }

    /// Whether it is wanted from now on. If nobody can see it then, somebody hears why.
    pub fn turn_aside(&mut self, desktop: &Desktop) -> bool {
        let is_wanted = !self.view.has_preview;
        let why = if self.other().is_some() {
            Some(to_say("The preview comes back when there is only one side"))
        } else {
            self.wide_of_aside().is_none().then_some(to_say("The window has no room for the preview now"))
        };
        if let Some(why) = why.filter(|_| is_wanted) {
            self.notice = Some(Notice::new(desktop.words.say(why)));
        }
        is_wanted
    }

    /// Follows what is chosen.
    fn follow_chosen(&mut self, now: f64) {
        let shows_hidden = self.view.shows_hidden;
        let Some(entry) = self.seen().only().cloned() else {
            self.aside = None;
            return;
        };
        let old = self.aside.take();
        let mut aside = match old {
            Some(old) if old.entry == entry && old.shows_hidden == shows_hidden => old,
            old => {
                // The same file in a newer state: the old one stays until then.
                let preview = old.filter(|old| old.entry.path == entry.path).and_then(|old| old.preview);
                Aside { entry, shows_hidden, since: now, preview }
            }
        };
        let is_old = aside.preview.as_ref().is_none_or(|it| it.entry != aside.entry || it.shows_hidden != shows_hidden);
        let may_read = !self.is_distant(&aside.entry.path);
        if may_read && is_old && now - aside.since >= PAUSE {
            aside.preview = Some(Preview::new(aside.entry.clone(), &self.bell, shows_hidden));
        }
        self.aside = Some(aside);
    }

    pub fn beside_files(&mut self, ui: &mut Ui, lay: Lay, desktop: &Desktop) {
        let now = ui.ctx.time();
        self.follow_chosen(now);
        let id = ui.name("aside");
        ui.at(id, lay.area, |ui| {
            let Some(mut aside) = self.aside.take() else {
                let words = &desktop.words;
                let text = match self.seen().chosen.count() {
                    0 => words.say("Choose a file to see here what is in it").to_string(),
                    count => words.fill("{count} chosen", &[("count", &count.to_string())]),
                };
                return nothing(ui, lay, &text);
            };
            let (ink, quiet) = (ui.surface.text(), ui.surface.secondary());
            let facts = facts_of(&aside.entry, desktop);
            let (name, room) = (TextStyle::new(14.5).weight(Weight::Semibold), lay.wide() - 8.0);
            write(ui, lay.below(4.0).top(24.0), (4.0, room), &aside.entry.title, &name, ink);
            write(ui, lay.below(27.0).top(18.0), (4.0, room), &facts, &TextStyle::new(12.5), quiet);
            told_text(ui, "preview", lay.top(HEAD).area, &format!("{}, {facts}", aside.entry.title));
            let mut inside = lay.below(HEAD);
            if let Some(preview) = &mut aside.preview {
                if preview.is_picture {
                    // Then it is as large in a window of any height.
                    inside = inside.top(inside.wide());
                }
                self.show_inside(ui, inside, preview, desktop);
            } else if self.is_distant(&aside.entry.path) {
                nothing(ui, inside, desktop.words.say("It is on another computer. The space key shows it."));
            }
            let left = aside.since + PAUSE - now;
            if left > 0.0 {
                ui.ctx.request_repaint_after(Duration::from_secs_f64(left));
            }
            self.aside = Some(aside);
        });
    }
}

#[cfg(test)]
#[path = "aside_tests.rs"]
mod tests;
