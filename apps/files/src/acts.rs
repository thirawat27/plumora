//! Does what somebody wants.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use plumora_base::complain;
use plumora_deeds::{Archive, Deed, Job, Kind};
use plumora_files::is_name;
use plumora_look::programs::{Start, StartError, Target, open, run_line};
use plumora_look::words::to_say;
use plumora_look::{Ask, Desktop, Field};

use crate::does::Does;
use crate::drives;
use crate::entry::{Entry, Place};
use crate::naming::Naming;
use crate::notice::Notice;
use crate::over::{Dialog, kind_of_file};
use crate::settled::set_view;
use crate::state::{Files, Typing};
use crate::top::path_text;
use crate::work::{Is, Task};

/// Nobody wants so many windows at once without a question, and each program is one.
const MOST_OPENED: usize = 20;

impl Files {
    pub fn can_undo(&self) -> bool {
        self.history.can_undo() && !self.is_turning_back()
    }

    pub fn can_redo(&self) -> bool {
        self.history.can_redo() && !self.is_turning_back()
    }

    /// Two at once would get into the way of each other.
    fn is_turning_back(&self) -> bool {
        self.works.all.iter().any(|work| matches!(work.is, Is::Undo | Is::Redo))
    }

    pub fn deed(&mut self, deed: Deed, _: &mut Desktop) {
        self.works.begin(Task::Deed(deed), Is::New);
    }

    pub fn trash(&mut self, paths: Vec<PathBuf>) {
        if !paths.is_empty() {
            self.works.begin(Task::Deed(Deed::Trash(paths)), Is::New);
        }
    }

    pub fn does(&mut self, does: Does, time: f64, desktop: &mut Desktop) {
        let mut view = self.view;
        match does {
            Does::Open => self.open_taken(desktop),
            Does::OpenInTab => {
                let folders = self.seen().taken().into_iter().filter(|entry| entry.is_folder);
                let folders: Vec<PathBuf> = folders.map(|entry| entry.path.clone()).collect();
                folders.into_iter().for_each(|folder| self.open_tab(Place::Folder(folder)));
            }
            Does::OpenBeside => {
                let folder = self.seen().only().filter(|entry| entry.is_folder).map(|entry| entry.path.clone());
                if let Some(folder) = folder {
                    self.beside(Place::Folder(folder));
                }
            }
            Does::OpenWith => self.open_with(desktop),
            Does::ShowThere => {
                let path = self.seen().only().map(|entry| entry.path.clone());
                if let Some((path, folder)) = path.and_then(|path| Some((path.clone(), path.parent()?.to_path_buf()))) {
                    self.typing = None;
                    self.pane().go(Place::Folder(folder));
                    self.pane().want(&[path]);
                }
            }
            Does::Preview => self.open_preview(),
            Does::Cut | Does::Copy => self.copy(does == Does::Cut),
            Does::Paste => self.ask = Some(Ask::Paste),
            Does::CopyPath => {
                let paths = self.seen().paths();
                let lines: Vec<String> = paths.iter().map(|path| path_text(path)).collect();
                self.ask = Some(Ask::CopyText(lines.join("\n")));
            }
            Does::Rename => self.rename(time),
            Does::Trash if self.seen().place == Place::Trash => self.erase(),
            Does::Trash => {
                let paths = self.seen().paths();
                self.trash(paths);
            }
            Does::Erase => self.erase(),
            Does::Restore => {
                let all: Vec<_> = self.seen().taken().iter().filter_map(|entry| entry.trashed.clone()).collect();
                let (known, unknown): (Vec<_>, Vec<_>) =
                    all.into_iter().partition(|what| !what.from.as_os_str().is_empty());
                if !unknown.is_empty() {
                    let text = "Nobody knows where it was. It can be pulled to another folder.";
                    self.notice = Some(Notice::new(desktop.words.say(text)));
                }
                if !known.is_empty() {
                    self.works.begin(Task::Deed(Deed::Restore(known)), Is::New);
                }
            }
            Does::EmptyTrash => {
                let all: Vec<_> = self.seen().everything().filter_map(|entry| entry.trashed.clone()).collect();
                if !all.is_empty() {
                    self.dialog = Some(Dialog::Erase { trashed: all, paths: Vec::new(), is_all: true });
                }
            }
            Does::NewFolder | Does::NewFile => {
                let is_folder = does == Does::NewFolder;
                let name = if is_folder { to_say("New folder") } else { to_say("New text file") };
                let name = desktop.words.say(name);
                let name = if is_folder { name.to_string() } else { format!("{name}.txt") };
                if let Some(folder) = self.seen().place.folder().map(Path::to_path_buf) {
                    self.works.begin(Task::Make { folder, name, is_folder }, Is::Made);
                }
            }
            Does::All => {
                let pane = self.pane();
                pane.chosen.set(pane.keys());
            }
            Does::Undo | Does::Redo => {
                let is_undo = does == Does::Undo;
                let can = if is_undo { self.can_undo() } else { self.can_redo() };
                let deed = can.then(|| if is_undo { self.history.undo() } else { self.history.redo() }).flatten();
                if let Some(deed) = deed {
                    self.works.begin(Task::Deed(deed), if is_undo { Is::Undo } else { Is::Redo });
                }
            }
            Does::Pack(kind) => self.pack(kind),
            Does::Unpack => {
                let archives = self.seen().paths();
                if let Some(into) = self.seen().place.folder().map(Path::to_path_buf) {
                    self.works.begin(Task::Unpack { archives, into }, Is::New);
                }
            }
            Does::About => {
                let mut paths = self.seen().paths();
                if paths.is_empty() {
                    paths.extend(self.seen().place.folder().map(Path::to_path_buf));
                }
                self.open_about(paths, desktop);
            }
            Does::Again => self.pane().again(),
            Does::Sort(order) => view.order = order,
            Does::Turn => view.is_turned = !view.is_turned,
            Does::AsList(is) => view.is_list = is,
            Does::Hidden => view.shows_hidden = !view.shows_hidden,
            Does::Aside => view.has_preview = self.turn_aside(desktop),
            Does::Side => self.shows_side = !self.shows_side,
            Does::TwoSides => {
                let tab = &mut self.tabs[self.at];
                if tab.sides.len() > 1 {
                    // The one that somebody uses stays.
                    let used = tab.sides.swap_remove(tab.at);
                    (tab.sides, tab.at) = (vec![used], 0);
                } else {
                    let place = self.seen().place.clone();
                    self.beside(place);
                }
            }
            Does::OtherSide => {
                let tab = &mut self.tabs[self.at];
                tab.at = (tab.at + 1) % tab.sides.len();
            }
            Does::ToOther { moves } => {
                let folder = self.other().and_then(|other| other.place.folder()).map(Path::to_path_buf);
                let paths = self.seen().paths();
                if let Some(folder) = folder.filter(|_| !paths.is_empty()) {
                    let kind = if moves { Kind::Move } else { Kind::Copy };
                    self.deed(Deed::Do(Job::into_folder(kind, &paths, &folder)), desktop);
                }
            }
            Does::NewTab => {
                let place = self.seen().place.clone();
                self.open_tab(place);
            }
            Does::CloseTab => self.close_tab(self.at),
            Does::NextTab { is_back } => {
                let count = self.tabs.len();
                self.at = (self.at + if is_back { count - 1 } else { 1 }) % count;
            }
            Does::Search => {
                let can = self.seen().place.folder().is_some();
                let text = match &self.seen().place {
                    Place::Found(_, text) => text.clone(),
                    _ => String::new(),
                };
                let mut field = Field::default().with(&text, text.len());
                field.begin(time);
                self.typing = can.then_some(Typing::Search(field, true));
            }
            Does::Path => {
                let text = self.seen().place.folder().map(path_text).unwrap_or_default();
                let mut field = Field::new(None, 4096).with(&text, text.len());
                field.begin(time);
                self.typing = Some(Typing::Path(field));
            }
            Does::Back => self.leads(crate::pane::Pane::back),
            Does::On => self.leads(crate::pane::Pane::on),
            Does::Up => {
                if let Some(above) = self.seen().above() {
                    self.leads(|pane| pane.go(Place::Folder(above)));
                }
            }
            Does::Go(path) => self.go(path),
            Does::GoTrash => self.leads(|pane| pane.go(Place::Trash)),
            Does::Connect => {
                let mut field = Field::new(None, 1000);
                field.begin(time);
                self.dialog = Some(Dialog::Connect(field));
            }
            Does::Command(at) => self.run_command(at, desktop),
            Does::Commands => self.open_commands(),
            Does::Terminal => {
                if let Some(folder) = self.seen().place.folder() {
                    // A quote in the name ends nothing.
                    let folder = folder.to_string_lossy().replace('\'', "'\\''");
                    self.tell_start(run_line(&format!("cd '{folder}'"), true), desktop);
                }
            }
            Does::Send => self.tell_start(crate::commands::to_phone(self.seen().paths()), desktop),
            Does::OnDesktop => self.notice = Some(crate::on_desktop::put(&self.seen().paths(), desktop)),
            Does::Receive => self.tell_start(crate::commands::from_phone(), desktop),
            Does::OpenDrive(id) => {
                self.busy.insert(id.clone());
                self.drive(drives::Does::Open(id));
            }
            Does::LetGo(id) => {
                let drive = self.world.drives.iter().find(|drive| drive.id == id).cloned();
                if let Some(drive) = drive {
                    self.leave(drive.place.as_deref());
                    self.busy.insert(id);
                    self.drive(drives::Does::LetGo(drive));
                }
            }
            Does::Window => {
                let own = std::env::current_exe().unwrap_or_else(|_| crate::state::NAME.into());
                let folder = self.seen().place.folder().map(Path::to_path_buf).unwrap_or_default();
                let words = [own.into_os_string(), folder.into_os_string()];
                self.tell_start(plumora_look::programs::run(&words), desktop);
            }
            // The menu opens it itself.
            Does::Menu(_) => {}
        }
        if view != self.view {
            self.view = view;
            set_view(view, desktop);
        }
    }

    /// Whatever somebody looked for is over.
    fn leads(&mut self, go: impl FnOnce(&mut crate::pane::Pane)) {
        self.typing = None;
        go(self.pane());
    }

    /// To a folder, or to the folder of a file.
    fn go(&mut self, path: PathBuf) {
        // Only a file that is there for sure leads to its folder.
        match std::fs::metadata(&path) {
            Ok(is) if !is.is_dir() => {
                let folder = path.parent().unwrap_or(Path::new("/")).to_path_buf();
                self.leads(|pane| pane.go(Place::Folder(folder)));
                self.pane().want(&[path]);
            }
            _ => self.leads(|pane| pane.go(Place::Folder(path))),
        }
    }

    fn beside(&mut self, place: Place) {
        let pane = self.new_pane(place);
        let tab = &mut self.tabs[self.at];
        tab.sides.truncate(2);
        if tab.sides.len() == 2 {
            let other = 1 - tab.at.min(1);
            tab.sides[other] = pane;
        } else {
            tab.sides.push(pane);
        }
        tab.at = tab.sides.len() - 1;
    }

    /// Nobody may be in a drive that somebody wants to take away.
    fn leave(&mut self, drive: Option<&Path>) {
        let Some(drive) = drive else { return };
        for pane in self.tabs.iter_mut().flat_map(|tab| &mut tab.sides) {
            if pane.place.folder().is_some_and(|folder| folder.starts_with(drive)) {
                pane.go(Place::Folder(plumora_look::programs::home()));
            }
        }
    }

    fn open_taken(&mut self, desktop: &mut Desktop) {
        let taken: Vec<Entry> = self.seen().taken().into_iter().take(MOST_OPENED).cloned().collect();
        if let [only] = taken.as_slice()
            && only.is_folder
            && only.trashed.is_none()
        {
            return self.go(only.path.clone());
        }
        // Nothing in the trash is opened, as it would be changed there.
        for entry in taken.into_iter().filter(|entry| entry.trashed.is_none()) {
            if entry.is_folder {
                self.open_tab(Place::Folder(entry.path));
            } else {
                self.open_file(&entry.path, desktop);
            }
        }
    }

    pub fn open_entry(&mut self, entry: &Entry, desktop: &Desktop) {
        if entry.trashed.is_some() {
            return;
        }
        if entry.is_folder { self.go(entry.path.clone()) } else { self.open_file(&entry.path, desktop) }
    }

    fn open_file(&mut self, path: &Path, desktop: &Desktop) {
        let (folders, languages) = desktop.programs.of_kinds();
        let path = path.to_path_buf();
        let kind = kind_of_file(&folders, &path, &languages).id;
        let of_kind = |kind: &str| desktop.programs.of_kind(kind).filter(|program| program.opens_files());
        // Every kind of text can be read as one.
        let program = of_kind(&kind).or_else(|| kind.starts_with("text/").then(|| of_kind("text/plain")).flatten());
        let targets = [Target::File(path.clone())];
        let started = match program {
            Some(program) => program.start(&Start { targets: &targets, ..Start::default() }),
            None => open(&path),
        };
        self.tell_start(started, desktop);
    }

    pub fn start_with(&mut self, id: &str, paths: Vec<PathBuf>, desktop: &Desktop) {
        let targets: Vec<Target> = paths.into_iter().map(Target::File).collect();
        if let Some(program) = desktop.programs.called(id) {
            self.tell_start(program.start(&Start { targets: &targets, ..Start::default() }), desktop);
        }
    }

    fn tell_start(&mut self, started: Result<(), StartError>, desktop: &Desktop) {
        if let Err(error) = started {
            complain!("plumora-files: {error}");
            self.notice = Some(Notice::new(desktop.words.say("No program could be started for this.")));
        }
    }

    fn copy(&mut self, is_cut: bool) {
        // What lies in the trash has to be put back first.
        if self.seen().place == Place::Trash {
            return;
        }
        let paths = self.seen().paths();
        if paths.is_empty() {
            return;
        }
        self.cut = if is_cut { paths.iter().cloned().collect() } else { Default::default() };
        self.ask = Some(if is_cut { Ask::Cut(paths) } else { Ask::Copy(paths) });
    }

    fn rename(&mut self, time: f64) {
        let pane = self.pane();
        if pane.place == Place::Trash {
            return;
        }
        if let Some(only) = pane.only() {
            (pane.naming, pane.shows) = (Some(Naming::new(only, time)), Some(only.key.clone()));
        } else if pane.chosen.count() > 1 {
            self.open_renames();
        }
    }

    /// Gives the name that stands in the field. Without Enter a wrong one is left out.
    pub fn finish_naming(&mut self, (tab, side): (usize, usize), by_enter: bool, desktop: &mut Desktop) {
        let pane = &mut self.tabs[tab].sides[side];
        let Some(naming) = &mut pane.naming else { return };
        let Some(wanted) = naming.wanted() else {
            pane.naming = None;
            return;
        };
        let entry = pane.list.iter().find(|entry| entry.key == naming.key);
        let Some(folder) = entry.and_then(|entry| entry.path.parent()).map(Path::to_path_buf) else { return };
        let wrong = match wanted {
            Err(()) => Some(std::io::ErrorKind::InvalidFilename),
            Ok(ref new) if folder.join(new).symlink_metadata().is_ok() && !is_same_file(&folder, &naming.name, new) => {
                Some(std::io::ErrorKind::AlreadyExists)
            }
            Ok(_) => None,
        };
        if let Some(wrong) = wrong {
            if by_enter {
                naming.set_wrong(wrong)
            } else {
                pane.naming = None
            }
            return;
        }
        let (old, new) = (naming.name.clone(), wanted.unwrap_or_default());
        pane.naming = None;
        self.deed(Deed::Names { folder, all: vec![(old, new)] }, desktop);
    }

    fn erase(&mut self) {
        let taken = self.seen().taken();
        if taken.is_empty() {
            return;
        }
        let trashed = taken.iter().filter_map(|entry| entry.trashed.clone()).collect();
        let paths = taken.iter().filter(|entry| entry.trashed.is_none()).map(|entry| entry.path.clone()).collect();
        self.dialog = Some(Dialog::Erase { trashed, paths, is_all: false });
    }

    fn pack(&mut self, kind: Archive) {
        let pane = self.seen();
        let Place::Folder(folder) = &pane.place else { return };
        let names: Vec<_> = pane.taken().iter().map(|entry| entry.name.clone()).collect();
        // One gives its name, and several that of their folder.
        let stem = match (names.as_slice(), pane.only()) {
            ([name], Some(only)) if !only.is_folder => plumora_files::halves(name).0.to_os_string(),
            ([name], _) => name.clone(),
            _ => folder.file_name().unwrap_or(OsStr::new("archive")).to_os_string(),
        };
        let mut name = stem;
        name.push(kind.end());
        if !names.is_empty() {
            let folder = folder.clone();
            self.works.begin(Task::Pack { folder, names, kind, name }, Is::New);
        }
    }

    fn run_command(&mut self, at: usize, desktop: &Desktop) {
        let paths = self.seen().paths();
        let folder = self.seen().place.folder().map(Path::to_path_buf);
        let Some((own, folder)) = self.commands.get(at).zip(folder) else { return };
        if let Err(error) = own.run(&folder, &paths) {
            complain!("plumora-files: {error}");
            self.notice = Some(Notice::new(desktop.words.say("No program could be started for this.")));
        }
    }

    pub fn take_works(&mut self, desktop: &Desktop) {
        for (is, mut done) in self.works.take() {
            match is {
                Is::New | Is::Made => self.history.add(done.opposite.take()),
                Is::Undo | Is::Redo => self.history.undone(is == Is::Undo, &mut done),
            }
            let notice = Notice::of(&done.failed, &desktop.words).or_else(|| {
                let count = [("count", &*done.restless.to_string())];
                let text = "{count} files were changed while they were copied, and are not there.";
                (done.restless > 0).then(|| Notice::new(desktop.words.fill(text, &count)))
            });
            self.notice = notice.or(self.notice.take());
            let new = done.new;
            if is == Is::Made {
                self.pane().names = new.first().and_then(|path| path.file_name()).map(OsStr::to_os_string);
            }
            for pane in self.tabs.iter_mut().flat_map(|tab| &mut tab.sides) {
                if new.iter().any(|path| path.parent() == pane.place.folder()) {
                    pane.want(&new);
                } else {
                    // Nobody tells what has changed in other folders of the trash, or on other computers.
                    pane.again();
                }
            }
        }
    }

    pub fn take_drives(&mut self, told: drives::Told, desktop: &Desktop) {
        let words = &desktop.words;
        match told {
            drives::Told::World(world) => {
                self.world = world;
                self.busy.clear();
            }
            drives::Told::GoTo(place) => self.go(place),
            drives::Told::Failed(name, why) => {
                self.busy.clear();
                let why = if why.is_empty() { words.say("It did not work.").to_string() } else { why };
                let text = if name.is_empty() { why } else { format!("{name}: {why}") };
                self.notice = Some(Notice::new(text));
            }
            drives::Told::Gone(name) => {
                let text = if name.is_empty() {
                    words.say("The drive can be taken away now").to_string()
                } else {
                    words.fill("“{name}” can be taken away now", &[("name", &name)])
                };
                self.notice = Some(Notice::new(text));
            }
        }
    }
}

/// Only the size of its letters changes, on a disk where that is the same name.
fn is_same_file(folder: &Path, old: &OsStr, new: &OsStr) -> bool {
    use std::os::unix::fs::MetadataExt;
    let of = |name: &OsStr| folder.join(name).symlink_metadata().ok().map(|is| (is.dev(), is.ino()));
    let is_alike = old.to_string_lossy().to_lowercase() == new.to_string_lossy().to_lowercase();
    is_alike && of(old).is_some() && of(old) == of(new) && new.to_str().is_some_and(is_name)
}
