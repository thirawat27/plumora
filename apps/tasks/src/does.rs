//! Opens the menus of the window, and does what somebody chooses in them.

use alovira::{Rect, Ui, Vec2, rect};
use plumora_busy::{How, Process, State, end, first_allowed, is_ours, rank};
use plumora_look::surface::{Look, Side};
use plumora_look::words::Words;
use plumora_look::{Answer, Ask, Desktop, Menu};

use crate::about::About;
use crate::columns::{Column, USUAL};
use crate::ending::Ending;
use crate::menus::{Can, Does, Of, Open, of_columns, of_end, of_options, of_ranks, of_row};
use crate::rows::{Key, Row, processes_of};
use crate::state::{PROCESSES, Tasks};

impl Tasks {
    /// For a click with the other button, or for a key. The `is_short` one only ends it or lets it wait.
    pub fn open_row_menu(&mut self, ui: &mut Ui, spot: Vec2, key: &Key, is_short: bool, desktop: &Desktop) {
        if !self.has_list() {
            return;
        }
        let Some(row) = self.rows(desktop).into_iter().find(|row| row.key == *key) else { return };
        let (words, can) = (&desktop.words, self.can(&row));
        let items = if is_short { of_end(can, words) } else { of_row(can, words) };
        let menu = Menu::at(ui, None, spot, (ui.area(), words.is_from_right()), items);
        self.chosen = Some(key.clone());
        self.menu = Some(Open { of: Of::Row(Box::new(row)), menu });
    }

    pub fn open_columns(&mut self, ui: &mut Ui, spot: Vec2, desktop: &Desktop) {
        if self.tab == PROCESSES {
            let words = &desktop.words;
            let items = of_columns(&self.shown, self.kept.columns.is_none(), false, words);
            let menu = Menu::at(ui, None, spot, (ui.area(), words.is_from_right()), items);
            self.menu = Some(Open { of: Of::Columns, menu });
        }
    }

    pub fn open_options(&mut self, ui: &mut Ui, around: Rect, words: &Words) {
        let menu = Menu::new(ui, (None, Side::Below), around, self.options(words));
        self.menu = Some(Open { of: Of::Options, menu });
    }

    fn options(&self, words: &Words) -> Vec<plumora_look::Item<Does>> {
        let tree = (self.tab == PROCESSES).then_some(self.kept.is_tree);
        of_options(self.kept.every, self.rests, tree, words)
    }

    fn processes(&self, key: &Key) -> Vec<Process> {
        let all = self.look.as_ref().map(|(_, look)| processes_of(look, key)).unwrap_or_default();
        all.into_iter().cloned().collect()
    }

    fn can(&mut self, row: &Row) -> Can {
        let all = self.processes(&row.key);
        let is_own = all.iter().any(|process| process.id == std::process::id());
        Can {
            end: row.can_end,
            pause: row.can_end && !is_own,
            is_paused: !all.is_empty() && all.iter().all(|process| process.state == State::Paused),
            place: !all.is_empty() && self.places.has_some(),
            has_line: self.first_of(&row.key).is_some_and(|process| !process.words.is_empty()),
            is_process: row.more.is_some(),
        }
    }

    pub fn draw_menu(&mut self, ui: &mut Ui, desktop: &mut Desktop) -> Look {
        let Some(mut open) = self.menu.take() else { return Look::default() };
        let (shown, answer) = open.menu.draw(ui, desktop.words.is_from_right());
        match answer {
            Answer::Closed => {}
            Answer::Open => self.menu = Some(open),
            Answer::Chosen(does) => {
                // Those that lead on, and those of which somebody wants several, leave it open.
                if let Some(items) = self.next(does, &open.of, &desktop.words) {
                    open.menu.fill(ui, items);
                    self.menu = Some(open);
                } else {
                    self.does(ui, does, open, desktop);
                }
                ui.ctx.request_repaint();
            }
        }
        shown
    }

    /// The rows that come in the same menu.
    fn next(&mut self, does: Does, of: &Of, words: &Words) -> Option<Vec<plumora_look::Item<Does>>> {
        let columns = |tasks: &Self| {
            let is_usual = tasks.kept.columns.is_none();
            of_columns(&tasks.shown, is_usual, matches!(of, Of::Options), words)
        };
        match (does, of) {
            (Does::Nothing, _) => None,
            (Does::Row, Of::Row(row)) => Some(of_row(self.can(row), words)),
            (Does::Ranks, Of::Row(row)) => {
                let all = self.processes(&row.key);
                let first = all.first()?.nice;
                let now = all.iter().all(|process| process.nice == first).then_some(first);
                // Each one can only come from where it is, and the worst one says what can be done with all of them.
                let is_ours = all.iter().all(is_ours);
                Some(of_ranks(now.or(all.iter().map(|process| process.nice).max()), first_allowed(), is_ours, words))
            }
            (Does::Options, _) => Some(self.options(words)),
            (Does::Columns, _) => Some(columns(self)),
            (Does::Usual, _) => {
                let chosen = self.kept.columns.is_none().then(|| self.shown.clone());
                self.keep(|kept| kept.columns = chosen);
                Some(columns(self))
            }
            (Does::Column(column), _) => {
                self.turn_column(column);
                Some(columns(self))
            }
            _ => None,
        }
    }

    /// Begins with those that are there now.
    fn turn_column(&mut self, column: Column) {
        let mut chosen = self.kept.columns.clone().unwrap_or_else(|| self.shown.clone());
        match chosen.iter().position(|known| *known == column) {
            Some(at) => _ = chosen.remove(at),
            None => chosen.push(column),
        }
        // Not all of them can have room, and the menu shows what was chosen.
        self.shown.clone_from(&chosen);
        if self.order == column && !chosen.contains(&column) && !USUAL.contains(&column) {
            (self.order, self.is_turned) = (Column::default(), false);
        }
        self.keep(|kept| kept.columns = Some(chosen));
    }

    fn does(&mut self, ui: &mut Ui, does: Does, open: Open, desktop: &Desktop) {
        match does {
            Does::Every(every) => {
                self.rests = false;
                self.keep(|kept| kept.every = every);
            }
            Does::Rest => self.rests = !self.rests,
            Does::Tree => self.turn_tree(),
            _ => {}
        }
        let Of::Row(row) = &open.of else { return };
        match does {
            Does::About => self.open_about(row.as_ref().clone()),
            Does::End(how) => self.end(row, how, &desktop.words),
            Does::Rank(nice) => self.rank(row, nice, &desktop.words),
            Does::CopyLine => self.copy_line(&row.key),
            Does::CopyNumber => self.ask = row.more.as_ref().map(|more| Ask::CopyText(more.id.to_string())),
            Does::Places => {
                if let Some((_, look)) = &self.look {
                    let around = open.menu.popup().around;
                    // The menu lay below this line, and its shadow over it.
                    let around = rect(around.min.x, around.min.y, around.width(), 1.0);
                    self.places.open(ui, (around, Side::Below), (look, &row.key, &row.name), &desktop.words);
                }
            }
            _ => {}
        }
    }

    pub fn turn_tree(&mut self) {
        let is_tree = !self.kept.is_tree;
        self.keep(|kept| kept.is_tree = is_tree);
    }

    pub fn open_about(&mut self, row: Row) {
        let count = self.processes(&row.key).len();
        if let Some(process) = self.first_of(&row.key) {
            self.about = Some(About { row, process, count });
        }
    }

    /// The one that is chosen, with what it needs.
    pub fn open_about_chosen(&mut self, desktop: &Desktop) {
        let chosen = self.chosen.clone().filter(|_| self.has_list());
        let row = chosen.and_then(|key| self.rows(desktop).into_iter().find(|row| row.key == key));
        if let Some(row) = row {
            self.open_about(row);
        }
    }

    /// The words that somebody would type to start it again.
    pub fn copy_line(&mut self, key: &Key) {
        let words = self.first_of(key).map(|process| process.words).filter(|words| !words.is_empty());
        if let Some(words) = words {
            self.ask = Some(Ask::CopyText(line_of(&words)));
        }
    }

    pub fn end(&mut self, row: &Row, how: How, words: &Words) {
        let Some((_, look)) = &self.look else { return };
        self.failed = None;
        match how {
            How::Asks => self.ending = Some(Ending::ask(look, &row.key, &row.name)),
            How::AtOnce => self.ending = Some(Ending::at_once(look, &row.key, &row.name)),
            How::Pauses | How::GoesOn => {
                let done = self.processes(&row.key).iter().try_for_each(|process| end(process, how));
                self.tell(row, done, words);
            }
        }
        self.look_again();
    }

    fn rank(&mut self, row: &Row, nice: i32, words: &Words) {
        let done = self.processes(&row.key).iter().try_for_each(|process| rank(process, nice));
        self.tell(row, done, words);
        self.look_again();
    }

    fn tell(&mut self, row: &Row, done: std::io::Result<()>, words: &Words) {
        let said = |error: std::io::Error| {
            words.fill("{name} stays as it is: {why}", &[("name", &row.name), ("why", &error.to_string())])
        };
        self.failed = done.err().map(|error| (row.key.clone(), said(error)));
    }

    /// Where the menu of the chosen one opens without a pointer.
    pub fn spot(&self, area: Rect) -> Vec2 {
        self.chosen_at.filter(|at| area.contains(*at)).unwrap_or(area.center())
    }
}

/// As somebody would type it: what has a space or a sign for the shell in it stands between two signs.
fn line_of(words: &[String]) -> String {
    // Many scripts have signs above and below their letters that are no letters themselves.
    let is_free = |sign: char| !sign.is_ascii() && !sign.is_whitespace() && !sign.is_control();
    let is_plain = |word: &String| {
        let mut signs = word.chars();
        !word.is_empty()
            && signs.all(|sign| is_free(sign) || sign.is_ascii_alphanumeric() || "-_./=:,@%+".contains(sign))
    };
    let of = |word: &String| if is_plain(word) { word.clone() } else { format!("'{}'", word.replace('\'', "'\\''")) };
    words.iter().map(of).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::line_of;

    #[test]
    fn what_was_copied_can_be_typed() {
        let line = |words: &[&str]| line_of(&words.iter().map(|word| (*word).to_string()).collect::<Vec<_>>());
        assert_eq!(line(&["/usr/bin/a", "--name=b", "ไฟล์"]), "/usr/bin/a --name=b ไฟล์");
        assert_eq!(line(&["a", "b c", "it's", "", "$x"]), "a 'b c' 'it'\\''s' '' '$x'");
    }
}
