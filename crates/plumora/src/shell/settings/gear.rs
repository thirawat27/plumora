//! The pages for what a computer can have beside its mouse and its keyboard. Each of them is only there where
//! the device is.

use super::pages::Add;
use super::*;
use crate::shell::devices::Answer;

/// How high the place is on which somebody tries a pen.
pub(super) const TEST: f32 = 190.0;
/// So many points of all lines are kept.
const MOST_POINTS: usize = 4000;

impl Shell {
    /// Whether the computer has the device for which a page is. What is not known yet counts as there.
    pub(super) fn has_gear(&self, word: Word) -> bool {
        let pointers = self.devices.pointers.as_ref();
        match word {
            Word::Touchpad => pointers.is_none_or(|all| all.touchpad),
            Word::Pen => pointers.is_none_or(|all| !all.pens.is_empty()),
            Word::TurnsItself => self.can_turn(),
            Word::LightOfRoom => self.can_dim(),
            Word::GraphicsCards => self.devices.cards.as_ref().is_none_or(|all| !all.is_empty()),
            Word::Thunderbolt => self.has_thunder(),
            _ => true,
        }
    }

    /// A key has turned the touchpad off or on, while the settings may show it.
    pub(in crate::shell) fn touchpad_is(&mut self, on: bool) {
        self.settings.hands.pad = on;
        self.show_on_or_off(
            if on { icons::MOUSE } else { icons::BAN },
            self.say(Word::Touchpad).to_string(),
            on,
        );
    }

    pub(super) fn touchpad_page(&self, card: Add) {
        let speed = self.settings.hands.pad_speed;
        card(self.rows([Act::Pad, Act::PadAlone]), None);
        let text = format!("{:+.0}", speed * 100.0);
        let mut rows = vec![Row::Slide(Word::PadSpeed, (speed + 1.0) / 2.0, text, Act::PadSpeed)];
        rows.extend(self.rows([Act::PadFaster]));
        card(rows, None);
        card(self.rows([Act::PadNatural, Act::PadScroll, Act::PadWheel]), Some(Word::NaturalNote));
        card(self.rows([Act::Tap, Act::TapDrag, Act::DragLock, Act::PadClick, Act::Typing]), None);
    }

    pub(super) fn pen_page(&self, card: Add) {
        card(vec![Row::PenTest], None);
        card(vec![self.screen_of(Act::PenScreen)], None);
        card(self.rows([Act::PenLeft, Act::PenTip, Act::PenFirst, Act::PenSecond]), None);
        card(self.rows([Act::PenAsMouse, Act::PenSpeed]), None);
        let area = [Act::PenFromLeft, Act::PenFromTop, Act::PenWidth, Act::PenHeight];
        card(self.rows(area), Some(Word::PenNote));
    }

    pub(super) fn graphics_rows(&self) -> Vec<Row> {
        let all = self.devices.cards.iter().flatten();
        let job = |card: &crate::system::cards::Card| {
            self.name(if card.is_usual { Word::DrawsDesktop } else { Word::ForGames })
        };
        all.map(|card| Row::Fact(card.name.clone(), job(card))).collect()
    }

    pub(super) fn thunder_page(&self, card: Add) {
        let count = self.devices.thunder.as_ref().map_or(0, Vec::len);
        let rows = (0..count).map(Row::Thunder);
        let nothing = (count == 0).then(|| Row::Fact(self.name(Word::NoDevices), String::new()));
        card(rows.chain(nothing).collect(), Some(Word::ThunderNote));
    }

    /// A device, how it is, and what can be said about it.
    pub(super) fn show_thunder(&mut self, ui: &mut Ui, row: Rect, index: usize) {
        let Some(device) = self.devices.thunder.as_ref().and_then(|all| all.get(index)) else { return };
        let state = match (device.is_here, device.is_allowed) {
            (true, true) => Word::Allowed,
            (true, false) => Word::Connected,
            (false, _) => Word::NotConnected,
        };
        let (color, quiet) = (ui.surface.text(), ui.surface.secondary());
        let end = self.turn(row, rect(row.max.x - 214.0, row.min.y + 10.0, 200.0, row.height() - 20.0));
        let line =
            |top: f32| self.turn(row, rect(row.min.x + 16.0, row.min.y + top, row.width() - 246.0, 19.0));
        self.write(ui, line(7.0), &device.name, TextStyle::new(13.5).max_lines(1), color);
        self.write(ui, line(26.0), self.say(state), TextStyle::new(12.0).max_lines(1), quiet);
        let offered: &[(Word, Answer)] = match (device.is_known, device.is_here && !device.is_allowed) {
            (true, _) => &[(Word::Forget, Answer::Forget)],
            (false, true) => &[(Word::AllowOnce, Answer::Once), (Word::AllowAlways, Answer::Always)],
            (false, false) if device.is_here => &[(Word::AllowAlways, Answer::Always)],
            _ => &[],
        };
        let words: Vec<_> = offered.iter().map(|(word, _)| (self.name(*word), false)).collect();
        if !words.is_empty()
            && let Some(chosen) = self.one_of(ui, end, ("thunder", index), &words)
        {
            self.answer_thunder(index, offered[chosen].1);
        }
    }

    // ---- Appointments

    pub(super) fn calendar_page(&self, card: Add) {
        let mut rows = self.rows([Act::Reminders]);
        if self.style.remind {
            rows.extend(self.row(Act::RemindBefore));
        }
        card(rows, None);
        let calendars = 0..self.plans.addresses.len();
        let mut rows: Vec<Row> = calendars.map(Row::WebCalendar).collect();
        rows.push(Row::NewCalendar);
        if self.settings.has_failed {
            rows.push(Row::Fact(self.name(Word::NoCalendar), String::new()));
        }
        card(rows, Some(Word::WebCalendarsNote));
        let mut rows = match &self.plans.server {
            None => (0..3).map(Row::CalendarServer).collect(),
            Some(server) => {
                let target = server.calendars.iter().find(|one| server.target.as_ref() == Some(&one.address));
                let target = target.map_or_else(|| self.name(Word::ThisComputer), |one| one.name.clone());
                vec![Row::OwnServer, Row::List(self.name(Word::NewOnesGoTo), target, Act::NewOnesGoTo)]
            }
        };
        if self.settings.has_no_server {
            rows.push(Row::Fact(self.name(Word::NoServer), String::new()));
        }
        card(vec![Row::Heading(Word::CalendarServer)], None);
        card(rows, Some(Word::CalendarServerNote));
        card(vec![Row::CalendarFolder], Some(Word::CalendarFilesNote));
    }

    /// The address, the name and the password. The button stands beside the last one.
    pub(super) fn show_server_field(&mut self, ui: &mut Ui, row: Rect, field: usize) {
        let is_busy = self.worker.is_busy("calendar server");
        let (word, icon) = [
            (Word::ServerAddress, icons::LINK),
            (Word::UserName, icons::USER),
            (Word::Password, icons::LOCK),
        ][field];
        let hint = self.say(word);
        let is_last = field == 2;
        let end = if is_last { 142.0 } else { 28.0 };
        let place = self.turn(row, rect(row.min.x + 14.0, row.min.y + 7.0, row.width() - end, 38.0));
        let mut is_done = false;
        ui.at(Id::new(("calendar server", field)), place, |ui| {
            let widget = TextField::new(hint, &mut self.settings.server[field]).icon(icon).max_length(500);
            let widget = widget.width(place.width());
            is_done = ui.add(if is_last { widget.password() } else { widget }).submitted(ui);
        });
        if !is_last {
            return;
        }
        let end = self.turn(row, rect(row.max.x - 114.0, row.min.y + 10.0, 100.0, row.height() - 20.0));
        let word = if is_busy { Word::Checking } else { Word::AddIt };
        let is_full = self.settings.server.iter().all(|text| !text.trim().is_empty());
        is_done |= self.one_of(ui, end, "add server", &[(self.name(word), is_full && !is_busy)]).is_some();
        if !is_done || is_busy || !is_full {
            return;
        }
        let [address, name, password] = self.settings.server.clone();
        self.settings.has_no_server = false;
        self.worker.change(
            "calendar server",
            move || crate::agenda::server::add(&address, &name, &password),
            |shell, done| {
                shell.settings.has_no_server = done.is_err();
                match done {
                    Ok(()) => shell.settings.server = Default::default(),
                    Err(error) => eprintln!("the server was not added: {error}"),
                }
                shell.read_agenda();
            },
        );
    }

    pub(super) fn show_server(&mut self, ui: &mut Ui, row: Rect) {
        let Some(server) = &self.plans.server else { return };
        let name = format!("{} · {}", crate::agenda::host(&server.address), server.name);
        let text = self.turn(row, rect(row.min.x + 16.0, row.min.y, row.width() - 150.0, row.height()));
        let color = ui.surface.text();
        self.write(ui, text, &name, TextStyle::new(13.5).max_lines(1), color);
        let end = self.turn(row, rect(row.max.x - 114.0, row.min.y + 10.0, 100.0, row.height() - 20.0));
        if self.one_of(ui, end, "remove server", &[(self.name(Word::Remove), false)]).is_some() {
            self.worker.change("calendar server", crate::agenda::server::remove, |shell, done| {
                if let Err(error) = done {
                    eprintln!("something of the server stays: {error}");
                }
                shell.read_agenda();
            });
        }
    }

    pub(super) fn choose_target(&mut self, index: usize) {
        let Some(server) = &mut self.plans.server else { return };
        let mut all = server.calendars.iter().filter(|one| one.can_write);
        let target = index.checked_sub(1).and_then(|index| all.nth(index)).map(|one| one.address.clone());
        server.target.clone_from(&target);
        self.settings.listed = None;
        self.worker.change("calendar server", || crate::agenda::server::choose_target(target), |_, ()| {});
    }

    pub(super) fn read_calendars(&mut self) {
        (self.settings.has_failed, self.settings.has_no_server) = (false, false);
        self.read_agenda();
    }

    pub(super) fn show_web_calendar(&mut self, ui: &mut Ui, row: Rect, index: usize) {
        let Some(address) = self.plans.addresses.get(index).cloned() else { return };
        // Only where it comes from: the rest is often the key to it.
        let text = self.turn(row, rect(row.min.x + 16.0, row.min.y, row.width() - 150.0, row.height()));
        let color = ui.surface.text();
        self.write(ui, text, crate::agenda::host(&address), TextStyle::new(13.5).max_lines(1), color);
        let end = self.turn(row, rect(row.max.x - 114.0, row.min.y + 10.0, 100.0, row.height() - 20.0));
        if self.one_of(ui, end, ("calendar", index), &[(self.name(Word::Remove), false)]).is_some() {
            let remove = move || crate::agenda::remove_address(&address);
            self.worker.change("calendar", remove, |shell, done| {
                if let Err(error) = done {
                    eprintln!("the calendar stays: {error}");
                }
                shell.read_agenda();
            });
        }
    }

    pub(super) fn add_calendar(&mut self, ui: &mut Ui, row: Rect) {
        let is_busy = self.worker.is_busy("calendar");
        let hint = self.say(Word::CalendarAddress);
        let place = self.turn(row, rect(row.min.x + 14.0, row.min.y + 7.0, row.width() - 142.0, 38.0));
        let mut is_done = false;
        ui.at(Id::new("new calendar"), place, |ui| {
            let field =
                TextField::new(hint, &mut self.settings.address).icon(icons::LINK).width(place.width());
            is_done = ui.add(field).submitted(ui);
        });
        let end = self.turn(row, rect(row.max.x - 114.0, row.min.y + 10.0, 100.0, row.height() - 20.0));
        let word = if is_busy { Word::Checking } else { Word::AddIt };
        let has_text = !self.settings.address.trim().is_empty();
        is_done |= self.one_of(ui, end, "add calendar", &[(self.name(word), has_text && !is_busy)]).is_some();
        if !is_done || is_busy || !has_text {
            return;
        }
        let address = self.settings.address.clone();
        self.worker.ask(
            "calendar",
            move || crate::agenda::add_address(&address),
            |shell, done| {
                shell.settings.has_failed = done.is_err();
                match done {
                    Ok(()) => shell.settings.address.clear(),
                    Err(error) => eprintln!("the calendar was not added: {error}"),
                }
                shell.read_agenda();
            },
        );
    }

    pub(super) fn show_calendar_folder(&mut self, ui: &mut Ui, row: Rect) {
        let r = spot(ui, "calendar folder", row, false);
        show_drawing(ui, self.sign_of(row), "folder");
        let text = self.turn(row, rect(row.min.x + 58.0, row.min.y, row.width() - 110.0, row.height()));
        let color = ui.surface.text();
        self.label(ui, text, self.say(Word::CalendarFiles), TextStyle::new(13.5).max_lines(1), color);
        self.arrow(ui, row);
        if r.clicked
            && let Some(folder) = crate::agenda::folder()
        {
            self.open = None;
            // The first look finds none.
            if let Err(error) = std::fs::create_dir_all(&folder) {
                return eprintln!("{}: {error}", folder.display());
            }
            run(&["xdg-open", &folder.to_string_lossy()]);
        }
    }

    /// The row for the touchscreen, on the page of the screens.
    pub(super) fn touch_row(&self) -> Option<Row> {
        let is_there = self.devices.pointers.as_ref().is_none_or(|all| !all.glasses.is_empty());
        is_there.then(|| self.screen_of(Act::TouchScreen))
    }

    fn screen_of(&self, act: Act) -> Row {
        let hands = &self.settings.hands;
        let name = if act == Act::PenScreen { &hands.pen_screen } else { &hands.touch_screen };
        let known = self.settings.screens.iter().find(|screen| screen.name == *name);
        let title = known.map_or(name.clone(), |screen| screen.title.clone());
        let title = if name.is_empty() { self.name(Word::Automatic) } else { title };
        Row::List(self.name_of_list(act), title, act)
    }

    /// The screens for a pen or a finger, after the one that fits by itself.
    pub(super) fn screens_for(&self, act: Act) -> Vec<(String, String, bool)> {
        let hands = &self.settings.hands;
        let now = if act == Act::PenScreen { &hands.pen_screen } else { &hands.touch_screen };
        let screens = self.settings.screens.iter();
        let screens = screens.map(|screen| (screen.title.clone(), screen.name.clone(), screen.name == *now));
        std::iter::once((self.name(Word::Automatic), String::new(), now.is_empty())).chain(screens).collect()
    }

    pub(super) fn choose_screen(&mut self, act: Act, index: usize) {
        let Some((_, name, _)) = self.screens_for(act).into_iter().nth(index) else { return };
        let hands = &mut self.settings.hands;
        *(if act == Act::PenScreen { &mut hands.pen_screen } else { &mut hands.touch_screen }) = name;
        self.later(act);
    }

    /// Lines follow the pen here, so that its screen, its part of the tablet and its buttons can be seen.
    pub(super) fn pen_test(&mut self, ui: &mut Ui, row: Rect) {
        let id = ui.name("pen test");
        let r = ui.interact(id, row, Sense::Drag);
        let hint = self.say(Word::PenTest);
        let lines = &mut self.settings.strokes;
        if r.pressed {
            if lines.iter().map(Vec::len).sum::<usize>() > MOST_POINTS {
                lines.clear();
            }
            lines.push(Vec::new());
        }
        if r.held
            && let Some(at) = r.pointer
            && let Some(line) = lines.last_mut().filter(|line| line.last() != Some(&(at - row.min)))
            && line.len() < MOST_POINTS
        {
            line.push(at - row.min);
        }
        let (accent, quiet) = (ui.ctx.theme.accent, ui.surface.secondary());
        if lines.is_empty() {
            write(ui, row, hint, TextStyle::new(13.5), quiet, 0.5);
        }
        let place = row.shrink(4.0);
        let inside = |point: &Vec2| {
            let point = row.min + *point;
            vec2(point.x.clamp(place.min.x, place.max.x), point.y.clamp(place.min.y, place.max.y))
        };
        for line in lines.iter() {
            for pair in line.windows(2) {
                ui.painter().line(inside(&pair[0]), inside(&pair[1]), 3.0, accent);
            }
            if let [point] = line[..] {
                let point = inside(&point);
                ui.painter().fill(rect(point.x - 1.5, point.y - 1.5, 3.0, 3.0), 1.5, accent);
            }
        }
    }
}
