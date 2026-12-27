//! The messages in the panel, together for each program.

use super::letter::Look;
use super::*;
use crate::notices::Message as Notice;
use std::sync::Arc;

/// So many of a program are there before somebody wants to see all.
const FEW: usize = 2;

const HEAD: f32 = 34.0;
const MORE: f32 = 30.0;
const PADDING: f32 = 10.0;
const BETWEEN: f32 = 6.0;

/// The messages of one program, the newest first. The program with the newest one comes first.
fn groups(list: &[Arc<Notice>]) -> Vec<Vec<Arc<Notice>>> {
    let mut groups: Vec<Vec<Arc<Notice>>> = Vec::new();
    for message in list.iter().rev() {
        match groups.iter_mut().find(|group| group[0].sender.key == message.sender.key) {
            Some(group) => group.push(message.clone()),
            None => groups.push(vec![message.clone()]),
        }
    }
    groups
}

impl Shell {
    pub(super) fn show_inbox(&mut self, ui: &mut Ui, list: Rect) {
        // Whoever looks here has seen them.
        self.notices.see(None);
        // The bar for scrolling stands beside them.
        let width = list.width() - 10.0;
        let mut high = 0.0;
        let groups = groups(&self.notices.list);
        let groups: Vec<_> = groups
            .into_iter()
            .map(|group| {
                let is_open = self.unfolded.contains(&group[0].sender.key);
                let count = if is_open { group.len() } else { FEW };
                let looks: Vec<(f32, Look)> = group
                    .iter()
                    .take(count)
                    .map(|message| {
                        let look = Look::of(self, ui, message, width - 2.0 * PADDING, false);
                        (look.height() + 2.0 * PADDING, look)
                    })
                    .collect();
                high += HEAD + looks.iter().map(|(height, _)| height + BETWEEN).sum::<f32>();
                high += if group.len() > FEW { MORE + BETWEEN } else { 0.0 };
                (group, looks)
            })
            .collect();
        ui.at(Id::new("messages"), list, |ui| {
            roll(ui, &Scroll::vertical(), list.height(), |ui| {
                let place = ui.allocate(vec2(ui.available_width(), high));
                let mut top = place.min.y;
                for (group, looks) in groups {
                    self.show_group(ui, rect(place.min.x, top, width, HEAD), &group);
                    top += HEAD;
                    for (message, (height, look)) in group.iter().zip(looks) {
                        let row = rect(place.min.x, top, width, height);
                        ui.at(Id::new(("message", message.id)), row, |ui| {
                            self.show_in_list(ui, row, message, look)
                        });
                        top += height + BETWEEN;
                    }
                    if group.len() > FEW {
                        self.show_rest(ui, rect(place.min.x, top, width, MORE), &group);
                        top += MORE + BETWEEN;
                    }
                }
            });
        });
        // Their times become older.
        ui.ctx.request_repaint_after(Duration::from_secs(60));
    }

    /// The name of a program, and a button that removes all that it has sent.
    fn show_group(&mut self, ui: &mut Ui, row: Rect, group: &[Arc<Notice>]) {
        let sender = &group[0].sender;
        let (color, quiet) = (ui.surface.text(), ui.surface.secondary());
        let sign = self.turn(row, rect(row.min.x + 2.0, row.min.y + 7.0, 20.0, 20.0));
        match sender.logo.as_deref().and_then(|logo| picture(ui, logo)) {
            Some(logo) => ui.painter().image(sign, 0.0, logo),
            None => show_drawing(ui, sign, "message"),
        }
        let bold = TextStyle::new(13.0).weight(Weight::Bold).max_lines(1);
        let room = row.width() - 100.0;
        let wide = width_of(ui, &sender.name, &bold, room);
        let name = self.turn(row, rect(row.min.x + 30.0, row.min.y, room, HEAD));
        self.write(ui, name, &sender.name, bold, color);
        if group.len() > 1 {
            let text = badges::count_text(group.len() as u32);
            let place = self.turn(row, rect(row.min.x + 38.0 + wide, row.min.y + 8.0, 24.0, 18.0));
            let ground = ui.surface.strong_fill();
            ui.painter().fill(place, Corners::Capsule, ground);
            write(ui, place, &text, TextStyle::new(11.0).max_lines(1), quiet, 0.5);
        }
        let place = self.turn(row, rect(row.max.x - 30.0, row.min.y + 3.0, 28.0, 28.0));
        let r = spot(ui, ("clear", &sender.key), place, false);
        named(ui, &r, &format!("{}: {}", self.say(Word::RemoveAll), sender.name));
        ui.painter().icon(place.center(), 15.0, icons::TRASH, quiet);
        if std::mem::take(&mut self.popups.wants_first) {
            // The message is the next one. Only what Tab has reached shows that it has the keys.
            ui.ctx.set_focus(Some(r.id));
            self.popups.wants_tab = true;
        }
        if r.clicked {
            self.notices.clear(Some(&sender.key));
        }
    }

    fn show_in_list(&mut self, ui: &mut Ui, row: Rect, message: &Notice, look: Look) {
        let ground = ui.surface.fill().fade(0.6);
        ui.painter().fill(row, 12.0, ground);
        let r = spot(ui, "entry", row, false);
        named(ui, &r, &format!("{}. {}", message.title, message.text.text));
        let done = self.show_message(ui, row.shrink(PADDING), message, look, false);
        if done.is_closed || r.focused && ui.ctx.input.take_key(alovira::input::Key::Delete) {
            self.notices.dismiss(&[message.id]);
        } else if r.clicked && !done.is_used {
            self.open_message(message);
        }
    }

    /// Shows all messages of a program, or only the newest again.
    fn show_rest(&mut self, ui: &mut Ui, row: Rect, group: &[Arc<Notice>]) {
        let key = &group[0].sender.key;
        let is_open = self.unfolded.contains(key);
        let count = (group.len() - FEW).to_string();
        let text = self.say(Word::MoreMessages).replace("{}", &count);
        let r = spot(ui, ("rest", key), row, false);
        told::tell(ui, (r.id, r.rect), Role::Button, &text, |node| node.expanded(is_open));
        let accent = ui.ctx.theme.accent;
        let way = if is_open { icons::CHEVRON_UP } else { icons::CHEVRON_DOWN };
        if is_open {
            ui.painter().icon(row.center(), 16.0, way, accent);
        } else {
            let bold = TextStyle::new(12.5).weight(Weight::Bold).max_lines(1);
            let wide = width_of(ui, &text, &bold, row.width() - 40.0);
            let middle = Rect::from_center_size(row.center(), vec2(wide + 22.0, row.height()));
            let words = self.turn(middle, rect(middle.min.x, middle.min.y, wide, row.height()));
            write(ui, words, &text, bold, accent, 0.5);
            let sign = self.turn(middle, rect(middle.max.x - 16.0, middle.min.y, 16.0, row.height()));
            ui.painter().icon(sign.center(), 16.0, way, accent);
        }
        if r.clicked {
            if is_open {
                self.unfolded.retain(|known| known != key);
            } else {
                self.unfolded.push(key.clone());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notices::Sender;

    #[test]
    fn the_program_with_the_newest_message_comes_first() {
        let message = |id: u32, key: &str| {
            let sender = Sender { key: key.to_string(), ..Default::default() };
            Arc::new(Notice { id, sender, ..Default::default() })
        };
        let list = [message(1, "a"), message(2, "b"), message(3, "a"), message(4, "c"), message(5, "b")];
        let ids: Vec<Vec<u32>> =
            groups(&list).iter().map(|group| group.iter().map(|message| message.id).collect()).collect();
        assert_eq!(ids, [vec![5, 2], vec![4], vec![3, 1]]);
        assert!(groups(&[]).is_empty());
    }

    #[test]
    fn every_message_can_be_heard() {
        let message = |id: u32, title: &str| {
            let sender = Sender { key: "mail".into(), name: "Mail".into(), ..Default::default() };
            let text = crate::notices::Marked { text: "Text".into(), ..Default::default() };
            let (title, is_ready) = (title.to_string(), true);
            Arc::new(Notice { id, sender, title, text, is_ready, ..Default::default() })
        };
        let mut shell = Shell { reading: true, ..told::tests::desktop() };
        shell.notices.list = vec![message(1, "One"), message(2, "Two")];
        let parts = told::tests::go_through(&mut shell, View::Quick);
        assert!(told::tests::has(&parts, Role::Button, "Two. Text"));
        assert!(told::tests::has(&parts, Role::Button, "Remove all: Mail"));
    }
}
