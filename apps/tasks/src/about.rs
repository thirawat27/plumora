//! Everything about one process, over the rest of the window.

use std::time::SystemTime;

use alovira::input::Key as Press;
use alovira::{Color, Rect, Sense, TextStyle, Ui, Weight, rect, vec2};
use plumora_busy::{About as Known, Process};
use plumora_files::shown;
use plumora_look::words::{Words, at, now, to_say};
use plumora_look::{
    Desktop, GROUND, button, hours, layout, layout_line, panel, rolls, show_icon, told, told_heading, told_text,
};

use crate::lay::{Lay, write};
use crate::list::{drawing, rank_name, state_name};
use crate::rows::{Row, long};

const WIDE: f32 = 600.0;
const HIGHEST: f32 = 560.0;
const PAD: f32 = 20.0;
const HEAD: f32 = 62.0;
const LOW: f32 = 64.0;
const BUTTON: f32 = 36.0;
const ICON: f32 = 32.0;
const TITLE: TextStyle = TextStyle::new(17.0).weight(Weight::Bold);
const NAME: TextStyle = TextStyle::new(13.0).max_lines(2);
const VALUE: TextStyle = TextStyle::new(13.5).max_lines(8);
const WORD: TextStyle = TextStyle::new(14.0);

pub struct About {
    /// As it was in the list.
    pub row: Row,
    /// Of a program the one that has started the others.
    pub process: Process,
    /// How many it has.
    pub count: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Close,
    Copy,
}

impl About {
    /// `known` is nothing until somebody has looked, and has nothing in it if it has ended. `user` is its name.
    pub fn show(&self, ui: &mut Ui, known: Option<Option<&Known>>, user: &str, desktop: &Desktop) -> Option<Answer> {
        let words = &desktop.words;
        let whole = ui.area();
        // Nothing below it hears a click.
        let id = ui.name("below");
        ui.interact(id, whole, Sense::Drag);
        ui.painter().fill(whole, 16.0, Color::BLACK.fade(0.28));
        let facts = match known {
            Some(Some(known)) => facts(known, self.count, user, desktop),
            _ => Vec::new(),
        };
        let size = vec2(WIDE.min(whole.width() - 24.0), HIGHEST.min(whole.height() - 24.0));
        let place = Rect::from_center_size(whole.center(), size);
        let place = rect(place.min.x.round(), place.min.y.round(), size.x, size.y);
        panel(ui, place, 18.0);
        // The panel lets light through, and the list below it would disturb.
        let ground = ui.ctx.theme.color(&GROUND);
        ui.painter().fill(place, 18.0, ground);
        let inner = Lay::new(place, words.is_from_right()).without(PAD);
        let head = inner.line(6.0, HEAD - 6.0);
        let icon = Rect::from_center_size(head.part(0.0, ICON).area.center(), vec2(ICON, ICON));
        let drawing = drawing(&self.row, (ICON * ui.ctx.pixels_per_point()).ceil() as u32, desktop);
        show_icon(ui, icon, &drawing);
        let ink = ui.surface.text();
        write(ui, head.part(ICON + 12.0, head.wide()), &self.row.name, &TITLE, ink);
        told_heading(ui, "title", head.area, &self.row.name);
        let low = size.y - LOW;
        let middle = inner.line(HEAD, low - HEAD);
        if matches!(known, Some(None)) {
            let said = words.say("It has ended.");
            let faint = ui.surface.secondary();
            write(ui, middle.line(0.0, 30.0), said, &WORD, faint);
            told_text(ui, "ended", middle.area, said);
        }
        let by = crate::sensors::moved(ui);
        let (area, scroll) = rolls(middle.area, PAD - 4.0);
        let name = ui.name("facts");
        ui.at(name, area, |ui| {
            if by != 0.0 {
                let now = scroll.offset(ui);
                scroll.scroll_to(ui, now + vec2(0.0, by));
            }
            scroll.show(ui, |ui| {
                let top = ui.cursor();
                let lay = middle.with(rect(top.x, top.y, ui.available_width(), 0.0));
                let high = lines(ui, lay, &facts);
                ui.allocate(vec2(lay.wide(), high));
            });
        });
        self.buttons(ui, inner.line(low + 0.5 * (LOW - BUTTON), BUTTON), words)
    }

    fn buttons(&self, ui: &mut Ui, row: Lay, words: &Words) -> Option<Answer> {
        let mut answer = ui.ctx.input.take_key(Press::Escape).then_some(Answer::Close);
        if !self.process.words.is_empty() && ui.ctx.input.take_shortcut('c') {
            answer = Some(Answer::Copy);
        }
        let all = [(to_say("Close"), Answer::Close, true), (to_say("Copy the command line"), Answer::Copy, false)];
        let mut from = 0.0;
        for (text, does, is_main) in all {
            if does == Answer::Copy && self.process.words.is_empty() {
                continue;
            }
            let text = words.say(text);
            let line = layout_line(ui, text, &WORD, 0.6 * row.wide());
            let wide = (line.size.x + 32.0).max(76.0).ceil();
            let place = row.at_end(from, from + wide).area;
            from += wide + 8.0;
            let (color, ink) =
                if is_main { (ui.ctx.theme.accent, Color::WHITE) } else { (ui.surface.fill(), ui.surface.text()) };
            ui.painter().fill(place, 12.0, color);
            let response = button(ui, ("word", text), place, false);
            told(ui, &response, place, text);
            ui.painter().text_centered(place, &line, ink, 1.0);
            if response.clicked {
                answer = Some(does);
            }
        }
        // Without a button that has the focus it belongs to the whole question.
        let enter = ui.ctx.focus().is_none() && ui.ctx.input.take_key(Press::Enter);
        answer.or(enter.then_some(Answer::Close))
    }
}

/// Draws them one below the other, and says how high they are.
fn lines(ui: &mut Ui, lay: Lay, facts: &[(String, String)]) -> f32 {
    let (ink, faint) = (ui.surface.text(), ui.surface.secondary());
    let names = (0.3 * lay.wide()).clamp(110.0, 170.0);
    let mut top = 0.0;
    for (number, (name, value)) in facts.iter().enumerate() {
        let title = layout(ui, name, &NAME, Some(names - 12.0));
        // A path is often longer than a line, and shows its end as well.
        let text = layout(ui, value, &VALUE, Some(lay.wide() - names));
        let high = title.size.y.max(text.size.y) + 12.0;
        let row = lay.line(top, high);
        if number > 0 {
            let color = ui.surface.separator();
            ui.painter().fill(rect(row.area.min.x, row.area.min.y, row.wide(), 1.0), 0.0, color);
        }
        for (part, text, ink) in [(row.part(0.0, names), &title, faint), (row.part(names, row.wide()), &text, ink)] {
            let left = if row.is_mirrored { part.area.max.x - text.size.x } else { part.area.min.x };
            ui.painter().text(vec2(left.round(), part.area.min.y + 6.0), text, ink);
        }
        told_text(ui, ("fact", number), row.area, &format!("{name}: {value}"));
        top += high;
    }
    top
}

/// What is known of it, with a name for each. What only its owner may know is missing.
fn facts(known: &Known, count: usize, user: &str, desktop: &Desktop) -> Vec<(String, String)> {
    let words = &desktop.words;
    let process = &known.process;
    let mut all = Vec::new();
    let mut add = |name: &str, value: Option<String>| {
        if let Some(value) = value.filter(|value| !value.is_empty()) {
            all.push((words.say(name).to_string(), value));
        }
    };
    add(to_say("Processes"), (count > 1).then(|| count.to_string()));
    add(to_say("Number"), Some(process.id.to_string()));
    add(to_say("Command line"), Some(process.words.join(" ")));
    add(to_say("File"), Some(process.file.clone()));
    add(to_say("Folder"), known.folder.clone());
    add(to_say("Started by"), known.parent.as_ref().map(|name| format!("{name} · {}", process.parent)));
    add(to_say("User"), Some(user.to_string()));
    add(to_say("Began"), known.began.and_then(|began| time(began, desktop)));
    add(to_say("State"), Some(words.say(state_name(process.state)).into()));
    add(to_say("Priority"), Some(format!("{} ({})", words.say(rank_name(process.nice)), process.nice)));
    add(to_say("Threads"), Some(process.threads.to_string()));
    add(to_say("Time used"), Some(long(process.worked(), words)));
    add(to_say("Open files"), known.files.map(|files| files.to_string()));
    match known.memory {
        Some(memory) => {
            add(to_say("Memory of its own"), Some(shown(memory.own)));
            add(to_say("Shared with others"), Some(shown(memory.shared)));
            add(to_say("Moved out of the memory"), (memory.swapped > 0).then(|| shown(memory.swapped)));
        }
        None => add(to_say("Memory"), Some(shown(process.memory))),
    }
    add(to_say("Read from the disks"), process.disk.map(|disk| shown(disk.0)));
    add(to_say("Written to the disks"), process.disk.map(|disk| shown(disk.1)));
    add(to_say("Group"), known.group.clone().filter(|group| group != "/"));
    all
}

fn time(began: SystemTime, desktop: &Desktop) -> Option<String> {
    let words = &desktop.words;
    let seconds = began.duration_since(SystemTime::UNIX_EPOCH).ok()?.as_secs();
    let (began, today) = (at(seconds.try_into().ok()?)?, now().date());
    let time = words.time(began.time(), hours(&desktop.settings, words), false);
    if began.date() == today {
        return Some(time);
    }
    Some(words.fill("{day}, {time}", &[("day", &words.near(began.date(), today)), ("time", &time)]))
}

#[cfg(test)]
mod tests {
    use plumora_busy::{About as Known, Process, Split};
    use plumora_look::Desktop;
    use plumora_look::words::{Language, Words};

    use super::facts;

    #[test]
    fn what_nobody_knows_is_left_out() {
        let mut desktop = Desktop::new(&[]);
        desktop.words = Words::of(Language::from_locale("C"));
        let process = Process { id: 7, threads: 2, memory: 3_000_000, ..Process::default() };
        let known = Known { process, group: Some("/".into()), ..Known::default() };
        let names = |known: &Known, count| -> Vec<String> {
            facts(known, count, "emma", &desktop).into_iter().map(|(name, _)| name).collect()
        };
        assert_eq!(names(&known, 1), ["Number", "User", "State", "Priority", "Threads", "Time used", "Memory"]);
        let memory = Some(Split { own: 1, shared: 1, swapped: 0 });
        let more = Known { parent: Some("sh".into()), files: Some(3), memory, ..known };
        let names = names(&more, 4);
        assert_eq!(names[0], "Processes");
        for name in ["Started by", "Open files", "Memory of its own", "Shared with others"] {
            assert!(names.iter().any(|known| known == name), "{name}");
        }
        assert!(!names.iter().any(|name| name == "Moved out of the memory"));
    }
}
