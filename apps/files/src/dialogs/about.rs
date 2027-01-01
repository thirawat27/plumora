//! What a file is: its kind, its size, its times, and who may do what with it.

use std::fs;
use std::os::unix::fs::PermissionsExt;

use alovira::{Rect, TextStyle, Ui, rect, vec2};
use plumora_base::{User, complain};
use plumora_look::files::{FOLDER, of_file};
use plumora_look::words::to_say;
use plumora_look::{Desktop, Icon, button, ground, show_icon, told_text};

use crate::ground::{choices, frame, keys};
use crate::lay::Lay;
use crate::notice::{Notice, name_of, why};
use crate::over::{About, Dialog, Is, look};
use crate::show::time_text;
use crate::small::{size_text, write};
use crate::state::Files;

const ROW: f32 = 27.0;
/// The card of the rights.
const RIGHT: f32 = ROW * 4.0 + 12.0;
const TEXT: TextStyle = TextStyle::new(13.5);

/// What may be done with a file, and the same with a folder.
const RIGHTS: [(u32, &str, &str); 3] = [
    (4, to_say("Read it"), to_say("See what is in it")),
    (2, to_say("Change it"), to_say("Change what is in it")),
    (1, to_say("Run it as a program"), to_say("Go into it")),
];

impl Files {
    pub(super) fn about(&mut self, ui: &mut Ui, whole: Lay, mut it: Box<About>, desktop: &Desktop) -> Option<Dialog> {
        let words = &desktop.words;
        // What the lines and the rights below them need.
        let high = match &it.is {
            Some(is) if is.leads_to.is_some() => 60.0 + 7.0 * ROW,
            Some(is) => 60.0 + (if is.is_folder { 6.0 } else { 5.0 }) * ROW + 10.0 + RIGHT,
            None => 60.0 + 2.0 * ROW,
        };
        let high = crate::ground::TITLE + high + 8.0 + crate::ground::LOW;
        let inner = frame(ui, whole, (500.0, high), words.say("Properties"));
        let name = match it.paths.as_slice() {
            [only] => name_of(only),
            all => words.fill("{count} files and folders", &[("count", &all.len().to_string())]),
        };
        let drawing = match &it.is {
            Some(is) if !is.is_folder => of_file(&it.paths[0]),
            _ => FOLDER,
        };
        let head = inner.top(52.0);
        let icon = Rect::from_center_size(head.part(0.0, 48.0).center(), vec2(48.0, 48.0));
        show_icon(ui, icon, &Icon::Drawing(drawing));
        let ink = ui.surface.text();
        write(ui, head, (60.0, head.wide() - 60.0), &name, &TextStyle::new(16.0), ink);
        told_text(ui, "about name", head.area, &name);

        let mut facts: Vec<(&str, String)> = Vec::new();
        if let Some(is) = &it.is {
            // For this kind many languages have no word of their own among the kinds.
            let kind =
                if is.is_folder { Some(words.say(to_say("Folder")).to_string()) } else { it.kind.look().cloned() };
            facts.push((words.say("Kind"), kind.unwrap_or_else(|| "…".into())));
        }
        let sum = it.sum.look().copied();
        let size = sum.map_or_else(
            || "…".into(),
            |(sum, is_whole)| {
                let size = size_text(sum.bytes);
                let exact = words.fill("{size} ({count} bytes)", &[("size", &size), ("count", &sum.bytes.to_string())]);
                // Of a few bytes the size says the number itself.
                match is_whole {
                    true if sum.bytes < 1000 => size,
                    true => exact,
                    false => format!("{size} …"),
                }
            },
        );
        facts.push((words.say("Size"), size));
        if it.is.as_ref().is_none_or(|is| is.is_folder)
            && let Some((sum, _)) = sum
        {
            // The folder itself is not in it.
            let folders = sum.folders.saturating_sub(it.paths.len() as u64).to_string();
            let inside = [("files", &*sum.files.to_string()), ("folders", &*folders)];
            facts.push((words.say("In it"), words.fill("Files: {files}, folders: {folders}", &inside)));
        }
        if let Some(is) = &it.is {
            let time = is.time.map(|time| time_text(time, desktop)).unwrap_or_default();
            facts.push((words.say("Last change"), time));
            let folder = it.paths[0].parent().map(|folder| plumora_files::title(folder.as_os_str()));
            facts.push((words.say("Where it is"), folder.unwrap_or_default()));
            if let Some(to) = &is.leads_to {
                facts.push((words.say("Leads to"), plumora_files::title(to.as_os_str())));
            }
            let owner = User::of(is.user).map_or_else(|| is.user.to_string(), |user| user.name);
            facts.push((words.say("Belongs to"), owner));
        }
        let quiet = ui.surface.secondary();
        let mut rest = inner.below(60.0);
        for (name, value) in &facts {
            let row = rest.top(ROW);
            write(ui, row, (0.0, 130.0), name, &TEXT, quiet);
            write(ui, row, (140.0, row.wide() - 140.0), value, &TEXT, ink);
            told_text(ui, ("fact", name), row.area, &format!("{name}: {value}"));
            rest = rest.below(ROW);
        }
        if let Some(is) = it.is.as_mut().filter(|is| is.leads_to.is_none()) {
            let wanted = rights(ui, rest.below(10.0), is, desktop);
            if let Some(mode) = wanted {
                match fs::set_permissions(&it.paths[0], fs::Permissions::from_mode(mode & 0o7777)) {
                    Ok(()) => it.is = look(&it.paths[0]),
                    Err(error) => {
                        complain!("plumora-files: {error}");
                        self.notice = Some(Notice::new(why(error.kind(), &error.to_string(), words)));
                    }
                }
            }
        }
        let (enter, escape) = keys(ui);
        let clicked = choices(ui, inner, &[words.say("Close")], true);
        (clicked.is_none() && !enter && !escape).then_some(Dialog::About(it))
    }
}

/// Who may do what. Says what the rights are to be when one is clicked.
fn rights(ui: &mut Ui, lay: Lay, is: &Is, desktop: &Desktop) -> Option<u32> {
    const WHO: [(&str, u32); 3] = [(to_say("Owner"), 6), (to_say("Group"), 3), (to_say("Others"), 0)];
    const CELL: f32 = 68.0;
    let words = &desktop.words;
    // Only its owner may change them, and the one who may do everything.
    let own = User::own_number();
    let can = own == is.user || own == 0;
    let card = lay.top(RIGHT);
    ground(ui, card.area);
    let inner = card.with(rect(card.area.min.x, card.area.min.y + 6.0, card.wide(), RIGHT - 12.0));
    let (ink, quiet) = (ui.surface.text(), ui.surface.secondary());
    for (at, (who, _)) in WHO.iter().enumerate() {
        let from = 10.0 + (2 - at) as f32 * CELL;
        let part = inner.top(ROW);
        let part = part.with(part.at_end(from, from + CELL));
        let line = plumora_look::layout_line(ui, words.say(who), &TextStyle::new(12.0), CELL - 4.0);
        let middle = 0.5 * (part.wide() - line.size.x);
        ui.painter().text(part.text(middle, line.size), &line, quiet);
    }
    let mut wanted = None;
    for (at, (bit, file, folder)) in RIGHTS.iter().enumerate() {
        let row = inner.below((at + 1) as f32 * ROW).top(ROW);
        let text = words.say(if is.is_folder { folder } else { file });
        write(ui, row, (14.0, row.wide() - 3.0 * CELL - 30.0), text, &TEXT, ink);
        for (column, (who, shift)) in WHO.iter().enumerate() {
            let from = 10.0 + (2 - column) as f32 * CELL;
            let place = Rect::from_center_size(row.at_end(from, from + CELL).center(), vec2(30.0, 24.0));
            let mask = bit << shift;
            let is_on = is.mode & mask != 0;
            let response = ui.enabled(can, |ui| {
                let response = button(ui, ("right", at, column), place, false);
                let square = Rect::from_center_size(place.center(), vec2(17.0, 17.0));
                let (accent, ink) = (ui.ctx.theme.accent, ui.surface.text());
                if is_on {
                    ui.painter().fill(square, 5.0, accent);
                    ui.painter().icon(square.center(), 11.0, alovira::Icon::Check, alovira::Color::WHITE);
                } else {
                    ui.painter().stroke(square, 5.0, 1.3, ink.fade(0.5));
                }
                response
            });
            let name = format!("{}: {text}", words.say(who));
            ui.describe(|| {
                alovira::access::AccessNode::new(response.id, alovira::access::Role::CheckBox, place, &name)
                    .toggled(is_on)
                    .disabled(!can)
            });
            if response.clicked && can {
                wanted = Some(is.mode ^ mask);
            }
        }
    }
    wanted
}
