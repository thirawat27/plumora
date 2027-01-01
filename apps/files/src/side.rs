//! The places at the side: the folders of the person, the trash, the drives, and the folders of other computers.

use std::path::Path;

use alovira::{Icon as Sign, Rect, TextStyle, Ui, Weight, vec2};
use plumora_look::{
    Desktop, Icon, Picture, button, ground, layout, picture, rolls, show_icon, told, told_heading, told_text,
};

use crate::does::Does;
use crate::drives::{Distant, Drive};
use crate::entry::Place;
use crate::lay::Lay;
use crate::small::{sign, size_text, write};
use crate::state::{Files, Goal};

pub const WIDE: f32 = 204.0;
/// Around the ground on which they lie.
const INSET: f32 = 8.0;
const ROW: f32 = 34.0;
const HEAD: f32 = 30.0;
const PAD: f32 = 12.0;
const ICON: f32 = 20.0;
const TEXT: TextStyle = TextStyle::new(13.5).max_lines(1);

const COMPUTER: Picture = picture!("icons", "computer");
const TRASH: Picture = picture!("icons", "trash");
const DISK: Picture = picture!("icons", "disk");
const STICK: Picture = picture!("icons", "disk-external");
const NETWORK: Picture = picture!("icons", "folder-network");

/// What one line shows.
struct Line<'a> {
    name: &'a str,
    note: &'a str,
    picture: Picture,
    is_on: bool,
    /// What can be done with it at its end.
    end: Option<(Sign, &'a str)>,
    is_busy: bool,
}

fn plain(name: &str, picture: Picture, is_on: bool) -> Line<'_> {
    Line { name, note: "", picture, is_on, end: None, is_busy: false }
}

impl Files {
    pub fn places(&mut self, ui: &mut Ui, lay: Lay, desktop: &mut Desktop) {
        let name = ui.name("places");
        let all = lay.part(INSET, lay.wide());
        let all = Rect::from_min_max(all.min, vec2(all.max.x, all.max.y - INSET));
        ground(ui, all);
        let inner = lay.with(all.shrink(4.0));
        let (area, scroll) =
            rolls(Rect::from_center_size(inner.area.center(), inner.area.size() - vec2(6.0, 0.0)), 7.0);
        ui.at(name, area, |ui| {
            ui.spacing = 0.0;
            scroll.id("places").show(ui, |ui| self.all_places(ui, lay.is_mirrored, desktop));
        });
    }

    fn all_places(&mut self, ui: &mut Ui, is_mirrored: bool, desktop: &mut Desktop) {
        let here = self.seen().place.clone();
        let is_here = |place: &Path| matches!(&here, Place::Folder(folder) if folder == place);
        let row = |ui: &mut Ui| Lay::new(ui.allocate(vec2(ui.available_width(), ROW)), is_mirrored);
        let mut does = None;
        let shortcuts = std::mem::take(&mut self.shortcuts);
        for shortcut in shortcuts.iter().filter(|it| it.place.is_dir()) {
            let (at, name) = (row(ui), shortcut.title(&desktop.words));
            if line(ui, at, &plain(&name, shortcut.picture, is_here(&shortcut.place))).0 {
                does = Some(Does::Go(shortcut.place.clone()));
            }
            self.goal(ui, at.area, Goal::Folder(shortcut.place.clone()));
        }
        self.shortcuts = shortcuts;
        let at = row(ui);
        if line(ui, at, &plain(desktop.words.say("Trash"), TRASH, here == Place::Trash)).0 {
            does = Some(Does::GoTrash);
        }
        self.goal(ui, at.area, Goal::Trash);

        head(ui, is_mirrored, desktop.words.say("Drives"));
        let at = row(ui);
        if line(ui, at, &plain(desktop.words.say("This computer"), COMPUTER, is_here("/".as_ref()))).0 {
            does = Some(Does::Go("/".into()));
        }
        for drive in self.world.drives.clone() {
            does = {
                let at = row(ui);
                self.drive_line(ui, at, &drive, &is_here, desktop).or(does)
            };
        }
        if self.world.is_deaf {
            let why = desktop.words.say("Other drives are not seen: UDisks2 is missing or does not run.");
            note(ui, is_mirrored, why);
        }

        head(ui, is_mirrored, desktop.words.say("Other computers"));
        for Distant { name, place } in self.world.distant.clone() {
            let at = row(ui);
            if line(ui, at, &plain(&name, NETWORK, is_here(&place))).0 {
                does = Some(Does::Go(place.clone()));
            }
            self.goal(ui, at.area, Goal::Folder(place));
        }
        let at = row(ui);
        let connect = desktop.words.say("Connect …");
        let response = button(ui, "connect", at.area.expand2(vec2(0.0, -1.0)), false);
        told(ui, &response, at.area, connect);
        let quiet = ui.surface.secondary();
        ui.painter().icon(at.part(PAD, PAD + ICON).center(), 16.0, Sign::Plus, quiet);
        write(ui, at, (PAD + ICON + 10.0, at.wide() - 2.0 * PAD - ICON - 10.0), connect, &TEXT, quiet);
        if response.clicked {
            does = Some(Does::Connect);
        }
        ui.space(10.0);
        if let Some(does) = does {
            let time = ui.ctx.time();
            ui.ctx.set_focus(None);
            self.does(does, time, desktop);
        }
    }

    fn drive_line(
        &mut self,
        ui: &mut Ui,
        at: Lay,
        drive: &Drive,
        is_here: &dyn Fn(&Path) -> bool,
        desktop: &Desktop,
    ) -> Option<Does> {
        let size = size_text(drive.size);
        let name = if drive.name.trim().is_empty() {
            desktop.words.fill("Drive with {size}", &[("size", &size)])
        } else {
            drive.name.clone()
        };
        let end = drive.place.is_some() && drive.is_removable;
        let is_busy = self.busy.contains(&drive.id);
        let shown = Line {
            name: &name,
            note: &size,
            picture: if drive.is_removable { STICK } else { DISK },
            is_on: drive.place.as_deref().is_some_and(is_here),
            end: end.then(|| (Sign::ArrowUp, desktop.words.say("Take away safely"))),
            is_busy,
        };
        let (opens, goes) = line(ui, at, &shown);
        if let Some(place) = &drive.place {
            self.goal(ui, at.area, Goal::Folder(place.clone()));
        }
        match &drive.place {
            _ if is_busy => None,
            Some(_) if goes => Some(Does::LetGo(drive.id.clone())),
            Some(place) if opens => Some(Does::Go(place.clone())),
            None if opens => Some(Does::OpenDrive(drive.id.clone())),
            _ => None,
        }
    }

    /// Files can be let go in this place.
    pub fn goal(&mut self, ui: &mut Ui, place: Rect, goal: Goal) {
        let seen = place.intersect(ui.clip());
        let is_over = self.over.is_some_and(|(x, y)| seen.contains(vec2(x, y)));
        if is_over && self.may_go_to(&goal) {
            let accent = ui.ctx.theme.accent;
            ui.painter().fill(place.shrink(1.0), 12.0, accent.alpha(0.16));
            ui.painter().stroke(place.shrink(1.0), 12.0, 1.5, accent.alpha(0.8));
        }
        self.goals.push((seen, goal));
    }
}

fn head(ui: &mut Ui, is_mirrored: bool, text: &str) {
    ui.space(8.0);
    let at = Lay::new(ui.allocate(vec2(ui.available_width(), HEAD)), is_mirrored);
    let (ink, style) = (ui.surface.secondary(), TextStyle::new(12.0).weight(Weight::Semibold));
    write(ui, at, (PAD, at.wide() - 2.0 * PAD), text, &style, ink);
    told_heading(ui, ("head", text), at.area, text);
}

fn note(ui: &mut Ui, is_mirrored: bool, text: &str) {
    let wide = ui.available_width() - 2.0 * PAD;
    let line = layout(ui, text, &TextStyle::new(12.0), Some(wide));
    let at = Lay::new(ui.allocate(vec2(ui.available_width(), line.size.y + 10.0)), is_mirrored);
    let ink = ui.surface.secondary();
    ui.painter().text(
        at.text(PAD, vec2(line.size.x.max(if is_mirrored { wide } else { 0.0 }), line.size.y)),
        &line,
        ink,
    );
    told_text(ui, ("note", text), at.area, text);
}

/// Whether it was clicked, and whether the button at its end was.
fn line(ui: &mut Ui, at: Lay, what: &Line<'_>) -> (bool, bool) {
    let place = at.area.expand2(vec2(0.0, -1.0));
    if what.is_on {
        let color = ui.ctx.theme.accent.fade(if ui.ctx.theme.dark { 0.45 } else { 0.14 });
        ui.painter().fill(place, 12.0, color);
    }
    let response = button(ui, ("place", what.name), place, false);
    told(ui, &response, place, what.name);
    let icon = Rect::from_center_size(at.part(PAD, PAD + ICON).center(), vec2(ICON, ICON));
    show_icon(ui, icon, &Icon::Drawing(what.picture));
    let begin = PAD + ICON + 10.0;
    let mut end = PAD;
    let mut goes = false;
    if let Some((icon, text)) = what.end {
        let place = at.at_end(4.0, 32.0);
        let place = Rect::from_center_size(place.center(), vec2(26.0, 26.0));
        goes = ui.keyed(what.name, |ui| sign(ui, place, icon, text, (false, !what.is_busy)).clicked).inner;
        end = 34.0;
    }
    let ink = if what.is_busy { ui.surface.secondary() } else { ui.surface.text() };
    let used = write(ui, at, (begin, at.wide() - begin - end), what.name, &TEXT, ink);
    if what.end.is_none() && !what.note.is_empty() && used + 70.0 < at.wide() - begin - end {
        let quiet = ui.surface.secondary();
        crate::small::write_end(ui, at, (PAD, 64.0), what.note, &TextStyle::new(12.0), quiet);
    }
    (response.clicked && !goes, goes)
}
