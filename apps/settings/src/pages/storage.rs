//! How full the disks are, and with what.

use alovira::{Color, Corners, TextStyle, Ui, Widgets, rect, vec2};
use plumora_files::{Disk, disks, shown};
use plumora_look::layout;
use plumora_look::programs::{Role, Start, Target};
use plumora_look::words::to_say;

use crate::disks::Folders;
use crate::here::Here;
use crate::pages::{busy, cleaning};
use crate::rows::{amount, card, row};

const DISKS: &str = to_say("Disks");
const FOLDERS: &str = to_say("The largest folders of yours");

pub const FINDS: &[&str] = &[
    DISKS,
    FOLDERS,
    to_say("Free space"),
    cleaning::CLEANING,
    cleaning::TRASH,
    cleaning::DOWNLOADS,
    cleaning::KEPT,
    busy::BUSY,
];

/// More of them say nothing any more.
const MOST: usize = 8;

pub fn draw(ui: &mut Ui, here: &mut Here) {
    let now = ui.ctx.time();
    if here.computer.disks.as_ref().is_none_or(|(read, _)| now - read > 5.0) {
        here.computer.disks = Some((now, disks()));
    }
    let all = here.computer.disks.as_ref().map(|(_, all)| all.clone()).unwrap_or_default();
    let heading = here.say(DISKS);
    here.heading(ui, &heading);
    for disk in &all {
        ui.keyed(&disk.place, |ui| card(ui, here, |ui, here| one(ui, here, disk)));
    }
    cleaning::draw(ui, here);
    busy::draw(ui, here);
    let heading = here.say(FOLDERS);
    here.heading(ui, &heading);
    let counted = here.computer.folders.get_or_insert_with(Folders::count).now();
    card(ui, here, |ui, here| {
        for (folder, size) in counted.all.iter().take(MOST) {
            let name = folder.file_name().unwrap_or_default().to_string_lossy();
            ui.keyed(folder, |ui| {
                row(ui, here, &name, "", |ui, here| {
                    amount(ui, &shown(*size));
                    let open = here.say("Open");
                    if ui.button(&*open).clicked
                        && let Some(files) = here.desktop.programs.of_role(Role::Files)
                    {
                        let targets = [Target::File(folder.clone())];
                        plumora_look::start(files, &Start { targets: &targets, ..Start::default() });
                    }
                });
            });
        }
        if !counted.is_done {
            let name = here.say("Still counting …");
            row(ui, here, &name, "", |_, _| ());
        }
    });
    let wait = if counted.is_done { 5000 } else { 500 };
    ui.ctx.request_repaint_after(std::time::Duration::from_millis(wait));
}

fn one(ui: &mut Ui, here: &mut Here, disk: &Disk) {
    const BAR: f32 = 10.0;
    let is_home = std::env::var_os("HOME").is_some_and(|home| disk.place.starts_with("/home") || disk.place == *home);
    let name = match disk.place.to_str() {
        Some("/") => here.say("System"),
        _ if is_home => here.say("Home folder"),
        _ => disk.place.file_name().unwrap_or_default().to_string_lossy().into_owned(),
    };
    ui.space(12.0);
    let place = ui.allocate(vec2(ui.available_width(), 22.0));
    let free =
        here.fill("{free} of {size} free", &[("free", &shown(disk.size - disk.used)), ("size", &shown(disk.size))]);
    let name = layout(ui, &name, &TextStyle::new(14.5).max_lines(1), Some(0.5 * place.width()));
    let free = layout(ui, &free, &TextStyle::new(13.5).max_lines(1), None);
    let ink = [ui.surface.text(), ui.surface.secondary()];
    let (start, end) = (place.min.x, place.max.x);
    let lefts = if here.is_mirrored { [end - name.size.x, start] } else { [start, end - free.size.x] };
    for ((text, left), ink) in [name, free].iter().zip(lefts).zip(ink) {
        ui.painter().text(vec2(left, place.center().y - 0.5 * text.size.y), text, ink);
    }
    ui.space(6.0);
    let bar = ui.allocate(vec2(ui.available_width(), BAR));
    let fill = ui.surface.fill();
    ui.painter().fill(bar, Corners::Capsule, fill);
    let part = disk.used as f32 / disk.size as f32;
    let wide = (part * bar.width()).clamp(BAR, bar.width());
    let left = if here.is_mirrored { bar.max.x - wide } else { bar.min.x };
    let color = if part > 0.9 { Color::hex(0xD6_45_45) } else { ui.ctx.theme.accent };
    ui.painter().fill(rect(left, bar.min.y, wide, BAR), Corners::Capsule, color);
    ui.space(16.0);
}
