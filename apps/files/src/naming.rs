//! The field in which a file gets another name.

use std::ffi::{OsStr, OsString};
use std::io::ErrorKind;

use alovira::{Rect, TextStyle, Ui, rect, vec2};
use plumora_files::{halves, is_name};
use plumora_look::{Desktop, Field, layout, panel, told_text};

use crate::entry::Entry;

const WIDE: f32 = 240.0;
const HIGH: f32 = 34.0;

pub struct Naming {
    pub key: OsString,
    pub name: OsString,
    field: Field,
    wrong: Option<ErrorKind>,
}

impl Naming {
    pub fn new(entry: &Entry, time: f64) -> Self {
        let text = entry.name.to_string_lossy();
        // The end stays as it is, unless somebody wants to change that.
        let stem = halves(OsStr::new(text.as_ref())).0.len();
        let mut field = Field::new(None, 255).with(&text, if entry.is_folder { text.len() } else { stem });
        field.begin(time);
        Self { key: entry.key.clone(), name: entry.name.clone(), field, wrong: None }
    }

    /// Nothing if it stays as it was, and an error if no file can be called like this.
    pub fn wanted(&self) -> Option<Result<OsString, ()>> {
        let text = self.field.text().trim();
        if text.is_empty() || text == self.name.to_string_lossy() {
            return None;
        }
        Some(is_name(text).then(|| text.into()).ok_or(()))
    }

    pub fn set_wrong(&mut self, wrong: ErrorKind) {
        self.wrong = Some(wrong);
    }

    /// In the middle of this place, and never out of the room.
    pub fn show(&mut self, ui: &mut Ui, at: Rect, room: Rect, desktop: &Desktop) {
        let wide = WIDE.max(at.width()).min(room.width() - 16.0);
        let left = (at.center().x - 0.5 * wide).min(room.max.x - wide - 8.0).max(room.min.x + 8.0);
        let top = (at.center().y - 0.5 * HIGH).min(room.max.y - HIGH - 4.0).max(room.min.y + 4.0);
        let place = rect(left.round(), top.round(), wide, HIGH);
        panel(ui, place, 0.5 * HIGH);
        let before = self.field.text().to_string();
        self.field.show(ui, place, desktop.words.say("Name"), desktop.words.is_from_right());
        if self.field.text() != before {
            self.wrong = None;
        }
        if let Some(wrong) = self.wrong {
            let text = match wrong {
                ErrorKind::AlreadyExists => desktop.words.say("Something else has this name already"),
                _ => desktop.words.say("No file can have this name"),
            };
            let line = layout(ui, text, &TextStyle::new(13.0).max_lines(2), Some(wide - 28.0));
            let below = place.max.y + 6.0 + line.size.y + 16.0 <= room.max.y;
            let top = if below { place.max.y + 6.0 } else { place.min.y - 22.0 - line.size.y };
            let said = rect(place.min.x, top, wide, line.size.y + 16.0);
            panel(ui, said, 14.0);
            let ink = ui.surface.text();
            ui.painter().text(said.min + vec2(14.0, 8.0), &line, ink);
            told_text(ui, "wrong name", said, text);
        }
    }
}
