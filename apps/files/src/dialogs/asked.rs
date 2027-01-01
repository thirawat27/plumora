//! Questions of a work that goes on: a name is taken already, or something does not work.

use std::io::ErrorKind;
use std::path::PathBuf;

use alovira::{Rect, TextStyle, Ui, Weight, rect, vec2};
use plumora_deeds::{Answer, Choice, There};
use plumora_look::files::{FOLDER, of_file};
use plumora_look::{Desktop, Icon, Seen, ground, show_icon};

use crate::ground::{PAD, check, choices, frame, keys, say};
use crate::lay::Lay;
use crate::notice::{name_of, why};
use crate::show::time_text;
use crate::small::{size_text, write};
use crate::state::Files;
use crate::work::{Question, Reply};

const SIDE: f32 = 82.0;

enum Asks {
    Conflict { new: There, old: There, joins: bool },
    Trouble { path: PathBuf, kind: ErrorKind, text: String, is_early: bool },
}

impl Files {
    pub(super) fn asked(&mut self, ui: &mut Ui, whole: Lay, at: usize, desktop: &Desktop) {
        let asks = self.works.all[at].question(|question| match question {
            Question::Conflict(it) => Asks::Conflict { new: it.new.clone(), old: it.old.clone(), joins: it.joins() },
            Question::Trouble { path, kind, text, is_early } => {
                Asks::Trouble { path: path.clone(), kind: *kind, text: text.clone(), is_early: *is_early }
            }
        });
        let number = self.works.all[at].number;
        let id = ui.name(("asked", number));
        let reply = ui.at(id, whole.area, |ui| match asks? {
            Asks::Conflict { new, old, joins } => self.conflict(ui, whole, (&new, &old), joins, desktop),
            Asks::Trouble { path, kind, text, is_early } => {
                let words = &desktop.words;
                let why = why(kind, &text, words);
                let text = if is_early {
                    words
                        .say("There seems to be too little room on the disk for all of it. Nothing has begun.")
                        .to_string()
                } else {
                    let name = name_of(&path);
                    words.fill("“{name}”: {why} The original is where it was.", &[("name", &name), ("why", &why)])
                };
                let inner = frame(ui, whole, (480.0, 200.0), words.say("This does not work"));
                say(ui, inner, &text);
                let (enter, escape) = keys(ui);
                let (names, replies): (Vec<&str>, Vec<Choice>) = if is_early {
                    let names = [words.say("Stop"), words.say("Try it all the same")];
                    (names.to_vec(), vec![Choice::Stop, Choice::Skip])
                } else {
                    let names =
                        [words.say("Stop"), words.say("Leave all out"), words.say("Leave out"), words.say("Try again")];
                    (names.to_vec(), vec![Choice::Stop, Choice::SkipAll, Choice::Skip, Choice::Again])
                };
                let clicked = choices(ui, inner, &names, true);
                let last = names.len() - 1;
                let chosen = clicked.or(escape.then_some(0)).or(enter.then_some(last))?;
                Some(Reply::Trouble(replies[chosen]))
            }
        });
        if let Some(reply) = reply.inner {
            self.works.all[at].reply(reply);
            self.for_all = false;
            ui.ctx.set_focus(None);
            ui.ctx.request_repaint();
        }
    }

    fn conflict(
        &mut self,
        ui: &mut Ui,
        whole: Lay,
        (new, old): (&There, &There),
        joins: bool,
        desktop: &Desktop,
    ) -> Option<Reply> {
        let words = &desktop.words;
        let name = name_of(&old.path);
        let title = words.fill("“{name}” is there already", &[("name", &name)]);
        let inner = frame(ui, whole, (560.0, 352.0), &title);
        let text = if joins {
            words.say("Both folders can come together. What has the same name in them is asked for again.")
        } else {
            words.say("What is replaced goes into the trash.")
        };
        let used = say(ui, inner, text);
        let mut rest = inner.below(used + 12.0);
        for (there, text) in [(old, words.say("There already")), (new, words.say("New"))] {
            let row = rest.top(SIDE - 8.0);
            self.there(ui, row, there, text, desktop);
            rest = rest.below(SIDE);
        }
        let row = rest.top(32.0);
        self.for_all ^= check(ui, row, words.say("For all others as well"), self.for_all);
        let (enter, escape) = keys(ui);
        let replace = if joins { words.say("Bring together") } else { words.say("Replace") };
        let names = [words.say("Stop"), words.say("Leave out"), replace, words.say("Keep both")];
        let clicked = choices(ui, inner, &names, true);
        let answers = [Answer::Stop, Answer::Skip, Answer::Replace, Answer::KeepBoth];
        // The main one is what never takes anything away.
        let chosen = clicked.or(escape.then_some(0)).or(enter.then_some(3))?;
        Some(Reply::Conflict(answers[chosen], self.for_all))
    }

    fn there(&mut self, ui: &mut Ui, lay: Lay, there: &There, text: &str, desktop: &Desktop) {
        ground(ui, lay.area);
        let icon = Rect::from_center_size(lay.part(12.0, 62.0).center(), vec2(50.0, 50.0));
        let drawing = if there.is_folder { FOLDER } else { of_file(&there.path) };
        let is_photo = drawing.name == "file-picture" && !self.is_distant(&there.path);
        let seen = is_photo && matches!(self.photos.show(ui, icon, 6.0, (&there.path, there.time)), Seen::At(_));
        if !seen {
            show_icon(ui, icon, &Icon::Drawing(drawing));
        }
        let (ink, quiet) = (ui.surface.text(), ui.surface.secondary());
        let folder = there.path.parent().map(|folder| plumora_files::title(folder.as_os_str())).unwrap_or_default();
        let time = there.time.map(|time| time_text(time, desktop)).unwrap_or_default();
        let size = if there.is_folder { String::new() } else { size_text(there.size) };
        let facts: Vec<&str> = [size.as_str(), &time].into_iter().filter(|it| !it.is_empty()).collect();
        let lines = [(text, ink, 14.0), (&facts.join(" · "), quiet, 13.0), (&folder, quiet, 12.0)];
        let mut top = lay.area.min.y + 8.0;
        for (text, ink, size) in lines {
            let row = lay.with(rect(lay.area.min.x, top, lay.wide(), 20.0));
            let weight = if size > 13.5 { Weight::Semibold } else { Weight::Regular };
            write(ui, row, (74.0, lay.wide() - 74.0 - 0.5 * PAD), text, &TextStyle::new(size).weight(weight), ink);
            top += 20.0;
        }
        let told = format!("{text}, {}, {folder}", facts.join(", "));
        plumora_look::told_text(ui, ("there", text), lay.area, &told);
    }
}
