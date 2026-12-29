//! What a click with the other button offers for something in the start menu.

use super::found::Entry;
use super::*;
use crate::launchers;
use crate::system::startup;
use alovira::Order;

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Choice {
    Open,
    /// One of the actions that the program has itself.
    Action(Vec<String>),
    OtherCard,
    Favorite(bool),
    Pin(bool),
    Desktop,
    AtLogin(bool),
    Properties,
    /// Into the menu, or out of it.
    Show(bool),
    Remove,
    OpenIn(Vec<String>),
    InFolder,
    Forget,
}

type Line = (Icon, String, Choice);

/// The open list of choices.
pub(super) struct Offer {
    entry: Entry,
    /// Those that belong together stand together.
    groups: Vec<Vec<Line>>,
    at: Vec2,
    marked: Option<usize>,
}

/// What the files of a program tell.
struct Facts {
    actions: Vec<(String, String, Vec<String>)>,
    /// Nothing for what the desktop does itself.
    at_login: Option<bool>,
    can_remove: bool,
}

const WIDTH: f32 = 230.0;
const LINE: f32 = 34.0;
const GAP: f32 = 9.0;
const EDGE: f32 = 6.0;

impl Shell {
    /// Offers what there is for something of the list, once the files have told what that is.
    pub(super) fn offer_entry(&mut self, entry: &Entry, at: Vec2) {
        match entry {
            Entry::App(app) => {
                let (app, language) = (app.clone(), self.language.clone());
                let id = app.id.clone();
                let ask = move || Facts {
                    actions: apps::actions(&id, &language),
                    at_login: startup::program(&id, language.keys()),
                    can_remove: launchers::own_file(&id).is_some() || store().is_some(),
                };
                self.worker.ask("offer", ask, move |shell, facts| {
                    if shell.open == Some(View::Start) {
                        let groups = shell.lines_of_app(&app, facts);
                        shell.menu.offer = Some(Offer { entry: Entry::App(app), groups, at, marked: None });
                    }
                });
            }
            Entry::File(..) | Entry::Recent(_) => {
                let groups = self.lines_of_file(entry);
                self.menu.offer = Some(Offer { entry: entry.clone(), groups, at, marked: None });
            }
            _ => {}
        }
    }

    fn lines_of_app(&self, app: &App, facts: Facts) -> Vec<Vec<Line>> {
        let line = |icon: Icon, word: Word, choice: Choice| (icon, self.say(word).to_string(), choice);
        let mut first = vec![line(icons::OPEN_OUTSIDE, Word::OpenIt, Choice::Open)];
        first.extend(
            facts.actions.into_iter().map(|(_, name, command)| (icons::PLAY, name, Choice::Action(command))),
        );
        if self.fast_card().is_some() {
            first.push(line(icons::PROCESSOR, Word::OtherCard, Choice::OtherCard));
        }
        if self.menu.hidden.iter().any(|hidden| hidden.id == app.id) {
            return vec![first, vec![line(icons::EYE, Word::ShowApp, Choice::Show(true))]];
        }
        let turn = |is_on: bool, icon: Icon, [on, off]: [Word; 2], choice: fn(bool) -> Choice| {
            line(icon, if is_on { off } else { on }, choice(!is_on))
        };
        let words = [Word::ToFavorites, Word::FromFavorites];
        let is_favorite = self.menu.favorites.contains(&app.id);
        let mut places = Vec::new();
        if self.style.menu_favorites {
            places.push(turn(is_favorite, icons::STAR, words, Choice::Favorite));
        }
        places.push(turn(self.pins.contains(&app.id), icons::PIN, [Word::Pin, Word::Unpin], Choice::Pin));
        places.push(line(icons::DISPLAY, Word::ToDesktop, Choice::Desktop));
        if let Some(is_on) = facts.at_login {
            places.push(turn(is_on, icons::ROCKET, [Word::AtLogin, Word::NotAtLogin], Choice::AtLogin));
        }
        let mut own = vec![
            line(icons::PENCIL, Word::Properties, Choice::Properties),
            line(icons::EYE_OFF, Word::HideApp, Choice::Show(false)),
        ];
        if facts.can_remove {
            own.push(line(icons::TRASH, Word::RemoveApp, Choice::Remove));
        }
        vec![first, places, own]
    }

    fn lines_of_file(&self, entry: &Entry) -> Vec<Vec<Line>> {
        let line = |icon: Icon, word: Word, choice: Choice| (icon, self.say(word).to_string(), choice);
        let mut first = vec![line(icons::OPEN_OUTSIDE, Word::OpenIt, Choice::Open)];
        let mut others = vec![line(icons::FOLDER, Word::InFolder, Choice::InFolder)];
        if let Entry::Recent(recent) = entry {
            let command =
                apps::split(recent.command.trim_matches('\''), Some(&recent.path.to_string_lossy()));
            if command.len() > 1 && !recent.app.is_empty() {
                let name = self.say(Word::OpenIn).replace("{}", &recent.app);
                first.push((icons::APPS, name, Choice::OpenIn(command)));
            }
            others.push(line(icons::CLOSE, Word::ForgetFile, Choice::Forget));
        }
        vec![first, others]
    }

    /// Draws the choices above everything else, and does what was chosen.
    pub(super) fn show_offer(&mut self, ui: &mut Ui) {
        let Some(mut offer) = self.menu.offer.take() else { return };
        let count = offer.groups.iter().map(Vec::len).sum::<usize>();
        while ui.ctx.input.take_key(Key::Up) {
            offer.marked = Some(offer.marked.filter(|marked| *marked > 0).unwrap_or(count) - 1);
        }
        while ui.ctx.input.take_key(Key::Down) {
            offer.marked = Some(offer.marked.map_or(0, |marked| (marked + 1) % count));
        }
        let entered = ui.ctx.input.take_key(Key::Enter);
        // They are for the choices, and not for what is below them.
        ui.ctx.input.take_keys();
        ui.ctx.input.text.clear();
        let (screen, mut chosen) = (room(ui), entered.then_some(offer.marked).flatten());
        let high = LINE * count as f32 + GAP * (offer.groups.len() - 1) as f32;
        let room = screen.shrink(MARGIN + 6.0);
        // As wide as the longest line, with its icon and the edges.
        let style = TextStyle::new(13.5).max_lines(1);
        let lines = offer.groups.iter().flatten();
        let wide = lines.map(|(_, text, _)| width_of(ui, text, &style, 420.0) + 76.0).fold(WIDTH, f32::max);
        let size = vec2(wide, high + 2.0 * EDGE).min(room.size());
        let left = if self.language.starts_right() { offer.at.x - size.x } else { offer.at.x };
        let corner = vec2(
            left.clamp(room.min.x, room.max.x - size.x),
            offer.at.y.clamp(room.min.y, room.max.y - size.y),
        );
        let place = Rect::from_min_size(corner, size);
        let mut is_over = false;
        let surface = ui.surface;
        ui.layer(Order::Popup, Id::new("offer"), screen, surface, |ui| {
            let id = ui.name("beside");
            let r = ui.interact(id, screen, Sense::Press);
            is_over = r.pressed || r.secondary_clicked;
            panel(ui, "choices of the menu", place, (14.0, EDGE.into()), |ui| {
                let (area, color, tint) = (ui.area(), ui.surface.text(), self.tint());
                roll(ui, &Scroll::vertical(), area.height(), |ui| {
                    let all = ui.allocate(vec2(area.width(), high));
                    let (mut top, mut index) = (all.min.y, 0);
                    for (group, lines) in offer.groups.iter().enumerate() {
                        if group > 0 {
                            let (middle, line) = (top + GAP / 2.0, ui.surface.separator());
                            let ends = [all.min.x + 8.0, all.max.x - 8.0].map(|x| vec2(x, middle));
                            ui.painter().line(ends[0], ends[1], 1.0, line);
                            top += GAP;
                        }
                        for (icon, text, _) in lines {
                            let row = rect(all.min.x, top, all.width(), LINE - 1.0);
                            let r = spot(ui, ("offer", index), row, false);
                            if offer.marked == Some(index) {
                                told::is_at(ui, r.id);
                                ui.painter().fill(row, 10.0, tint);
                            }
                            self.line(ui, row, *icon, text, color);
                            told::tell(ui, (r.id, row), Role::MenuItem, text, |node| node);
                            if r.clicked {
                                chosen = Some(index);
                            }
                            (top, index) = (top + LINE, index + 1);
                        }
                    }
                });
            });
        });
        let is_inside = ui.ctx.input.pointer.is_some_and(|at| place.contains(at));
        let choice = chosen.and_then(|index| offer.groups.iter().flatten().nth(index));
        if let Some((.., choice)) = choice {
            let choice = choice.clone();
            ui.ctx.request_repaint();
            self.choose_offer(&offer.entry, choice);
        } else if !is_over || is_inside {
            self.menu.offer = Some(offer);
        }
    }

    fn choose_offer(&mut self, entry: &Entry, choice: Choice) {
        let path = match entry {
            Entry::File(path, _) => path.clone(),
            Entry::Recent(recent) => recent.path.clone(),
            _ => PathBuf::new(),
        };
        match (entry, choice) {
            (_, Choice::Open) => self.open_entry(entry, false),
            (_, Choice::Action(command) | Choice::OpenIn(command)) => {
                self.open = None;
                apps::start(&command);
            }
            (_, Choice::InFolder) => {
                self.open = None;
                show_in_folder(&path);
            }
            (_, Choice::Forget) => self.forget_files(Some(path)),
            (Entry::App(app), choice) => self.choose_for_app(app, choice),
            _ => {}
        }
    }

    fn choose_for_app(&mut self, app: &App, choice: Choice) {
        let id = app.id.clone();
        match choice {
            Choice::OtherCard => {
                self.open = None;
                self.begin_on(app, true);
            }
            Choice::Favorite(on) => {
                self.menu.favorites.retain(|known| *known != id);
                if on {
                    self.menu.favorites.push(id);
                }
                self.keep_favorites();
            }
            Choice::Pin(on) => self.pin(&id, on),
            Choice::Desktop => {
                let copy = move || launchers::to_desktop(&id).map_err(|error| (id, error));
                self.worker.change("launcher", copy, |_, done| {
                    if let Err((id, error)) = done {
                        eprintln!("{id} does not come to the desktop: {error}");
                    }
                });
            }
            Choice::AtLogin(on) => {
                let language = self.language.clone();
                let set = move || startup::set_program(&id, on, language.keys()).map_err(|error| (id, error));
                self.worker.change("launcher", set, |_, done| {
                    if let Err((id, error)) = done {
                        eprintln!("{id} at the login: {error}");
                    }
                });
            }
            Choice::Properties => self.open_form(app),
            Choice::Show(on) => {
                let language = self.language.clone();
                self.change_launcher(move || {
                    let (now, _) = launchers::read(&id, &language).ok_or(std::io::ErrorKind::NotFound)?;
                    launchers::change(&id, &launchers::Launcher { shown: on, ..now }, &language)
                });
            }
            Choice::Remove => {
                self.open = None;
                self.worker.change("launcher", move || remove(&id), |_, ()| {});
            }
            _ => {}
        }
    }

    /// Does something with the file of a program, and reads all of them again. An error is shown in the form.
    pub(super) fn change_launcher(&mut self, work: impl FnOnce() -> std::io::Result<()> + Send + 'static) {
        self.worker.change("launcher", work, |shell, done| {
            if let Err(error) = done {
                eprintln!("the program stays as it is: {error}");
                shell.fail_form(&error.to_string());
                return;
            }
            shell.menu.form = None;
            shell.read_apps();
        });
    }

    pub(super) fn keep_favorites(&mut self) {
        self.menu.found = None;
        keep("favorites", &self.menu.favorites.iter().map(|id| format!("{id}\n")).collect::<String>());
    }
}

/// The program for programs that shows one by its name, and how it is told that.
fn store() -> Option<[&'static str; 2]> {
    [["gnome-software", "--details"], ["plasma-discover", "--application"]]
        .into_iter()
        .find(|[program, _]| apps::is_there(program))
}

/// A file that only the person has goes to the trash. Everything else is removed where programs are installed,
/// which asks first and knows what else would go.
fn remove(id: &str) {
    if let Some(file) = launchers::own_file(id) {
        _ = apps::call(&["gio", "trash", "--", &file.to_string_lossy()]);
    } else if let Some([program, word]) = store() {
        run(&[program, &format!("{word}={id}.desktop")]);
    }
}

/// The file manager marks the file, if it can.
fn show_in_folder(path: &Path) {
    let address = crate::desk::address_of(path);
    let folder = path.parent().unwrap_or(path).to_string_lossy().into_owned();
    std::thread::spawn(move || {
        let show = || {
            let bus = crate::dbus::Builder::session().method_timeout(Duration::from_secs(5)).build()?;
            let name = "org.freedesktop.FileManager1";
            let place = "/org/freedesktop/FileManager1";
            bus.call_method(Some(name), place, Some(name), "ShowItems", &(vec![&address], ""))?;
            zbus::Result::Ok(())
        };
        if show().is_err() {
            run(&["gio", "open", &folder]);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use alovira::input::Event;

    fn choices(groups: Vec<Vec<Line>>) -> Vec<Choice> {
        groups.into_iter().flatten().map(|(.., choice)| choice).collect()
    }

    #[test]
    fn a_program_offers_what_can_be_done_with_it() {
        let mut shell = Shell { language: Language::new(0), ..Default::default() };
        let app = App::unknown("a", "A", None);
        let facts = |at_login: bool, can_remove: bool| Facts {
            actions: vec![("new".into(), "New".into(), vec!["a".into()])],
            at_login: Some(at_login),
            can_remove,
        };
        let has = |groups: Vec<Vec<Line>>, choice: Choice| choices(groups).contains(&choice);
        assert!(has(shell.lines_of_app(&app, facts(false, false)), Choice::Favorite(true)));
        assert!(has(shell.lines_of_app(&app, facts(true, false)), Choice::AtLogin(false)));
        assert!(!has(shell.lines_of_app(&app, facts(true, false)), Choice::Remove));
        assert!(!has(shell.lines_of_app(&app, facts(true, true)), Choice::OtherCard));
        shell.devices.cards = Some(crate::system::cards::two());
        shell.menu.favorites = vec!["a".to_string()];
        shell.pins = vec!["a".to_string()];
        let all = choices(shell.lines_of_app(&app, facts(false, true)));
        for choice in [Choice::Favorite(false), Choice::Pin(false), Choice::OtherCard, Choice::Remove] {
            assert!(all.contains(&choice), "{choice:?}");
        }
        // One that is hidden can only be started, or come back.
        shell.menu.hidden = vec![app.clone()];
        let all = choices(shell.lines_of_app(&app, facts(false, true)));
        assert!(all.contains(&Choice::Show(true)) && !all.contains(&Choice::Properties));
    }

    #[test]
    fn a_file_opens_with_the_program_that_used_it() {
        let shell = Shell { language: Language::new(0), ..Default::default() };
        let recent = |command: &str| {
            Entry::Recent(Recent {
                path: "/a b.txt".into(),
                app: "Mousepad".into(),
                command: command.into(),
                ..Default::default()
            })
        };
        let lines = shell.lines_of_file(&recent("'mousepad %u'"));
        let command = ["mousepad", "/a b.txt"].map(str::to_string).to_vec();
        assert_eq!(
            (lines[0][1].1.as_str(), &lines[0][1].2),
            ("Open with Mousepad", &Choice::OpenIn(command))
        );
        assert_eq!(shell.lines_of_file(&recent(""))[0].len(), 1);
        assert_eq!(shell.lines_of_file(&Entry::File("/a".into(), false)).concat().len(), 2);
    }

    #[test]
    fn the_arrows_go_round() {
        let mut ctx = Context::new(alovira::text::TextEngine::new());
        let mut shell = Shell { open: Some(View::Start), screen: (1366, 768), ..Default::default() };
        // With two of them, a step back is as long as one on.
        for entry in [Entry::File("/no/a.txt".into(), false), Entry::Recent(Recent::default())] {
            shell.offer_entry(&entry, Vec2::ZERO);
            let last = shell.menu.offer.as_ref().map_or(0, |offer| offer.groups.iter().flatten().count()) - 1;
            for (key, wanted) in
                [(Key::Up, last), (Key::Down, 0), (Key::Down, 1), (Key::Up, 0), (Key::Up, last)]
            {
                crate::shell::tests::frame(&mut shell, &mut ctx, View::Start, vec![Event::Key(key)]);
                assert_eq!(shell.menu.offer.as_ref().and_then(|offer| offer.marked), Some(wanted));
            }
        }
    }
}
