//! What happens to the files on the desktop. All of it is done in threads of their own, because a disk can be
//! slow, and a question can stay open for hours.

use super::*;
use crate::bus;
use crate::files::{self, Clash, Failure, Job, Outcome, Progress, Way};
use crate::words::Language;
use crate::worker::Teller;
use std::ffi::{OsStr, OsString};
use std::io::ErrorKind;
use std::os::unix::net::UnixDatagram;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::mpsc::channel;
use undora_shared::page::{Answer, Mark, Page, Row, Shown};

/// So much can be undone.
const MOST_STEPS: usize = 30;

/// A job that takes longer shows how far it is.
const PATIENCE: Duration = Duration::from_millis(900);
const ROUND: Duration = Duration::from_millis(300);

/// Files in the clipboard.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Clip {
    pub paths: Vec<PathBuf>,
    /// They go from where they are to where they are pasted.
    pub is_cut: bool,
}

/// What the shell wants from the clipboard, and from the hand that carries files between programs.
#[derive(Clone, Debug, PartialEq)]
pub enum Errand {
    /// The chosen files are carried from now on.
    Drag,
    Offer(Clip),
    /// Asks for what is in the clipboard, and puts it into this folder, or on the desktop.
    Paste(Option<PathBuf>),
    /// What was cut has arrived.
    Forget,
}

/// What a thread needs that does something with files.
struct Helper {
    teller: Teller,
    language: Language,
    date: String,
}

impl Shell {
    fn helper(&self) -> Helper {
        let now = Now::read();
        let (hour, minute) = (now.minutes / 60, now.minutes % 60);
        let date = format!(
            "{:04}-{:02}-{:02}T{hour:02}:{minute:02}:{:02}",
            now.year, now.month, now.day, now.second
        );
        Helper { teller: self.worker.teller(), language: self.language.clone(), date }
    }

    /// Does something with files away from the thread that draws.
    fn help(&self, work: impl FnOnce(&Helper) + Send + 'static) {
        let helper = self.helper();
        std::thread::spawn(move || work(&helper));
    }

    // ---- Copies and moves

    /// Without a way they are moved on the same disk, and copied from another one.
    pub(super) fn put_into(&mut self, files: Vec<PathBuf>, folder: PathBuf, way: Option<Way>) {
        self.bring(files, folder, way, None);
    }

    /// Files come to the desktop, where they were dropped.
    pub(super) fn take_files(&mut self, files: Vec<PathBuf>, at: Vec2, way: Option<Way>) {
        let cell = self.cell_at(at);
        if let Some(folder) = desk::folder() {
            self.bring(files, folder, way, Some(cell));
        }
    }

    fn bring(&mut self, files: Vec<PathBuf>, folder: PathBuf, way: Option<Way>, cell: Option<Cell>) {
        if files.is_empty() {
            return;
        }
        self.help(move |helper| {
            // That of the desktop can be missing.
            if cell.is_some() {
                _ = std::fs::create_dir_all(&folder);
            }
            let is_near = files.iter().all(|file| files::is_same_disk(file, &folder));
            let way = way.unwrap_or(if is_near { Way::Move } else { Way::Copy });
            let date = helper.date.clone();
            let mut job = Job { way, sources: files, folder, clash: Clash::Both, date };
            let taken = files::clashes(&job);
            if !taken.is_empty() {
                let Some(clash) = helper.ask_about(&taken) else { return };
                job.clash = clash;
            }
            let outcome = helper.work(job);
            let new: Vec<PathBuf> = outcome.steps.iter().filter_map(new_place).collect();
            helper.finish(outcome);
            if let Some(cell) = cell {
                helper.teller.tell(move |shell| shell.stand_at(&new, cell));
            }
        });
    }

    /// What has just come stands where the hand was, one after the other.
    fn stand_at(&mut self, new: &[PathBuf], first: Cell) {
        if self.style.icons_sorted || self.desk.room.is_none() {
            return;
        }
        let rows = self.grid().1;
        let keys: Vec<String> = new.iter().filter_map(|path| Some(desk::key_of(path.file_name()?))).collect();
        let own = &mut self.desk;
        keys.iter().for_each(|key| _ = own.cells.remove(key));
        let taken: HashSet<Cell> = own.cells.values().copied().collect();
        let first = first.0 * rows + first.1;
        let free = (first..).map(|index| (index / rows, index % rows)).filter(|cell| !taken.contains(cell));
        own.cells.extend(keys.into_iter().zip(free));
        self.place_icons();
    }

    /// Addresses from a browser become files that lead there.
    pub fn take_addresses(&mut self, addresses: Vec<String>, at: Vec2) {
        let (Some(folder), cell) = (desk::folder(), self.cell_at(at)) else { return };
        self.help(move |helper| {
            _ = std::fs::create_dir_all(&folder);
            let mut outcome = Outcome::default();
            for (name, text) in addresses.iter().filter_map(|address| link_to(address)) {
                let made = files::make_file(&folder, &OsString::from(name), None);
                match made.and_then(|path| std::fs::write(&path, text).map(|()| path)) {
                    Ok(path) => outcome.steps.push(Step::Made(path)),
                    Err(error) => outcome.failures.push(Failure { path: folder.clone(), error }),
                }
            }
            let new: Vec<PathBuf> = outcome.steps.iter().filter_map(new_place).collect();
            helper.finish(outcome);
            helper.teller.tell(move |shell| shell.stand_at(&new, cell));
        });
    }

    pub(super) fn copy_files(&mut self, is_cut: bool) {
        let paths = self.chosen_files();
        if !paths.is_empty() {
            self.desk.clip = Clip { paths, is_cut };
            self.desk.can_paste = true;
            self.desk.turn += 1;
            self.desk.errands.push(Errand::Offer(self.desk.clip.clone()));
        }
    }

    /// Without a folder they come to the desktop.
    pub(super) fn paste_files(&mut self, folder: Option<PathBuf>) {
        if self.desk.clip.paths.is_empty() {
            self.desk.errands.push(Errand::Paste(folder));
        } else {
            self.take_clip(self.desk.clip.clone(), folder);
        }
    }

    /// What was in the clipboard.
    pub fn take_clip(&mut self, clip: Clip, folder: Option<PathBuf>) {
        let Some(folder) = folder.or_else(desk::folder) else { return };
        if clip.paths.is_empty() {
            return;
        }
        if clip.is_cut {
            // It can be pasted only once: it is no longer there then.
            self.forget_clip();
            self.desk.errands.push(Errand::Forget);
        }
        self.put_into(clip.paths, folder, Some(if clip.is_cut { Way::Move } else { Way::Copy }));
    }

    /// Something else is in the clipboard now.
    pub fn forget_clip(&mut self) {
        self.desk.clip = Clip::default();
        self.desk.turn += 1;
    }

    // ---- The trash

    pub(super) fn throw_away(&mut self, files: Vec<PathBuf>) {
        if files.is_empty() {
            return;
        }
        self.help(move |helper| {
            let mut outcome = files::throw_away(&files, &helper.date);
            // Where nothing can be thrown away, it can still be deleted, if the person wants that.
            let (left, failures) = outcome.failures.drain(..).partition::<Vec<_>, _>(|failure| {
                let folder = failure.path.parent();
                let can_write = |folder| rustix::fs::access(folder, rustix::fs::Access::WRITE_OK).is_ok();
                failure.path.symlink_metadata().is_ok() && folder.is_some_and(can_write)
            });
            outcome.failures = failures;
            helper.finish(outcome);
            if let Some(first) = left.first() {
                let is_full = reason(&first.error) == Some(Word::DiskFull);
                let why = if is_full { Word::DiskFull } else { Word::NoTrashThere };
                let left = left.into_iter().map(|failure| failure.path).collect();
                helper.delete(left, Some(why));
            }
        });
    }

    pub(super) fn ask_to_delete(&mut self, files: Vec<PathBuf>) {
        if !files.is_empty() {
            self.help(move |helper| helper.delete(files, None));
        }
    }

    pub(super) fn undo_last(&mut self) {
        if let Some(steps) = self.desk.done.pop() {
            self.help(move |helper| helper.tell_failures(&files::undo(steps, &helper.date).failures));
        }
    }

    pub(super) fn can_undo(&self) -> bool {
        !self.desk.done.is_empty()
    }

    fn remember(&mut self, steps: Vec<Step>) {
        if !steps.is_empty() {
            let done = &mut self.desk.done;
            done.push(steps);
            done.drain(..done.len().saturating_sub(MOST_STEPS));
        }
    }

    // ---- New files and other names

    pub(super) fn make_folder(&mut self) {
        let name = self.say(Word::NewFolder);
        self.make(move |folder| files::make_folder(folder, name));
    }

    /// Without a template it is empty.
    pub(super) fn make_document(&mut self, name: &str, template: Option<PathBuf>) {
        let name = match template.as_ref().and_then(|template| template.file_name()) {
            Some(name) => name.to_os_string(),
            None => OsString::from(format!("{name}.txt")),
        };
        self.make(move |folder| files::make_file(folder, &name, template.as_deref()));
    }

    fn make(&mut self, make: impl FnOnce(&Path) -> std::io::Result<PathBuf> + Send + 'static) {
        let Some(folder) = desk::folder() else { return };
        // Where the menu was opened.
        let cell = self.desk.asked_at.map(|at| self.cell_at(at));
        self.help(move |helper| {
            _ = std::fs::create_dir_all(&folder);
            match make(&folder) {
                Ok(path) => {
                    helper.teller.tell(move |shell| {
                        shell.remember(vec![Step::Made(path.clone())]);
                        if let Some(cell) = cell {
                            shell.stand_at(std::slice::from_ref(&path), cell);
                        }
                        shell.desk.is_named_next = Some(path);
                        shell.read_icons();
                    });
                }
                Err(error) => helper.tell_failures(&[Failure { path: folder, error }]),
            }
        });
    }

    /// Gives something another name. That of a program or an address is in its file.
    pub(super) fn give_name(&mut self, item: &Item, name: String) {
        let (path, is_inside) = (item.path.clone(), matches!(item.kind, Kind::Program(_) | Kind::Link(_)));
        let is_program = matches!(item.kind, Kind::Program(_));
        self.help(move |helper| {
            let result = if is_inside {
                name_inside(&path, &name, &helper.language.keys()).map(|()| {
                    if is_program {
                        // It was allowed as it was, and is another one now.
                        desk::trust(&path);
                    }
                    Vec::new()
                })
            } else {
                files::rename(&path, OsStr::new(&name)).map(|step| vec![step])
            };
            match result {
                Ok(steps) => {
                    helper.teller.tell(move |shell| {
                        shell.remember(steps);
                        shell.read_icons();
                    });
                }
                Err(error) => helper.tell_failures(&[Failure { path, error }]),
            }
        });
    }

    // ---- Opens them

    pub(super) fn open_item(&mut self, item: &Item, at: Vec2) {
        match &item.kind {
            Kind::Program(app) => self.begin(app),
            Kind::Link(address) => run(&["gio", "open", address]),
            // Nobody has allowed it yet.
            Kind::Stranger => self.offer_chosen(item, at),
            Kind::Drive => _ = item.disk.as_ref().map(|disk| self.open_drive(disk, None)),
            _ => run(&["gio", "open", &address(&item.path)]),
        }
    }

    /// Files were dropped on a program.
    pub(super) fn open_with(&mut self, item: &Item, files: Vec<PathBuf>) {
        let Kind::Program(app) = &item.kind else { return };
        let (mut app, path) = ((**app).clone(), item.path.clone());
        self.help(move |helper| {
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            for file in &files {
                match file.to_str().and_then(|file| apps::opening_in(&text, file)) {
                    Some(command) => {
                        app.command = command;
                        app.start();
                    }
                    // It opens no files.
                    None => return helper.tell_trouble(&app.name, &desk::shown_name(file)),
                }
            }
        });
    }
}

impl Shell {
    /// The name of an icon, or of all that are chosen if it is one of them.
    pub(in crate::shell) fn name_of_items(&self, item: &Item) -> String {
        let (name, count) = (self.name_of_item(item), self.chosen().len());
        if count < 2 || !self.is_chosen(&item.key) {
            return name;
        }
        filled(self.say(Word::AndMore), &[&name, &(count - 1).to_string()])
    }
}

impl Helper {
    fn say(&self, word: Word) -> &'static str {
        self.language.say(word)
    }

    /// The first name, and how many more there are.
    fn names(&self, names: &[String]) -> String {
        match names {
            [] => String::new(),
            [name] => format!("“{name}”"),
            [name, rest @ ..] => {
                filled(self.say(Word::AndMore), &[&format!("“{name}”"), &rest.len().to_string()])
            }
        }
    }

    /// What is done where names are taken already. Nothing if the person wants none of it.
    fn ask_about(&self, taken: &[OsString]) -> Option<Clash> {
        let names: Vec<String> = taken.iter().map(|name| desk::shown_name(Path::new(name))).collect();
        let page = Page {
            title: self.say(Word::IsThere).to_string(),
            icon: "question".to_string(),
            text: filled(self.say(Word::IsThereNote), &[&self.names(&names)]),
            yes: self.say(Word::KeepBoth).to_string(),
            no: self.say(Word::Cancel).to_string(),
            more: vec![
                ("skip".to_string(), self.say(Word::Skip).to_string()),
                ("replace".to_string(), self.say(Word::Replace).to_string()),
            ],
            enter: true,
            ..Page::default()
        };
        match page.show() {
            // Without an answer nothing is lost if both stay.
            Shown::Nowhere => Some(Clash::Both),
            Shown::Closed => None,
            Shown::Answered(answer) => match answer.button.as_str() {
                "yes" => Some(Clash::Both),
                "replace" => Some(Clash::Replace),
                "skip" => Some(Clash::Skip),
                _ => None,
            },
        }
    }

    /// Asks first, because nobody can undo it.
    fn delete(&self, files: Vec<PathBuf>, why: Option<Word>) {
        let names: Vec<String> = files.iter().map(|path| desk::shown_name(path)).collect();
        let note = filled(self.say(Word::DeleteForEverNote), &[self.names(&names).trim_matches(['“', '”'])]);
        let why = why.map_or(String::new(), |why| format!("{}\n\n", self.say(why)));
        let page = Page {
            title: self.say(Word::DeleteForEver).to_string(),
            icon: "trash".to_string(),
            mark: Mark::Bad,
            text: why + &note,
            yes: self.say(Word::DeleteForEver).to_string(),
            no: self.say(Word::Cancel).to_string(),
            ..Page::default()
        };
        if matches!(page.show(), Shown::Answered(answer) if answer.button == "yes") {
            self.tell_failures(&files::delete(&files).failures);
        }
    }

    /// Copies or moves, and shows how far that is if it takes a while.
    fn work(&self, job: Job) -> Outcome {
        let progress = Arc::new(Progress::default());
        let (sender, end) = channel();
        let (own, way, first) = (progress.clone(), job.way, job.sources.first().cloned());
        std::thread::spawn(move || sender.send(files::run(&job, &own)));
        if let Ok(outcome) = end.recv_timeout(PATIENCE) {
            return outcome;
        }
        let name = first.map_or(String::new(), |path| desk::shown_name(&path));
        let page = Sign::new(self, way, name);
        let mut shown = 0;
        loop {
            match end.recv_timeout(ROUND) {
                Ok(outcome) => return outcome,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                // It has failed, and said why in the journal.
                Err(_) => return Outcome::default(),
            }
            let Some(page) = &page else { continue };
            if page.is_stopped() {
                progress.stop();
            }
            if shown != progress.share() {
                shown = progress.share();
                page.show(Some(shown));
            }
        }
    }

    /// Remembers what was done, and tells what was not.
    fn finish(&self, outcome: Outcome) {
        let steps = outcome.steps;
        self.teller.tell(move |shell| shell.remember(steps));
        self.tell_failures(&outcome.failures);
    }

    fn tell_failures(&self, failures: &[Failure]) {
        let Some(first) = failures.first() else { return };
        failures.iter().for_each(|failure| eprintln!("{}: {}", failure.path.display(), failure.error));
        let names: Vec<String> = failures.iter().map(|failure| desk::shown_name(&failure.path)).collect();
        let why = reason(&first.error).map_or(first.error.to_string(), |word| self.say(word).to_string());
        self.tell_trouble(&self.names(&names), &why);
    }

    fn tell_trouble(&self, name: &str, why: &str) {
        let text = format!("{name}\n{why}");
        let notice = bus::Notice {
            program: "Plumora",
            icon: "/usr/share/plumora/notices/warning.svg",
            title: self.say(Word::NotDone),
            // A name of a file can have marks in it.
            text: &crate::lines::escaped(&text),
            urgency: 1,
            ..Default::default()
        };
        if let Err(error) = bus::show(&notice) {
            eprintln!("{text}: {error}");
        }
    }
}

/// The page that tells how far a job is.
struct Sign {
    /// Where the desktop says that the person has stopped it.
    socket: UnixDatagram,
    place: PathBuf,
    teller: Teller,
}

impl Drop for Sign {
    fn drop(&mut self) {
        self.show(None);
        _ = std::fs::remove_file(&self.place);
    }
}

impl Sign {
    fn new(helper: &Helper, way: Way, name: String) -> Option<Self> {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let number = COUNT.fetch_add(1, Relaxed);
        let place = crate::socket()?.with_file_name(format!("{}files-{number}", crate::ANSWER));
        // One of a desktop that has ended.
        _ = std::fs::remove_file(&place);
        let socket = UnixDatagram::bind(&place)
            .and_then(|socket| socket.set_nonblocking(true).map(|()| socket))
            .inspect_err(|error| eprintln!("{}: {error}", place.display()))
            .ok()?;
        let (title, icon) = match way {
            Way::Copy => (Word::Copying, "documents"),
            Way::Move => (Word::Moving, "move"),
        };
        let page = Page {
            title: helper.say(title).to_string(),
            icon: icon.to_string(),
            rows: vec![Row { share: Some(0), ..Row::new("", icon, &name) }],
            more: vec![("stop".to_string(), helper.say(Word::Cancel).to_string())],
            busy: true,
            ..Page::default()
        };
        let own = place.clone();
        helper.teller.tell(move |shell| shell.add_page(page, own));
        Some(Self { socket, place, teller: helper.teller.clone() })
    }

    /// Without a share the page goes away.
    fn show(&self, share: Option<u8>) {
        let place = self.place.clone();
        self.teller.tell(move |shell| shell.set_share(&place, share));
    }

    fn is_stopped(&self) -> bool {
        let mut text = [0; 256];
        let length = self.socket.recv(&mut text).unwrap_or(0);
        Answer::from_text(&String::from_utf8_lossy(&text[..length])).is_some()
    }
}

/// Where something is after a step.
fn new_place(step: &Step) -> Option<PathBuf> {
    match step {
        Step::Moved { to, .. } | Step::Made(to) => Some(to.clone()),
        Step::Trashed { .. } => None,
    }
}

/// Puts words where a text has `{}`. What is in the words stays as it is.
pub(in crate::shell) fn filled(text: &str, words: &[&str]) -> String {
    let mut words = words.iter();
    let mut parts = text.split("{}");
    let first = parts.next().unwrap_or_default().to_string();
    parts.fold(first, |text, part| text + words.next().unwrap_or(&"") + part)
}

/// Why something did not work, for people.
fn reason(error: &std::io::Error) -> Option<Word> {
    Some(match error.kind() {
        ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem => Word::NoRights,
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => Word::DiskFull,
        ErrorKind::NotFound => Word::IsGone,
        // The system says so of a name, such as `a:b` on a stick.
        ErrorKind::InvalidInput if error.raw_os_error().is_some() => Word::BadName,
        ErrorKind::InvalidInput => Word::IntoItself,
        ErrorKind::InvalidFilename => Word::BadName,
        ErrorKind::AlreadyExists => Word::IsThere,
        // It has changed while it was copied.
        ErrorKind::ResourceBusy => Word::StillUsed,
        ErrorKind::CrossesDevices => Word::OtherDisk,
        _ => return None,
    })
}

/// Places such as `trash:///` are addresses already.
fn address(path: &Path) -> String {
    let text = path.to_string_lossy();
    if path.is_absolute() { desk::address_of(path) } else { text.into_owned() }
}

/// The name of a file that leads to an address, and what is in it.
fn link_to(address: &str) -> Option<(String, String)> {
    let rest = address.strip_prefix("https://").or_else(|| address.strip_prefix("http://"))?;
    if address.chars().any(|letter| letter.is_control() || letter == ' ') {
        return None;
    }
    let host = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    let host: String = host.rsplit('@').next()?.trim_start_matches("www.").chars().take(60).collect();
    let text = format!("[Desktop Entry]\nType=Link\nName={host}\nURL={address}\nIcon=text-html\n");
    (!host.is_empty()).then(|| (format!("{host}.desktop"), text))
}

/// Writes another name into a file that starts a program or leads into the web.
fn name_inside(path: &Path, name: &str, languages: &[&str]) -> std::io::Result<()> {
    if !path.symlink_metadata()?.is_file() || name.trim().is_empty() || name.contains(char::is_control) {
        return Err(ErrorKind::InvalidFilename.into());
    }
    let text = std::fs::read_to_string(path)?;
    undora_shared::files::write_whole(path, with_name(&text, name.trim(), languages).as_bytes())
}

/// The name in other languages stays. In the file a `\` begins a sign that cannot be written.
fn with_name(text: &str, name: &str, languages: &[&str]) -> String {
    let own: Vec<String> = languages.iter().map(|language| format!("Name[{language}]")).collect();
    let (mut new, mut is_inside) = (String::new(), false);
    for line in text.lines() {
        if line.trim_start().starts_with('[') {
            is_inside = line.trim() == "[Desktop Entry]";
        }
        let key = line.split('=').next().unwrap_or_default().trim();
        if is_inside && (key == "Name" || own.iter().any(|own| own == key)) {
            new += &format!("{key}={}\n", name.replace('\\', "\\\\"));
        } else {
            new += &format!("{line}\n");
        }
    }
    new
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_takes_words_as_they_are() {
        assert_eq!(filled("{} and more: {}", &["a{}", "2"]), "a{} and more: 2");
        assert_eq!(filled("nothing", &["a"]), "nothing");
        // Each one has a place for its words, in every language.
        for index in 0..crate::words::LANGUAGES.len().min(14) {
            let say = |word| Language::new(index).say(word).matches("{}").count();
            assert_eq!([Word::AndMore, Word::DeleteForEverNote, Word::IsThereNote].map(say), [2, 1, 1]);
        }
    }

    #[test]
    fn a_name_that_a_disk_cannot_have_is_no_folder_in_itself() {
        // What the system says when a file called `a:b` goes to a stick.
        let error = std::io::Error::from_raw_os_error(rustix::io::Errno::INVAL.raw_os_error());
        assert_eq!(reason(&error), Some(Word::BadName));
        assert_eq!(reason(&ErrorKind::InvalidInput.into()), Some(Word::IntoItself));
        assert_eq!(reason(&ErrorKind::ResourceBusy.into()), Some(Word::StillUsed));
        assert_eq!(reason(&ErrorKind::CrossesDevices.into()), Some(Word::OtherDisk));
    }

    #[test]
    fn an_address_becomes_a_file() {
        let (name, text) = link_to("https://user@www.undora.org/a?b=c").unwrap();
        assert_eq!(name, "undora.org.desktop");
        let own = apps::link(&text, &[]).unwrap();
        assert_eq!(own, ("undora.org".to_string(), "https://user@www.undora.org/a?b=c".to_string()));
        for bad in ["file:///a", "https://", "https://a\nExec=b", "https://a b", "javascript:1"] {
            assert_eq!(link_to(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_name_in_a_file_changes_nothing_else() {
        let text = "[Desktop Entry]\nName=Old\nName[th]=เก่า\nName[de]=Alt\nExec=a\n[More]\nName=Stays\n";
        let new = with_name(text, "ใหม่", &["th_TH", "th"]);
        let wanted = "[Desktop Entry]\nName=ใหม่\nName[th]=ใหม่\nName[de]=Alt\nExec=a\n[More]\nName=Stays\n";
        assert_eq!(new, wanted);
        let nothing = name_inside(Path::new("/nowhere/a.desktop"), "a", &[]);
        assert!(nothing.is_err());
    }

    #[test]
    fn places_have_addresses() {
        assert_eq!(address(Path::new("trash:///")), "trash:///");
        assert_eq!(address(Path::new("/a b")), "file:///a%20b");
    }

    #[test]
    fn only_so_much_can_be_undone() {
        let mut shell = Shell::default();
        (0..100).for_each(|index| shell.remember(vec![Step::Made(PathBuf::from(format!("/{index}")))]));
        assert_eq!(shell.desk.done.len(), MOST_STEPS);
        assert_eq!(shell.desk.done.last().unwrap()[0], Step::Made(PathBuf::from("/99")));
        shell.remember(Vec::new());
        assert_eq!(shell.desk.done.len(), MOST_STEPS);
    }
}
