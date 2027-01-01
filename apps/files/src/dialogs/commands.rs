//! The own commands, to add and to change them.

use alovira::input::Key;
use alovira::{Icon, Rect, TextField, Ui, vec2};
use plumora_base::complain;
use plumora_look::{Desktop, around, rolls};

use crate::commands::{Own, save};
use crate::ground::{LOW, choices, frame, say};
use crate::lay::Lay;
use crate::notice::Notice;
use crate::over::{Dialog, Edited};
use crate::small::{sign, word};
use crate::state::Files;

const ROW: f32 = 46.0;

impl Files {
    pub(super) fn edited(&mut self, ui: &mut Ui, whole: Lay, mut it: Edited, desktop: &Desktop) -> Option<Dialog> {
        let words = &desktop.words;
        let inner = frame(ui, whole, (640.0, 440.0), words.say("Own commands"));
        let text = "They stand in the menu of files. %F in a command stands for all files that are chosen, and %f for \
                    the first one.";
        let used = say(ui, inner, words.say(text));
        let is_field = ui.ctx.focus().is_none_or(|focus| it.fields.contains(&focus));
        let enter = is_field && ui.ctx.input.take_key(Key::Enter);
        let escape = ui.ctx.input.take_key(Key::Escape);
        let is_new = it.fields.is_empty();
        it.fields.clear();
        let list = inner.below(used + 12.0);
        let list = list.top(list.area.height() - LOW);
        let (mut gone, fields, all) = (None, &mut it.fields, &mut it.all);
        let id = ui.name("own");
        let (area, scroll) = rolls(list.area, 14.0);
        ui.at(id, area, |ui| {
            ui.spacing = 0.0;
            scroll.id("own").show(ui, |ui| {
                for (at, own) in all.iter_mut().enumerate() {
                    let row = Lay::new(ui.allocate(vec2(ui.available_width(), ROW)), whole.is_mirrored);
                    let names = [(0.0, 170.0), (180.0, row.wide() - 46.0)];
                    for ((from, to), (hint, text)) in names
                        .into_iter()
                        .zip([(words.say("Name"), &mut own.name), (words.say("Command"), &mut own.line)])
                    {
                        let place = row.part(from + 2.0, to);
                        let place = Rect::from_center_size(place.center(), vec2(place.width(), 36.0));
                        around(ui, place);
                        let id = ui.name(("own", at, hint));
                        let field = TextField::new(hint, text).name(hint).width(place.width()).max_length(2000);
                        fields.push(ui.at(id, place, |ui| ui.add(field)).inner.id);
                    }
                    let place = Rect::from_center_size(row.at_end(4.0, 36.0).center(), vec2(32.0, 32.0));
                    let text = words.say("Remove");
                    if ui.keyed(("gone", at), |ui| sign(ui, place, Icon::Trash, text, (false, true)).clicked).inner {
                        gone = Some(at);
                    }
                }
                let row = Lay::new(ui.allocate(vec2(ui.available_width(), ROW)), whole.is_mirrored);
                let text = words.say("Another command");
                let wide = crate::small::wide_of(ui, text);
                let place = row.part(2.0, 2.0 + wide);
                let place = Rect::from_center_size(place.center(), vec2(place.width(), 34.0));
                if word(ui, place, text, false) {
                    all.push(Own::default());
                }
            });
        });
        if let Some(gone) = gone {
            it.all.remove(gone);
        }
        if is_new {
            ui.ctx.set_focus(it.fields.first().copied());
        }
        let clicked = choices(ui, inner, &[words.say("Cancel"), words.say("Save")], true);
        if clicked == Some(1) || enter {
            it.all.retain(|own| !own.name.trim().is_empty() && !own.line.trim().is_empty());
            if let Err(error) = save(&it.all) {
                complain!("plumora-files: {error}");
                self.notice = Some(Notice::new(words.say("The commands could not be kept.")));
            }
            self.commands = it.all;
            return None;
        }
        (clicked.is_none() && !escape).then_some(Dialog::Commands(it))
    }
}
