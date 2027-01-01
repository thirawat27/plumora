//! Opens files with another program than the usual one.

use alovira::input::Key;
use alovira::{Rect, TextStyle, Ui, vec2};
use plumora_base::complain;
use plumora_look::programs::choose_kind;
use plumora_look::{Desktop, button, ground, rolls, show_icon, told_choice};

use crate::ground::{LOW, check, choices, frame};
use crate::lay::Lay;
use crate::over::{Dialog, With};
use crate::small::write;
use crate::state::Files;

const ROW: f32 = 42.0;

impl Files {
    pub(super) fn with(&mut self, ui: &mut Ui, whole: Lay, mut it: With, desktop: &Desktop) -> Option<Dialog> {
        let words = &desktop.words;
        let inner = frame(ui, whole, (460.0, 500.0), words.say("Open with"));
        let all = it.programs(desktop);
        let input = &mut ui.ctx.input;
        let (enter, escape) = (input.take_key(Key::Enter), input.take_key(Key::Escape));
        let (up, down) = (input.take_key(Key::Up), input.take_key(Key::Down));
        let mut at: usize =
            it.marked.as_ref().and_then(|id| all.iter().position(|program| program.id == *id)).unwrap_or(0);
        if up || down {
            at = if down { (at + 1).min(all.len().saturating_sub(1)) } else { at.saturating_sub(1) };
        }
        it.marked = all.get(at).map(|program| program.id.clone());
        it.field.show(ui, inner.top(36.0).area, words.say("Find a program"), whole.is_mirrored);
        let list = inner.below(46.0);
        let list = list.top(list.area.height() - LOW - 36.0);
        ground(ui, list.area);
        let (name, mut opens) = (ui.name("programs"), None);
        let (area, scroll) = rolls(list.area.shrink(10.0), 10.0);
        ui.at(name, area, |ui| {
            ui.spacing = 0.0;
            let scroll = || scroll.clone().id("programs");
            if up || down {
                let (now, top) = (scroll().offset(ui).y, at as f32 * ROW);
                let seen = top.min(now.max(top + ROW - ui.area().height())).max(0.0);
                scroll().scroll_to(ui, vec2(0.0, seen));
            }
            scroll().show_rows(ui, ROW, all.len(), |ui, seen| {
                for program in &all[seen] {
                    let row = Lay::new(ui.allocate(vec2(ui.available_width(), ROW)), whole.is_mirrored);
                    let is_marked = it.marked.as_ref() == Some(&program.id);
                    let response = button(ui, &program.id, row.area.shrink(1.0), is_marked);
                    told_choice(ui, &response, row.area, &program.name, is_marked);
                    let icon = Rect::from_center_size(row.part(10.0, 38.0).center(), vec2(28.0, 28.0));
                    let pixels = (28.0 * ui.ctx.pixels_per_point()).round() as u32;
                    show_icon(ui, icon, &desktop.programs.icon(program, pixels));
                    let ink = ui.surface.text();
                    write(ui, row, (48.0, row.wide() - 58.0), &program.name, &TextStyle::new(14.0), ink);
                    if response.clicked {
                        it.marked = Some(program.id.clone());
                    }
                    if response.double_clicked {
                        opens = Some(program.id.clone());
                    }
                }
            });
        });
        let row = inner.below(46.0 + list.area.height() + 4.0).top(30.0);
        let text = words.fill("Always for this kind: {name}", &[("name", &it.kind.name)]);
        if check(ui, row, &text, it.is_for_all) {
            it.is_for_all = !it.is_for_all;
        }
        let clicked = choices(ui, inner, &[words.say("Cancel"), words.say("Open")], it.marked.is_some());
        let opens = opens.or_else(|| it.marked.clone().filter(|_| clicked == Some(1) || enter));
        if let Some(id) = opens {
            if it.is_for_all
                && let Err(error) = choose_kind(&it.kind.id, &id)
            {
                complain!("plumora-files: {error}");
            }
            self.start_with(&id, it.paths, desktop);
            return None;
        }
        (clicked.is_none() && !escape).then_some(Dialog::With(it))
    }
}
