//! The field in which a file gets another name, and what is said when something does not work.

use std::ffi::{OsStr, OsString};
use std::io::ErrorKind;
use std::time::Duration;

use alovira::access::{AccessNode, Role};
use alovira::text::TextAlign;
use alovira::{Rect, TextStyle, Ui, rect, vec2};
use plumora_base::complain;
use plumora_look::{Desktop, Field, layout, panel};

use super::deeds::Failure;
use super::files::{File, Kind};
use super::tile::name_top;
use plumora_files::{halves, is_name};

const TEXT: TextStyle = TextStyle::new(13.0).align(TextAlign::Center).max_lines(3);
const FIELD: (f32, f32) = (230.0, 34.0);
/// So long something is said, in seconds.
const SAID: f64 = 6.0;

pub struct Naming {
    /// Of the file, as it is now.
    pub name: OsString,
    field: Field,
    wrong: Option<ErrorKind>,
}

impl Naming {
    pub fn new(file: &File, time: f64) -> Self {
        let text = file.name.to_string_lossy();
        // The end stays as it is, unless somebody wants to change that.
        let stem = halves(OsStr::new(text.as_ref())).0.len();
        let mut field = Field::new(None, 255).with(&text, if file.kind == Kind::Folder { text.len() } else { stem });
        field.begin(time);
        Self { name: file.name.clone(), field, wrong: None }
    }

    pub fn text(&self) -> &str {
        self.field.text().trim()
    }

    /// Nothing if it stays as it was, and an error if no file can be called like this.
    pub fn wanted(&self) -> Option<Result<(), ()>> {
        let text = self.text();
        if text.is_empty() || text == self.name.to_string_lossy() {
            return None;
        }
        Some(is_name(text).then_some(()).ok_or(()))
    }

    pub fn set_wrong(&mut self, wrong: ErrorKind) {
        self.wrong = Some(wrong);
    }

    /// Below the icon in this cell.
    pub fn show(&mut self, ui: &mut Ui, cell: Rect, room: Rect, desktop: &Desktop) {
        let wide = FIELD.0.min(room.width() - 16.0);
        let left = (cell.center().x - wide / 2.0).min(room.max.x - wide - 8.0).max(room.min.x + 8.0);
        let place = rect(left.round(), name_top(cell), wide, FIELD.1);
        panel(ui, place, FIELD.1 / 2.0);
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
            say(ui, text, vec2(place.center().x, place.max.y + 8.0), room);
        }
    }
}

/// Something that is said for a while.
pub struct Notice {
    text: String,
    /// Since when it is seen.
    since: Option<f64>,
}

impl Notice {
    pub fn of(failure: &Failure, desktop: &Desktop) -> Self {
        let name = failure.name.to_string_lossy();
        complain!("plumora-desk: {name:?}: {}", failure.error);
        let name = [("name", name.as_ref())];
        let words = &desktop.words;
        let text = match failure.error.kind() {
            ErrorKind::AlreadyExists => words.fill("There is something else called “{name}” now", &name),
            ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem => {
                words.fill("You may not change “{name}”", &name)
            }
            _ => words.fill("“{name}” stays as it is: this did not work", &name),
        };
        Self { text, since: None }
    }

    pub fn not_opened(name: &OsStr, desktop: &Desktop) -> Self {
        let name = name.to_string_lossy();
        let text = desktop.words.fill("“{name}” could not be opened", &[("name", name.as_ref())]);
        Self { text, since: None }
    }

    /// Whether it is still to be seen.
    pub fn show(&mut self, ui: &mut Ui, room: Rect) -> bool {
        let now = ui.ctx.time();
        let left = *self.since.get_or_insert(now) + SAID - now;
        if left <= 0.0 {
            return false;
        }
        ui.ctx.request_repaint_after(Duration::from_secs_f64(left.clamp(0.01, SAID)));
        say(ui, &self.text, vec2(room.center().x, room.max.y - 70.0), room);
        true
    }
}

/// On a small panel, below this point.
fn say(ui: &mut Ui, text: &str, top: alovira::Vec2, room: Rect) {
    const PADDING: (f32, f32) = (14.0, 8.0);
    let most = (room.width() - 60.0).clamp(40.0, 360.0);
    let one = layout(ui, text, &TEXT.align(TextAlign::Start), None);
    let wide = one.size.x.ceil().min(most);
    let line = layout(ui, text, &TEXT, Some(wide));
    let size = vec2(wide + 2.0 * PADDING.0, line.size.y + 2.0 * PADDING.1);
    let left = (top.x - size.x / 2.0).min(room.max.x - size.x - 8.0).max(room.min.x + 8.0);
    let place = rect(left.round(), top.y.round(), size.x, size.y);
    panel(ui, place, 14.0);
    let ink = ui.surface.text();
    ui.painter().text(place.min + vec2(PADDING.0, PADDING.1), &line, ink);
    let id = ui.name(("said", text));
    ui.describe(|| AccessNode::new(id, Role::Label, place, text));
}
