//! What the start menu lists: the programs of a shelf, or everything that a search finds, the best first.

use super::*;
use crate::find;
use crate::units;

/// So many programs a search shows at most, if there is something else besides.
const PROGRAMS: usize = 12;
/// So many of anything else.
const OTHERS: usize = 5;

/// One line or field of the list.
#[derive(Clone)]
pub(in crate::shell) enum Entry {
    App(App),
    /// The result of a sum.
    Sum(String),
    /// In seconds, and whether messages wait meanwhile.
    Timer(u64, bool),
    /// Of the settings.
    Page((settings::Page, &'static str, Word)),
    /// With whether it is a folder.
    File(PathBuf, bool),
    /// One that is open: its number, its title and its program.
    Window(u32, String, App),
    Deed(deeds::Deed),
    /// What an extension has found: its identifier, and that.
    Extra(String, extras::Found),
    /// A program that is not installed.
    Try(String),
    Place(Place),
    Recent(Recent),
    /// A line for `Shell::run_line`.
    Command(String),
    /// Empties the list of the last files.
    Clear,
    /// Shows the programs that the person has hidden, or no longer, and how many there are.
    Hidden(usize, bool),
}

pub(super) struct Group {
    pub title: Option<Word>,
    /// How many stand side by side, and how high each of them is.
    pub columns: usize,
    pub high: f32,
    pub entries: Vec<Entry>,
}

/// Where something of the list stands, from its start.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Spot {
    pub top: f32,
    pub high: f32,
    pub column: usize,
    pub columns: usize,
}

#[derive(Default)]
pub(super) struct Found {
    pub entries: Vec<Entry>,
    pub spots: Vec<Spot>,
    pub titles: Vec<(f32, Word)>,
    pub high: f32,
}

pub(super) const TITLE: f32 = 28.0;

impl Found {
    pub fn new(groups: Vec<Group>) -> Self {
        let mut found = Self::default();
        for group in groups.into_iter().filter(|group| !group.entries.is_empty()) {
            if let Some(title) = group.title {
                found.titles.push((found.high, title));
                found.high += TITLE;
            }
            let (columns, high) = (group.columns.max(1), group.high);
            let rows = group.entries.len().div_ceil(columns);
            for (index, entry) in group.entries.into_iter().enumerate() {
                let top = found.high + high * (index / columns) as f32;
                found.spots.push(Spot { top, high, column: index % columns, columns });
                found.entries.push(entry);
            }
            found.high += high * rows as f32;
        }
        found
    }

    /// The one that an arrow reaches: in the row above or below, the nearest one.
    pub fn step(&self, from: usize, way: Way) -> usize {
        let Some(now) = self.spots.get(from) else { return 0 };
        let last = self.spots.len() - 1;
        let row = match way {
            Way::Back => return from.saturating_sub(1),
            Way::On => return (from + 1).min(last),
            Way::Up => self.spots[..from].iter().rev().map(|spot| spot.top).find(|top| *top < now.top),
            Way::Down => self.spots[from..].iter().map(|spot| spot.top).find(|top| *top > now.top),
        };
        let Some(row) = row else { return from };
        let middle = |spot: &Spot| (spot.column as f32 + 0.5) / spot.columns as f32;
        let far = |spot: &Spot| (middle(spot) - middle(now)).abs();
        let there = self.spots.iter().enumerate().filter(|(_, spot)| spot.top == row);
        there.min_by(|(_, a), (_, b)| far(a).total_cmp(&far(b))).map_or(from, |(index, _)| index)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Way {
    Back,
    On,
    Up,
    Down,
}

/// Those that fit, the best first, and how well that one does.
fn best<T>(all: impl IntoIterator<Item = T>, fits: impl Fn(&T) -> u32, most: usize) -> (u32, Vec<T>) {
    let mut found: Vec<(u32, T)> =
        all.into_iter().map(|one| (fits(&one), one)).filter(|(score, _)| *score > 0).collect();
    found.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    let score = found.first().map_or(0, |(score, _)| *score);
    (score, found.into_iter().take(most).map(|(_, one)| one).collect())
}

impl Shell {
    /// How many programs stand side by side in a list that is so wide.
    pub(super) fn menu_columns(&self, width: f32) -> usize {
        const LEAST: f32 = 140.0;
        (self.style.menu_columns as usize).min((width / LEAST) as usize).max(1)
    }

    /// How large the icons are, and how high the rows of the programs.
    pub(super) fn menu_sizes(&self) -> (f32, f32) {
        [(24.0, 38.0), (32.0, ROW), (48.0, 64.0)][self.style.menu_icons.min(2)]
    }

    /// The favorites of the person that are installed.
    pub(super) fn favorites(&self) -> Vec<App> {
        self.known(&self.menu.favorites).cloned().collect()
    }

    /// The most used ones first, if the person wants that.
    fn in_order(&self, mut apps: Vec<App>) -> Vec<App> {
        if self.style.menu_often {
            apps.sort_by(|a, b| self.menu.habits.worth(&b.id).total_cmp(&self.menu.habits.worth(&a.id)));
        }
        apps
    }

    pub(super) fn look_for(&self, wanted: &str, columns: usize) -> Found {
        if wanted.is_empty() { self.of_shelf(columns) } else { self.search_for(wanted, columns) }
    }

    fn of_shelf(&self, columns: usize) -> Found {
        let high = self.menu_sizes().1;
        let apps = |apps: Vec<App>| Group {
            title: None,
            columns,
            high,
            entries: apps.into_iter().map(Entry::App).collect(),
        };
        let lines = |entries: Vec<Entry>| Group { title: None, columns: 1, high: ROW, entries };
        Found::new(match self.shelf {
            Shelf::Favorites => vec![apps(self.favorites())],
            Shelf::All => {
                let (hidden, is_open) = (&self.menu.hidden, self.menu.shows_hidden);
                let door = (!hidden.is_empty()).then_some(Entry::Hidden(hidden.len(), is_open));
                let shown = if is_open { hidden.clone() } else { Vec::new() };
                vec![apps(self.in_order(self.apps.clone())), lines(door.into_iter().collect()), apps(shown)]
            }
            Shelf::Of(group) => {
                let all = self.apps.iter().filter(|app| app.group == group).cloned().collect();
                vec![apps(self.in_order(all))]
            }
            Shelf::Places => {
                let mut places = lines(self.menu.places.iter().cloned().map(Entry::Place).collect());
                places.columns = columns;
                vec![places]
            }
            Shelf::Recent => {
                let mut files: Vec<Entry> = self.menu.recent.iter().cloned().map(Entry::Recent).collect();
                if !files.is_empty() {
                    files.push(Entry::Clear);
                }
                vec![lines(files)]
            }
        })
    }

    /// `typed` as the person has written it: a command is not in small letters.
    fn search_for(&self, typed: &str, columns: usize) -> Found {
        let wanted = &typed.to_lowercase();
        let comma = self.language.has_comma();
        // The result of a sum is what was asked for, even if a program has such a name.
        let mut first = Vec::new();
        if let Some(length) = timer::time_in(wanted) {
            first.extend([Entry::Timer(length, false), Entry::Timer(length, true)]);
        }
        first.extend(find::sum(wanted, comma).or_else(|| units::convert(wanted, comma)).map(Entry::Sum));

        let mut groups: Vec<(u32, Group)> = Vec::new();
        let mut add = |score: u32, title: Word, entries: Vec<Entry>| {
            groups.push((score, Group { title: Some(title), columns: 1, high: ROW, entries }));
        };
        let all = self.windows_for(wanted);
        let (score, windows) =
            best(all, |(_, title, app)| find::fits(title, wanted).max(app.fits(wanted)), OTHERS);
        let entry = |(number, title, app)| Entry::Window(number, title, app);
        add(score, Word::OpenWindow, windows.into_iter().map(entry).collect());

        let says = |word: Word| find::fits(self.say(word), wanted).max(find::fits(word.english(), wanted));
        let (score, deeds) = best(self.deeds_for(wanted), |deed| says(deed.name).max(1), OTHERS);
        add(score, Word::Tools, deeds.into_iter().map(Entry::Deed).collect());
        // One that is found by a setting on it has another name.
        let (score, pages) = best(self.pages_for(wanted), |(_, _, word)| says(*word).max(20), OTHERS);
        add(score, Word::Settings, pages.into_iter().map(Entry::Page).collect());

        let extras = self.found_by_extras();
        let (score, extras) = best(extras, |(_, found)| find::fits(&found.title, wanted).max(1), OTHERS);
        add(score, Word::Extensions, extras.into_iter().map(|(id, one)| Entry::Extra(id, one)).collect());

        let places = self.menu.places.iter().filter(|_| self.style.menu_places).cloned();
        let (score, places) = best(places, |place| find::fits(self.name_of_place(place), wanted), OTHERS);
        let recent = self.menu.recent.iter().filter(|_| self.style.menu_recent).cloned();
        let name = |path: &Path| path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let (of_recent, recent) = best(recent, |file| find::fits(&name(&file.path), wanted), OTHERS);
        // Nothing is there twice.
        let is_known = |path: &PathBuf| {
            recent.iter().any(|recent| recent.path == *path)
                || places.iter().any(|place| Path::new(&place.address) == path)
        };
        // Asked once, and not whenever it is drawn.
        let file = |path: PathBuf| {
            let is_folder = path.is_dir();
            Entry::File(path, is_folder)
        };
        let files = self.files.find(wanted, 8 + 2 * OTHERS).into_iter().filter(|path| !is_known(path));
        let (of_files, files) = best(files, |path| find::fits(&name(path), wanted), 8);
        add(score, Word::Places, places.into_iter().map(Entry::Place).collect());
        add(of_recent, Word::LastFiles, recent.into_iter().map(Entry::Recent).collect());
        add(of_files.saturating_sub(1), Word::Files, files.into_iter().map(file).collect());

        let program = typed.split_whitespace().next().unwrap_or_default();
        let is_command = self.menu.commands.binary_search_by(|name| name.as_str().cmp(program)).is_ok();
        // Most of them are programs that the menu has already, and the last thing that somebody means.
        let command = is_command.then(|| Entry::Command(typed.to_string()));
        add(1, Word::RunCommand, command.into_iter().collect());

        groups.retain(|(_, group)| !group.entries.is_empty());
        let most = if groups.is_empty() { usize::MAX } else { PROGRAMS };
        let mut apps = self.apps.clone();
        apps.sort_by(|a, b| self.menu.habits.worth(&b.id).total_cmp(&self.menu.habits.worth(&a.id)));
        let (score, apps) = best(apps, |app| app.fits(wanted), most);
        let high = self.menu_sizes().1;
        let apps = Group {
            title: Some(Word::Apps),
            columns,
            high,
            entries: apps.into_iter().map(Entry::App).collect(),
        };
        // Of two that fit as well, a program is more likely what is meant.
        groups.insert(0, (score, apps));
        groups.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
        let mut groups: Vec<Group> = groups.into_iter().map(|(_, group)| group).collect();
        // The last hope: Debian may have it, if this is Undora OS.
        if self.whole && first.is_empty() && groups.iter().all(|group| group.entries.is_empty()) {
            first.push(Entry::Try(wanted.clone()));
        }
        groups.insert(0, Group { title: None, columns: 1, high: ROW, entries: first });
        Found::new(groups)
    }

    pub(super) fn name_of_place<'a>(&self, place: &'a Place) -> &'a str {
        if place.name.is_empty() { self.say(Word::HomeFolder) } else { &place.name }
    }

    /// Opens what was chosen. Whether the menu has done its work.
    pub(super) fn open_entry(&mut self, entry: &Entry, in_terminal: bool) {
        self.open = None;
        match entry {
            Entry::App(app) => self.begin(app),
            Entry::Sum(result) => run(&["wl-copy", "--", result]),
            Entry::Timer(length, focus) => self.start_timer(*length, *focus),
            Entry::Page((page, ..)) => {
                self.turn_to(*page);
                self.settings.is_open = true;
                self.toggle(View::Settings);
            }
            Entry::Window(number, ..) => self.wishes.push(Wish::Activate(*number)),
            Entry::Deed(deed) => self.do_deed(deed),
            Entry::Extra(id, found) => self.choose_extra(id, found),
            Entry::Try(name) => run(&["undora", "try", name]),
            Entry::File(path, _) => open_file(path),
            Entry::Recent(recent) => open_file(&recent.path),
            Entry::Place(place) => run(&["gio", "open", &place.address]),
            Entry::Command(line) => self.run_line(line.clone(), in_terminal),
            Entry::Clear => {
                self.open = Some(View::Start);
                self.forget_files(None);
            }
            Entry::Hidden(..) => {
                self.open = Some(View::Start);
                self.menu.shows_hidden = !self.menu.shows_hidden;
                self.menu.found = None;
            }
        }
    }

    /// Takes one file out of the list of the last ones, or all.
    pub(in crate::shell) fn forget_files(&mut self, path: Option<PathBuf>) {
        self.menu.recent.retain(|recent| path.as_ref().is_some_and(|path| recent.path != *path));
        self.menu.found = None;
        // What is being read now still has them.
        self.worker.forget("recent");
        self.worker.change("forget", move || crate::recent::forget(path), |_, ()| {});
    }

    /// What stands in the list for something that is no program: a drawing, its name and a note.
    fn words_of(&self, entry: &Entry) -> (&'static str, String, String) {
        let say = |word: Word| self.say(word).to_string();
        match entry {
            Entry::App(app) => ("", app.name.clone(), String::new()),
            Entry::Sum(result) => ("calculator", result.clone(), say(Word::Copy)),
            Entry::Timer(length, focus) => {
                let (icon, word, note) = if *focus {
                    ("focus", Word::Focus, Word::DoNotDisturb)
                } else {
                    ("timer", Word::Timer, Word::OnTheBar)
                };
                (icon, format!("{} {}", self.say(word), timer::clock(*length)), say(note))
            }
            Entry::Page((_, icon, word)) => (*icon, say(*word), String::new()),
            Entry::Window(_, title, app) => ("", title.clone(), app.name.clone()),
            Entry::Deed(deed) => {
                let state = self.is_done(deed).map(|done| if done { Word::On } else { Word::Off });
                ("", say(deed.name), state.map(say).unwrap_or_default())
            }
            Entry::Extra(id, found) => ("extensions", found.title.clone(), self.about_found(id, found)),
            Entry::Try(name) => ("try", name.clone(), say(Word::TryOut)),
            Entry::File(path, is_folder) => words_of_file(path, *is_folder, ""),
            Entry::Recent(recent) => words_of_file(&recent.path, recent.is_folder, &recent.app),
            Entry::Place(place) => {
                (place.drawing, self.name_of_place(place).to_string(), short_path(&place.address))
            }
            Entry::Command(line) => ("terminal", line.clone(), String::new()),
            Entry::Clear => ("", say(Word::ClearList), String::new()),
            Entry::Hidden(count, _) => {
                ("", format!("{} ({count})", self.say(Word::HiddenApps)), String::new())
            }
        }
    }

    /// The name and the note, for somebody who hears them.
    pub(super) fn name_of_entry(&self, entry: &Entry) -> String {
        let (_, name, note) = self.words_of(entry);
        if note.is_empty() { name } else { format!("{name}, {note}") }
    }

    pub(super) fn show_entry(&self, ui: &mut Ui, place: Rect, entry: &Entry) {
        let (color, quiet) = (ui.surface.text(), ui.surface.secondary());
        let size = if matches!(entry, Entry::App(_)) { self.menu_sizes().0 } else { 32.0 };
        let top = place.min.y + (place.height() - size) / 2.0;
        let sign = self.turn(place, rect(place.min.x + 8.0, top, size, size));
        let (drawing, name, note) = self.words_of(entry);
        match entry {
            Entry::App(app) | Entry::Window(.., app) => show_icon(ui, sign, app),
            Entry::Deed(deed) => ui.painter().icon(sign.center(), 20.0, deed.icon, color),
            Entry::Clear => ui.painter().icon(sign.center(), 18.0, icons::TRASH, quiet),
            Entry::Hidden(_, is_open) => {
                let icon = if *is_open { icons::EYE_OFF } else { icons::EYE };
                ui.painter().icon(sign.center(), 18.0, icon, quiet);
            }
            Entry::Extra(id, found) if self.show_extra_sign(ui, id, sign.shrink(5.0), &found.icon, color) => {
            }
            _ => show_drawing(ui, sign, drawing),
        }
        let (left, mut width) = (size + 18.0, place.width() - size - 28.0);
        if let Entry::App(app) = entry
            && self.menu.habits.is_new(&app.id)
        {
            width -= self.show_new(ui, place) + 6.0;
        }
        let text = |top: f32, high: f32| rect(place.min.x + left, place.min.y + top, width, high);
        let color = if matches!(entry, Entry::Clear | Entry::Hidden(..)) { quiet } else { color };
        let style = TextStyle::new(13.5);
        if note.is_empty() {
            let lines = if place.height() < 40.0 { 1 } else { 2 };
            let whole = self.turn(place, text(0.0, place.height()));
            return self.write(ui, whole, &name, style.max_lines(lines), color);
        }
        self.write(ui, self.turn(place, text(4.0, 20.0)), &name, style.max_lines(1), color);
        let small = TextStyle::new(11.5).max_lines(1);
        self.write(ui, self.turn(place, text(23.0, 20.0)), &note, small, quiet);
    }

    /// Says that a program came not long ago. Returns how wide that is.
    fn show_new(&self, ui: &mut Ui, place: Rect) -> f32 {
        let style = TextStyle::new(10.5).weight(Weight::Bold).max_lines(1);
        let word = self.say(Word::NewApp);
        let width = width_of(ui, word, &style, 60.0) + 12.0;
        let sign = rect(place.max.x - width - 6.0, place.center().y - 9.0, width, 18.0);
        let (sign, accent) = (self.turn(place, sign), ui.ctx.theme.accent);
        ui.painter().fill(sign, Corners::Capsule, accent);
        write(ui, sign, word, style, accent.contrasting(), 0.5);
        width
    }
}

fn open_file(path: &Path) {
    run(&["gio", "open", &crate::desk::address_of(path)]);
}

/// With `~` for the home folder.
fn short_path(path: &str) -> String {
    let home = std::env::var("HOME").unwrap_or_default();
    match path.strip_prefix(home.as_str()).filter(|_| !home.is_empty()) {
        Some(rest) if rest.is_empty() || rest.starts_with('/') => format!("~{rest}"),
        _ => path.to_string(),
    }
}

fn words_of_file(path: &Path, is_folder: bool, app: &str) -> (&'static str, String, String) {
    let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let folder = path.parent().map(|folder| short_path(&folder.to_string_lossy())).unwrap_or_default();
    let icon = if is_folder { "folder" } else { undora_shared::page::drawing_of(&name) };
    (icon, name, if app.is_empty() { folder } else { format!("{app} · {folder}") })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(name: &str) -> Entry {
        Entry::Sum(name.to_string())
    }

    fn group(title: Option<Word>, columns: usize, count: usize) -> Group {
        Group {
            title,
            columns,
            high: 48.0,
            entries: (0..count).map(|index| line(&index.to_string())).collect(),
        }
    }

    #[test]
    fn arrows_find_the_nearest_in_the_next_row() {
        // 0 1 / 2 | 3 | 4 5 6
        let groups = [group(Some(Word::Apps), 2, 3), group(None, 1, 0), group(None, 1, 1), group(None, 3, 3)];
        let found = Found::new(groups.into());
        assert_eq!((found.titles.len(), found.high), (1, TITLE + 4.0 * 48.0));
        let steps = |from: usize| [Way::Back, Way::On, Way::Up, Way::Down].map(|way| found.step(from, way));
        assert_eq!(steps(0), [0, 1, 0, 2]);
        assert_eq!(steps(1), [0, 2, 1, 2]);
        assert_eq!(steps(2), [1, 3, 0, 3]);
        assert_eq!(steps(3), [2, 4, 2, 5]);
        assert_eq!(steps(6), [5, 6, 3, 6]);
        assert_eq!(Found::new(Vec::new()).step(3, Way::Down), 0);
    }

    fn app(id: &str) -> App {
        App::unknown(id, id, None)
    }

    #[test]
    fn a_search_begins_with_the_best() {
        let mut shell = Shell { language: Language::new(0), ..Default::default() };
        shell.apps = vec![app("Bluefish"), app("Paint"), app("Printer")];
        shell.menu.commands = Rc::new(vec!["paint".to_string(), "true".to_string()]);
        (shell.style.menu_places, shell.style.menu_recent) = (true, true);
        let place =
            |name: &str| Place { name: name.into(), address: format!("/no/{name}"), drawing: "folder" };
        shell.menu.places = vec![place("Paint pictures"), place("Bluetooth")];
        let names = |wanted: &str| -> Vec<String> {
            shell.look_for(wanted, 2).entries.iter().map(|entry| shell.words_of(entry).1).collect()
        };
        // The page of the settings is called just so.
        assert_eq!(names("bluetooth")[0], "Bluetooth");
        assert!(matches!(shell.look_for("bluetooth", 2).entries[0], Entry::Page(_) | Entry::Place(_)));
        assert_eq!(names("paint")[..2], ["Paint", "Paint pictures"]);
        assert_eq!(names("paint").last().unwrap(), "paint");
        assert_eq!(names("true --x"), ["true --x"]);
        // A sum comes before everything, and nothing is found twice.
        assert_eq!(names("2*3")[0], "6");
        assert!(names("no such thing").is_empty());
    }

    #[test]
    fn what_is_used_most_can_come_first() {
        let mut shell = Shell { apps: vec![app("a"), app("b"), app("c")], ..Default::default() };
        shell.menu.habits.meet(["a", "b", "c"].into_iter());
        shell.menu.habits.start("c");
        shell.shelf = Shelf::All;
        let names = |shell: &Shell| -> Vec<String> {
            shell.look_for("", 2).entries.iter().map(|entry| shell.words_of(entry).1).collect()
        };
        assert_eq!(names(&shell), ["a", "b", "c"]);
        shell.style.menu_often = true;
        assert_eq!(names(&shell), ["c", "a", "b"]);
    }

    #[test]
    fn every_list_can_be_empty() {
        let mut shell = Shell::default();
        for shelf in
            [Shelf::Favorites, Shelf::All, Shelf::Of(apps::Group::Media), Shelf::Places, Shelf::Recent]
        {
            shell.shelf = shelf;
            assert!(shell.look_for("", 2).entries.is_empty(), "{shelf:?}");
        }
        assert_eq!([shell.menu_columns(100.0), shell.menu_columns(900.0)], [1, 2]);
    }
}
