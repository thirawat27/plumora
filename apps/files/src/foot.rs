//! The bottom of the window: how much there is, what goes on right now, and what did not work.

use std::time::Duration;

use alovira::{Corners, Icon, Rect, TextStyle, Ui, rect, vec2};
use plumora_deeds::Progress;
use plumora_look::words::Words;
use plumora_look::{Desktop, ground, layout, panel, told_text};

use crate::entry::Place;
use crate::lay::Lay;
use crate::notice::name_of;
use crate::small::{sign, size_text, write, write_end};
use crate::state::Files;

pub const HIGH: f32 = 32.0;
const WORK: f32 = 54.0;
const PAD: f32 = 14.0;
/// What is over sooner is not shown, or something would flicker with every small thing.
const SOON: Duration = Duration::from_millis(400);
/// So long something is said, in seconds.
const SAID: f64 = 8.0;
const TEXT: TextStyle = TextStyle::new(12.5).max_lines(1);

impl Files {
    /// Those that are shown now.
    fn slow(&self) -> impl Iterator<Item = &crate::work::Work> {
        self.works.all.iter().filter(|work| work.began.elapsed() > SOON)
    }

    pub fn high_of_works(&self) -> f32 {
        // More of them would leave no room for the files.
        self.slow().count().min(3) as f32 * WORK
    }

    pub fn foot(&mut self, ui: &mut Ui, mut lay: Lay, desktop: &mut Desktop) {
        if !self.works.all.is_empty() {
            ui.ctx.request_repaint_after(SOON / 2);
        }
        for work in self.slow().take(3) {
            let own = lay.top(WORK);
            lay = lay.below(WORK);
            let place = own.part(4.0, own.wide() - 8.0).expand2(vec2(0.0, -3.0));
            ground(ui, place);
            let inner = own.with(place);
            let (progress, is_held) = (work.progress(), work.control.is_paused());
            let words = &desktop.words;
            ui.keyed(work.number, |ui| {
                let square =
                    |from: f32| Rect::from_center_size(inner.at_end(from, from + 32.0).center(), vec2(32.0, 32.0));
                if sign(ui, square(8.0), Icon::Close, words.say("Stop"), (false, true)).clicked {
                    work.control.stop();
                }
                let (icon, text) = if is_held { (Icon::Play, "Go on") } else { (Icon::Pause, "Pause") };
                if sign(ui, square(42.0), icon, words.say(text), (false, true)).clicked {
                    if is_held { work.control.go_on() } else { work.control.pause() }
                }
                show_progress(ui, inner.with(inner.part(PAD, inner.wide() - 82.0)), &progress, is_held, words);
            });
        }
        let quiet = ui.surface.secondary();
        let count = self.count(&desktop.words);
        let used = write(ui, lay, (PAD, lay.wide() - 2.0 * PAD), &count, &TEXT, quiet);
        told_text(ui, "count", lay.area, &count);
        if let Some(free) = self.free(&desktop.words).filter(|_| lay.wide() > used + 190.0) {
            write_end(ui, lay, (PAD, 150.0), &free, &TEXT, quiet);
        }
        self.say(ui, lay);
    }

    fn count(&self, words: &Words) -> String {
        let pane = self.seen();
        let taken = pane.taken();
        if taken.is_empty() {
            let count = [("count", &*pane.list.len().to_string())];
            return match (pane.list.len(), pane.is_busy) {
                (_, true) if matches!(pane.place, Place::Found(..)) => words.fill("{count} found so far …", &count),
                (1, _) => words.say("1 item").to_string(),
                _ => words.fill("{count} items", &count),
            };
        }
        let files = taken.iter().filter(|entry| !entry.is_folder);
        let (bytes, has_files) = files.fold((0, false), |(sum, _), entry| (sum + entry.size, true));
        let size = size_text(bytes);
        match taken.as_slice() {
            [only] if has_files => words.fill("“{name}”, {size}", &[("name", &only.title), ("size", &size)]),
            [only] => words.fill("“{name}”", &[("name", &only.title)]),
            all if has_files => {
                words.fill("{count} chosen, {size}", &[("count", &all.len().to_string()), ("size", &size)])
            }
            all => words.fill("{count} chosen", &[("count", &all.len().to_string())]),
        }
    }

    /// Only of this computer: another one might not answer.
    fn free(&self, words: &Words) -> Option<String> {
        let Place::Folder(folder) = &self.seen().place else { return None };
        if self.world.distant.iter().any(|it| folder.starts_with(&it.place)) {
            return None;
        }
        let disk = rustix::fs::statvfs(folder).ok()?;
        Some(words.fill("{size} free", &[("size", &size_text(disk.f_bavail.saturating_mul(disk.f_frsize)))]))
    }

    /// Above the foot, in the middle.
    fn say(&mut self, ui: &mut Ui, foot: Lay) {
        let now = ui.ctx.time();
        let Some(notice) = &mut self.notice else { return };
        let left = *notice.since.get_or_insert(now) + SAID - now;
        if left <= 0.0 {
            self.notice = None;
            return;
        }
        ui.ctx.request_repaint_after(Duration::from_secs_f64(left.max(0.01)));
        let most = (foot.wide() - 60.0).clamp(80.0, 460.0);
        let style = TextStyle::new(13.0).max_lines(4);
        let one = layout(ui, &notice.text, &style, None);
        let wide = one.size.x.ceil().min(most);
        let line = layout(ui, &notice.text, &style, Some(wide));
        let (size, middle) = (vec2(wide + 28.0, line.size.y + 18.0), foot.area.center().x);
        let place = rect((middle - 0.5 * size.x).round(), foot.area.max.y - HIGH - 10.0 - size.y, size.x, size.y);
        panel(ui, place, 14.0);
        let ink = ui.surface.text();
        ui.painter().text(place.min + vec2(14.0, 9.0), &line, ink);
        told_text(ui, "notice", place, &notice.text);
    }
}

fn show_progress(ui: &mut Ui, lay: Lay, progress: &Progress, is_held: bool, words: &Words) {
    let (ink, quiet, accent) = (ui.surface.text(), ui.surface.secondary(), ui.ctx.theme.accent);
    let name = name_of(&progress.path);
    let what = match (progress.path.as_os_str().is_empty(), progress.checks) {
        (true, _) => words.say("Begins …").to_string(),
        (_, true) => words.fill("Checks the copy of “{name}”", &[("name", &name)]),
        _ => name,
    };
    let mut more = Vec::new();
    if progress.all_bytes > 0 {
        let (done, all) = (size_text(progress.bytes), size_text(progress.all_bytes));
        more.push(words.fill("{done} of {all}", &[("done", &done), ("all", &all)]));
    } else if progress.all_files > 1 {
        let (done, all) = (progress.files.to_string(), progress.all_files.to_string());
        more.push(words.fill("{done} of {all}", &[("done", &done), ("all", &all)]));
    }
    if is_held {
        more.push(words.say("Paused").to_string());
    } else {
        if progress.speed > 1.0 {
            more.push(words.fill("{size}/s", &[("size", &size_text(progress.speed as u64))]));
        }
        more.extend(progress.left().map(|left| time_left(left, words)));
    }
    let more = more.join(" · ");
    let line = lay.top(28.0);
    let used = write_end(ui, line, (0.0, 0.6 * lay.wide()), &more, &TEXT, quiet);
    write(ui, line, (0.0, lay.wide() - used - 12.0), &what, &TextStyle::new(13.5), ink);
    let bar = lay.part(0.0, lay.wide());
    let bar = rect(bar.min.x, bar.max.y - 13.0, bar.width(), 5.0);
    ui.painter().fill(bar, Corners::Capsule, quiet.fade(0.25));
    let full = lay.with(bar);
    // Without a number there is no bar that could lie.
    if let Some(part) = progress.part() {
        ui.painter().fill(full.part(0.0, (full.wide() * part).max(5.0)), Corners::Capsule, accent);
    }
    told_text(ui, "progress", lay.area, &format!("{what}, {more}"));
}

fn time_left(left: Duration, words: &Words) -> String {
    let seconds = left.as_secs();
    match seconds {
        0..60 => words.fill("{count} s left", &[("count", &seconds.max(1).to_string())]),
        60..5400 => words.fill("{count} min left", &[("count", &seconds.div_ceil(60).to_string())]),
        _ => words.fill("{count} h left", &[("count", &seconds.div_ceil(3600).to_string())]),
    }
}
