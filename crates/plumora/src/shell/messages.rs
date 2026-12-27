//! The messages that went by, in the panel.

use super::*;
use crate::{notice, notices};
use std::path::PathBuf;

pub(super) struct Message {
    title: String,
    text: String,
    picture: Option<PathBuf>,
}

impl Shell {
    /// Whether messages wait without showing up.
    pub(super) fn set_quiet(&mut self, on: bool) {
        self.quiet = on;
        notices::set_quiet(on);
        if notices::is_old() {
            self.worker.tell("quiet", move || silence(on));
        }
    }

    /// Another program may have changed that.
    pub(super) fn ask_quiet(&mut self) {
        if !self.worker.is_busy("quiet") {
            self.worker.ask("quiet", is_quiet, |shell, quiet| shell.quiet = quiet);
        }
    }

    /// Whether there is something that nobody has read. Mako does not know what was read.
    pub(super) fn has_news(&self) -> bool {
        let is_new = self.notices.list.iter().any(|message| message.is_new);
        if notices::is_old() { !self.messages.is_empty() } else { is_new }
    }

    /// The last messages, the newest first, and a way back to the calendar.
    pub(super) fn read(&mut self, ui: &mut Ui, area: Rect, has_back: bool) {
        let (color, quiet) = (ui.surface.text(), ui.surface.secondary());
        let is_old = notices::is_old();
        if has_back {
            let back = self.turn(area, rect(area.min.x, area.min.y, 32.0, 32.0));
            let r = spot(ui, "back", back, false);
            named(ui, &r, self.say(Word::Back));
            let turned = self.language.starts_right();
            let icon = if turned { icons::CHEVRON_RIGHT } else { icons::CHEVRON_LEFT };
            ui.painter().icon(back.center(), 17.0, icon, color);
            if r.clicked {
                self.reading = false;
            }
        }
        let start = if has_back { 38.0 } else { 6.0 };
        let title = self.turn(area, rect(area.min.x + start, area.min.y, area.width() - 78.0 - start, 32.0));
        let bold = TextStyle::new(14.0).weight(Weight::Bold).max_lines(1);
        self.write(ui, title, self.say(Word::Messages), bold, color);
        self.drives_button(ui, self.turn(area, rect(area.max.x - 70.0, area.min.y, 32.0, 32.0)));
        let is_empty = if is_old { self.messages.is_empty() } else { self.notices.list.is_empty() };
        if !is_empty {
            let place = self.turn(area, rect(area.max.x - 34.0, area.min.y, 32.0, 32.0));
            let r = spot(ui, "clear", place, false);
            named(ui, &r, self.say(Word::RemoveAll));
            ui.painter().icon(place.center(), 17.0, icons::TRASH, color);
            if r.clicked {
                self.messages.clear();
                self.worker.forget("messages");
                self.notices.clear(None);
                // Mako has no other way to forget them.
                notices::tell_mako();
            }
        }

        let list = Rect::from_min_max(area.min + vec2(0.0, 38.0), area.max);
        if is_empty {
            let place = rect(list.min.x, list.min.y, list.width(), list.height().min(120.0));
            return write(ui, place, self.say(Word::NothingNew), TextStyle::new(13.0), quiet, 0.5);
        }
        if !is_old {
            return self.show_inbox(ui, list);
        }
        ui.at(Id::new("messages"), list, |ui| {
            roll(ui, &Scroll::vertical(), list.height(), |ui| {
                const ROW: f32 = 54.0;
                let high = ROW * self.messages.len() as f32;
                let place = ui.allocate(vec2(ui.available_width(), high));
                // The bar for scrolling stands beside them.
                let beside = if high > list.height() { 10.0 } else { 0.0 };
                let place = rect(place.min.x, place.min.y, place.width() - beside, high);
                for (index, message) in self.messages.iter().enumerate() {
                    let row = rect(place.min.x, place.min.y + ROW * index as f32, place.width(), ROW - 6.0);
                    let ground = ui.surface.fill().fade(0.6);
                    ui.painter().fill(row, 10.0, ground);
                    passage(ui, index, row);
                    let place = self.turn(row, rect(row.min.x + 10.0, row.min.y + 8.0, 32.0, 32.0));
                    if let Some(drawing) = message.picture.as_ref().and_then(|path| picture(ui, path)) {
                        ui.painter().image(place, 0.0, drawing);
                    }
                    let line = |top: f32| {
                        self.turn(row, rect(row.min.x + 52.0, row.min.y + top, row.width() - 64.0, 19.0))
                    };
                    let bold = TextStyle::new(13.0).weight(Weight::Bold).max_lines(1);
                    self.write(ui, line(5.0), &message.title, bold, color);
                    self.write(ui, line(24.0), &message.text, TextStyle::new(12.0).max_lines(1), quiet);
                }
            });
        });
    }
}

/// What mako has shown, the newest first.
pub(super) fn messages() -> Vec<Message> {
    if !notices::is_old() {
        return Vec::new();
    }
    let picture =
        |message: &serde_json::Value| Message { picture: notice::picture(message), ..plain(message) };
    notice::list("ListHistory").iter().map(picture).collect()
}

/// The words of a message, without the signs that programs may write into it.
fn plain(message: &serde_json::Value) -> Message {
    let text = |key: &str| {
        let text = notice::text(message, key);
        // Programs may make parts of it bold.
        let text = ["<b>", "</b>", "<i>", "</i>", "<u>", "</u>"]
            .iter()
            .fold(text.to_string(), |text, mark| text.replace(mark, ""));
        // The sign for `&` comes last, or it would make new ones.
        let text =
            [("&lt;", "<"), ("&gt;", ">"), ("&quot;", "\""), ("&apos;", "'"), ("&#39;", "'"), ("&amp;", "&")]
                .iter()
                .fold(text, |text, (code, sign)| text.replace(code, sign));
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    };
    Message { title: text("summary"), text: text("body"), picture: None }
}

/// For the worker: it waits until mako knows it.
pub(super) fn silence(on: bool) {
    apps::call(&["makoctl", "mode", if on { "-a" } else { "-r" }, "do-not-disturb"]);
}

pub(super) fn is_quiet() -> bool {
    if !notices::is_old() {
        return notices::is_quiet();
    }
    let output = std::process::Command::new("makoctl").arg("mode").output();
    output.is_ok_and(|output| {
        String::from_utf8_lossy(&output.stdout).lines().any(|mode| mode == "do-not-disturb")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_are_read() {
        let answer = r#"{"type":"aa{sv}","data":[[
            {"summary":{"type":"s","data":"สำรองแล้ว"},"body":{"type":"s","data":"<b>2</b>\nfiles &amp; more &quot;it&apos;s&#39;&quot; &amp;lt;"}},
            {"summary":{"type":"s","data":"Second"}}]]}"#;
        let messages = notice::read(answer.as_bytes()).iter().map(plain).collect::<Vec<_>>();
        assert_eq!(messages.len(), 2);
        assert_eq!(
            (messages[0].title.as_str(), messages[0].text.as_str()),
            ("สำรองแล้ว", "2 files & more \"it's'\" &lt;")
        );
        assert_eq!((messages[1].title.as_str(), messages[1].text.as_str()), ("Second", ""));
    }
}
