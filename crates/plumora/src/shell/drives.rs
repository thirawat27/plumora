//! What is plugged in: the list in the panel and in the settings, and what happens when something comes.

use super::*;
use crate::drives::{self, Button, Device, Event, Order, Question, Say, Sort, Then, Trouble};
use std::sync::mpsc::Sender;
use undora_shared::page::Field;

#[derive(Default)]
pub struct Drives {
    all: Vec<Device>,
    /// Those with which something is done now.
    pub busy: Vec<String>,
    /// Whether the panel shows them in the place of the calendar.
    pub(super) is_shown: bool,
    service: Option<Sender<Event>>,
}

/// How high a row in the panel is.
const ROW: f32 = 52.0;

impl Shell {
    /// Waits for what comes from now on.
    pub fn follow_drives(&mut self) {
        self.drives.service = Some(drives::follow(self.worker.teller()));
    }

    fn order(&self, order: Order) {
        // The thread has ended only if it has failed, and that has said why.
        _ = self.drives.service.as_ref().map(|service| service.send(Event::Order(order)));
    }

    /// Something was opened or closed somewhere, perhaps not by us.
    pub fn look_at_drives(&self) {
        _ = self.drives.service.as_ref().map(|service| service.send(Event::Mounted));
    }

    pub(super) fn drives_here(&self) -> &[Device] {
        &self.drives.all
    }

    pub(super) fn word_of_drive(sort: Sort) -> Word {
        match sort {
            Sort::Stick => Word::UsbDrive,
            Sort::Card => Word::MemoryCard,
            Sort::Disc => Word::OpticalDisc,
            Sort::Camera => Word::CameraDevice,
            Sort::Player => Word::PhoneOrPlayer,
        }
    }

    pub(super) fn name_of_drive(&self, device: &Device) -> String {
        if device.name.is_empty() {
            self.say(Self::word_of_drive(device.sort)).into()
        } else {
            device.name.clone()
        }
    }

    /// The service tells what is there now, and what of it has just come.
    pub fn take_drives(&mut self, all: Vec<Device>, busy: Vec<String>, new: Vec<Device>, is_locked: bool) {
        (self.drives.all, self.drives.busy) = (all, busy);
        self.drives.is_shown &= !self.drives.all.is_empty();
        let choices = drives::choices();
        for (index, device) in new.iter().enumerate() {
            // Of the parts of one stick the largest has the files; a small one is there to start a computer.
            let is_smaller = |(other, part): (usize, &Device)| {
                other != index
                    && part.is_with(device)
                    && (part.size, std::cmp::Reverse(other)) > (device.size, std::cmp::Reverse(index))
            };
            if new.iter().enumerate().any(is_smaller) {
                continue;
            }
            let then =
                Sort::ALL.iter().position(|(sort, _)| *sort == device.sort).map(|place| &choices[place]);
            match then {
                Some(Then::Nothing) | None => {}
                Some(Then::Open) if !is_locked => self.open_drive(device, None),
                Some(Then::Program(id)) if !is_locked => self.open_drive(device, Some(id.clone())),
                // Behind a lock a stick opens nothing: somebody has to be there.
                Some(_) => self.order(Order::Say(Box::new(self.question(device)))),
            }
        }
    }

    fn question(&self, device: &Device) -> Say {
        let button = |button: Button, word: Word| (button, self.say(word).to_string());
        Say {
            picture: device.sort.picture(),
            title: self.name_of_drive(device),
            text: self.say(Word::PluggedInNow).to_string(),
            device: device.id.clone(),
            buttons: vec![
                button(Button::Open, Word::OpenIt),
                button(Button::Eject, Word::Eject),
                button(Button::Settings, Word::Settings),
            ],
            is_bad: false,
            is_silent: device.sort.is_heard(),
        }
    }

    /// Somebody has clicked on a button of a message.
    pub fn answer_about_drive(&mut self, id: &str, button: Button) {
        if button == Button::Settings {
            return self.show_settings(Page::Storage);
        }
        let Some(device) = self.drives.all.iter().find(|device| device.id == id).cloned() else { return };
        match button {
            Button::Eject => self.eject(&device),
            _ => self.open_drive(&device, None),
        }
    }

    pub(super) fn open_drive(&self, device: &Device, program: Option<String>) {
        let name = self.name_of_drive(device);
        let field = Field {
            name: self.say(Word::PasswordFor).replace("{}", &name),
            secret: true,
            ..Field::default()
        };
        let page = undora_shared::page::Page {
            title: name,
            icon: device.sort.picture().to_string(),
            fields: vec![field],
            yes: self.say(Word::Unlock).to_string(),
            no: self.say(Word::Cancel).to_string(),
            enter: true,
            ..Default::default()
        };
        let question = Question { page, wrong: self.say(Word::WrongPassword).to_string() };
        self.order(Order::Open(device.id.clone(), program, Box::new(question)));
    }

    pub(super) fn eject(&self, device: &Device) {
        self.order(Order::Eject(device.id.clone()));
    }

    /// Something was opened or taken out, or it did not work.
    pub fn drive_is_done(&mut self, device: &Device, is_out: bool, result: Result<(), Trouble>) {
        let text = match &result {
            Ok(()) if is_out => self.say(Word::SafeNow).to_string(),
            Ok(()) | Err(Trouble::Given) => return,
            Err(Trouble::Used(names)) if !names.is_empty() => {
                let known = |name: &String| {
                    self.apps
                        .iter()
                        .find(|app| app.runs_as(name))
                        .map_or(name.clone(), |app| app.name.clone())
                };
                let mut names: Vec<String> = names.iter().map(known).collect();
                names.dedup();
                names.truncate(3);
                self.say(Word::StillUsedBy).replace("{}", &names.join(", "))
            }
            Err(Trouble::Used(_)) => self.say(Word::StillUsed).to_string(),
            Err(Trouble::Other) if is_out => self.say(Word::CannotEject).to_string(),
            Err(Trouble::Other) => self.say(Word::CannotOpen).to_string(),
        };
        let again = (result.is_err() && is_out).then_some((Button::Eject, Word::Eject));
        self.order(Order::Say(Box::new(Say {
            picture: device.sort.picture(),
            title: self.name_of_drive(device),
            text,
            device: device.id.clone(),
            buttons: again.map(|(button, word)| (button, self.say(word).to_string())).into_iter().collect(),
            is_bad: result.is_err(),
            is_silent: false,
        })));
    }

    // ---- How it looks

    /// The way to them in the panel. Without anything there is no button.
    pub(super) fn drives_button(&mut self, ui: &mut Ui, place: Rect) {
        if self.drives.all.is_empty() {
            return;
        }
        let r = spot(ui, "drives", place, false);
        named(ui, &r, self.say(Word::PluggedIn));
        let color = ui.surface.text();
        ui.painter().icon(place.center(), 17.0, icons::USB, color);
        if r.clicked {
            self.leave_pages();
            self.drives.is_shown = true;
        }
    }

    /// The panel with the list of them.
    pub fn toggle_drives(&mut self) {
        self.toggle(View::Quick);
        self.leave_pages();
        self.drives.is_shown = self.open == Some(View::Quick) && !self.drives.all.is_empty();
    }

    /// The list in the place of the calendar, and the way back.
    pub(super) fn show_drives(&mut self, ui: &mut Ui, area: Rect) {
        let color = ui.surface.text();
        let back = self.turn(area, rect(area.min.x, area.min.y, 32.0, 32.0));
        let r = spot(ui, "back", back, false);
        named(ui, &r, self.say(Word::Back));
        let icon = if self.language.starts_right() { icons::CHEVRON_RIGHT } else { icons::CHEVRON_LEFT };
        ui.painter().icon(back.center(), 17.0, icon, color);
        if r.clicked {
            self.drives.is_shown = false;
        }
        let title = self.turn(area, rect(area.min.x + 38.0, area.min.y, area.width() - 80.0, 32.0));
        let bold = TextStyle::new(14.0).weight(Weight::Bold).max_lines(1);
        self.write(ui, title, self.say(Word::PluggedIn), bold, color);
        let list = Rect::from_min_max(area.min + vec2(0.0, 38.0), area.max);
        let all = self.drives.all.clone();
        ui.at(Id::new("drives list"), list, |ui| {
            roll(ui, &Scroll::vertical(), list.height(), |ui| {
                let high = (ROW + 6.0) * all.len() as f32;
                let place = ui.allocate(vec2(ui.available_width(), high));
                let beside = if high > list.height() { 10.0 } else { 0.0 };
                for (index, device) in all.iter().enumerate() {
                    let top = place.min.y + (ROW + 6.0) * index as f32;
                    let row = rect(place.min.x, top, place.width() - beside, ROW);
                    let ground = ui.surface.fill().fade(0.6);
                    ui.painter().fill(row, 10.0, ground);
                    self.show_drive(ui, row, device);
                }
            });
        });
    }

    /// One of them: a click opens it, and the button at its end takes it out.
    pub(super) fn show_drive(&mut self, ui: &mut Ui, row: Rect, device: &Device) {
        let busy = self.drives.busy.contains(&device.id);
        let end = self.turn(row, rect(row.max.x - 48.0, row.center().y - 18.0, 36.0, 36.0));
        let rest = self.turn(row, rect(row.min.x, row.min.y, row.width() - 56.0, row.height()));
        let open = spot(ui, ("drive", &device.id), rest, false);
        let sign = rect(row.min.x + 12.0, row.center().y - 16.0, 32.0, 32.0);
        show_drawing(ui, self.turn(row, sign), device.sort.picture());
        let kind = self.say(Self::word_of_drive(device.sort));
        let detail = if busy {
            self.say(Word::LeaveItIn).to_string()
        } else if device.is_locked {
            self.say(Word::NeedsPassword).to_string()
        } else if device.size > 0 {
            format!("{kind} · {}", settings::gigabytes(device.size))
        } else {
            kind.to_string()
        };
        let line = |top: f32, height: f32| {
            self.turn(row, rect(row.min.x + 54.0, row.min.y + top, row.width() - 112.0, height))
        };
        let (color, quiet) = (ui.surface.text(), ui.surface.secondary());
        let name = self.name_of_drive(device);
        self.write(ui, line(7.0, 20.0), &name, TextStyle::new(13.5).max_lines(1), color);
        self.write(ui, line(27.0, 18.0), &detail, TextStyle::new(12.0).max_lines(1), quiet);
        if busy {
            return;
        }
        let out = spot(ui, ("eject", &device.id), end, false);
        named(ui, &out, &format!("{}: {name}", self.say(Word::Eject)));
        ui.painter().icon(end.center(), 18.0, icons::EJECT, color);
        if out.clicked {
            self.eject(device);
        } else if open.clicked {
            self.open_drive(device, None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::frame;
    use super::*;
    use crate::drives::tests::device;

    /// A shell whose orders end here.
    fn shell() -> (Shell, std::sync::mpsc::Receiver<Event>) {
        let (sender, orders) = std::sync::mpsc::channel();
        let mut shell = Shell { screen: (1366, 768), ..Default::default() };
        shell.drives.service = Some(sender);
        (shell, orders)
    }

    #[test]
    fn a_new_stick_is_asked_about_once() {
        let (mut shell, orders) = shell();
        let mut small = device("a", Sort::Stick, None);
        let mut large = small.clone();
        (large.id, large.size) = ("b".to_string(), small.size + 1);
        small.size = 100;
        let all = vec![small, large];
        shell.take_drives(all.clone(), Vec::new(), all, true);
        let orders: Vec<Event> = orders.try_iter().collect();
        let [Event::Order(Order::Say(say))] = &orders[..] else { panic!("{}", orders.len()) };
        assert!(say.device == "b" && say.buttons.len() == 3 && !say.is_bad);
        shell.take_drives(Vec::new(), Vec::new(), Vec::new(), false);
        assert!(shell.drives.all.is_empty());
    }

    #[test]
    fn whoever_still_uses_it_is_told() {
        let (mut shell, orders) = shell();
        let stick = device("a", Sort::Stick, Some("/media/me/a"));
        let mut told = |is_out: bool, result| {
            shell.drive_is_done(&stick, is_out, result);
            orders.try_iter().next().map(|event| match event {
                Event::Order(Order::Say(say)) => (say.text, say.is_bad),
                _ => panic!(),
            })
        };
        let used = |names: &[&str]| Err(Trouble::Used(names.iter().map(|name| name.to_string()).collect()));
        assert_eq!(told(true, Ok(())), Some(("You can take it out now.".to_string(), false)));
        assert_eq!(told(false, Ok(())), None);
        assert_eq!(told(false, Err(Trouble::Given)), None);
        assert!(
            told(true, used(&["vlc", "bash"])).is_some_and(|(text, bad)| text.contains("vlc, bash") && bad)
        );
        assert!(told(true, used(&[])).is_some_and(|(text, _)| !text.contains("{}")));
    }

    #[test]
    fn the_list_is_drawn_in_every_language() {
        for index in 0..LANGUAGES.len() {
            for screen in [(1366, 768), (1024, 600)] {
                let mut shell = Shell { language: Language::new(index), screen, ..Default::default() };
                let mut all: Vec<Device> =
                    Sort::ALL.iter().map(|(sort, name)| device(name, *sort, None)).collect();
                all[1].name = "Ein sehr langer Name ".repeat(9);
                all[2].name.clear();
                all[3].is_locked = true;
                shell.take_drives(all, vec!["stick".to_string()], Vec::new(), false);
                let mut ctx = Context::default();
                frame(&mut shell, &mut ctx, View::Quick, Vec::new());
                shell.drives.is_shown = true;
                frame(&mut shell, &mut ctx, View::Quick, Vec::new());
            }
        }
    }

    #[test]
    fn what_is_plugged_in_can_be_heard() {
        let (mut shell, _orders) = shell();
        shell.language = Language::new(0);
        shell.drives.all = vec![device("a", drives::Sort::Stick, None)];
        told::tests::go_through(&mut shell, View::Quick);
        shell.drives.is_shown = true;
        told::tests::go_through(&mut shell, View::Quick);
    }
}
