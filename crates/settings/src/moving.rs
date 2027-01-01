//! All that somebody has chosen as one file, to go on with it on another computer. It is written like the file with the
//! settings, and has the pictures in it. Passwords are not among the settings, so there is none in it.

use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use toml_edit::{ArrayOfTables, DocumentMut, Item, Table, Value, value};

use crate::bars::Bar;
use crate::file::Settings;
use crate::fingers::PENS;
use crate::looks::{MOST, check_name, keep, read, written};
use crate::manager::{KEYS, MOUSE_ANGLE, SCREENS};
use crate::rest::AWAKE;
use crate::sets::PROGRAM_SETS;
use crate::setting::Named;
use crate::shots::SHOT_FOLDER;
use crate::table::{ALL, BARS, FORMATS, LANGUAGE, SIMPLE, TABLET, WALLPAPER, called};

/// What belongs to the computer and not to the person: its screens and devices, how fast it is, its languages, and what
/// is only so for now.
const OF_THE_COMPUTER: [&dyn Named; 8] = [&SCREENS, &PENS, &MOUSE_ANGLE, &TABLET, &SIMPLE, &LANGUAGE, &FORMATS, &AWAKE];

/// The table that says what the file is.
const MARK: &str = "moving";
const PICTURE: &str = "picture";
const MOST_PICTURES: usize = 24;
/// All pictures together, and the whole file, in which a picture is a third larger.
const ALL_PICTURES: u64 = 64 << 20;
const WHOLE: u64 = 96 << 20;

/// What goes into the file, and what had to stay, in words for people.
pub struct Parcel {
    pub text: String,
    pub left: Vec<String>,
}

/// What another setting is going to be.
#[derive(Clone, Debug)]
pub struct Change {
    pub name: &'static str,
    pub before: Value,
    pub after: Value,
}

/// Such a file, once it was read. Nothing has changed yet.
#[derive(Clone)]
pub struct Arrival {
    settings: Settings,
    pictures: Vec<(String, Vec<u8>)>,
    /// What does not count, as this version does not know it or as it must not be in such a file.
    pub skipped: Vec<String>,
    /// The keys that run a command, and the command. They only come along when somebody wants them to.
    pub commands: Vec<(String, String)>,
}

/// Packs the settings. `home` stands for the `~` of a picture.
pub fn pack_all(settings: &Settings, home: &Path) -> Parcel {
    let (mut all, mut left) = (Settings::default(), Vec::new());
    let mut pictures = Pictures { home, all: Vec::new(), size: 0 };
    for setting in moved() {
        all.put_back(setting.name(), Some(settings.shown(setting)));
    }
    let paper = settings.get(&WALLPAPER);
    match pictures.take(&paper) {
        Ok(paper) => all.set(&WALLPAPER, &paper),
        Err(why) => {
            all.forget(WALLPAPER.name);
            left.push(why);
        }
    }
    let mut sets = settings.get(&PROGRAM_SETS);
    for work in sets.iter_mut().filter_map(|set| set.work.as_mut()) {
        let Some(paper) = work.wallpaper.take() else { continue };
        match pictures.take(&paper) {
            Ok(paper) => work.wallpaper = Some(paper),
            Err(why) => left.push(why),
        }
    }
    all.set(&PROGRAM_SETS, &sets);
    if !is_inside(&settings.get(&SHOT_FOLDER)) {
        all.forget(SHOT_FOLDER.name);
        left.push(format!("{}: it is a folder of this computer", SHOT_FOLDER.name));
    }
    let mut document = DocumentMut::new();
    let mut mark = Table::new();
    mark["version"] = value(1);
    document[MARK] = Item::Table(mark);
    let mut tables = ArrayOfTables::new();
    for (path, data) in &pictures.all {
        let mut table = Table::new();
        table["name"] = value(&*path.file_name().unwrap_or_default().to_string_lossy());
        table["data"] = value(written(data));
        tables.push(table);
    }
    let mut text =
        format!("# The settings of a desktop with Plumora, for another computer.\n{document}\n{}", all.text());
    if !tables.is_empty() {
        let mut document = DocumentMut::new();
        document[PICTURE] = Item::ArrayOfTables(tables);
        text = format!("{text}\n{document}");
    }
    Parcel { text, left }
}

fn moved() -> impl Iterator<Item = &'static dyn Named> {
    ALL.into_iter().filter(|setting| !OF_THE_COMPUTER.iter().any(|own| own.name() == setting.name()))
}

struct Pictures<'a> {
    home: &'a Path,
    all: Vec<(PathBuf, Vec<u8>)>,
    size: u64,
}

impl Pictures<'_> {
    /// What stands for the wallpaper in the file: a picture by its number, and everything else as it is.
    fn take(&mut self, paper: &str) -> Result<String, String> {
        let path = match paper.strip_prefix("~/") {
            Some(rest) => self.home.join(rest),
            None if paper.starts_with('/') => paper.into(),
            None => return Ok(paper.into()),
        };
        let named = |number: usize| format!("{PICTURE} {}", number + 1);
        if let Some(known) = self.all.iter().position(|(known, _)| *known == path) {
            return Ok(named(known));
        }
        let said = |why: &str| format!("{}: {why}", path.display());
        check_name(&path.file_name().unwrap_or_default().to_string_lossy()).map_err(|_| said("it is no picture"))?;
        let data = bounded(&path, MOST.min(ALL_PICTURES - self.size)).map_err(|error| said(&error.to_string()))?;
        if self.all.len() == MOST_PICTURES {
            return Err(said("there are too many pictures"));
        }
        self.size += data.len() as u64;
        self.all.push((path, data));
        Ok(named(self.all.len() - 1))
    }
}

/// Reads a file that is one, and not too large.
fn bounded(path: &Path, most: u64) -> io::Result<Vec<u8>> {
    // One that is a pipe would wait for ever.
    if !fs::metadata(path)?.is_file() {
        return Err(io::Error::other("it is no file"));
    }
    let mut data = Vec::new();
    File::open(path)?.take(most + 1).read_to_end(&mut data)?;
    if data.len() as u64 > most { Err(io::Error::other("it is too large")) } else { Ok(data) }
}

/// A folder in the one for pictures, and nowhere else.
fn is_inside(folder: &str) -> bool {
    !folder.starts_with(['/', '~']) && !folder.contains(char::is_control) && folder.split('/').all(|part| part != "..")
}

/// Whether keys with this can do more than what the desktop does by itself.
fn runs(does: &str) -> bool {
    let is_plain = |rest: &str| rest.chars().all(|sign| sign.is_ascii_lowercase() || " -".contains(sign));
    let is_ours = does.strip_prefix("run plumora ").is_some_and(is_plain);
    !is_ours && does.split(|sign: char| !sign.is_ascii_alphanumeric()).any(|word| word.eq_ignore_ascii_case("run"))
}

impl Arrival {
    pub fn open(path: &Path) -> Result<Self, String> {
        let data = bounded(path, WHOLE).map_err(|error| error.to_string())?;
        Self::read(&String::from_utf8(data).map_err(|_| NOT_IT)?)
    }

    pub fn read(text: &str) -> Result<Self, String> {
        let mut document: DocumentMut = text.parse().map_err(|_| NOT_IT)?;
        let version = document.remove(MARK).and_then(|mark| mark.get("version")?.as_integer()).ok_or(NOT_IT)?;
        if version != 1 {
            return Err("it is from a newer version".into());
        }
        let pictures = match document.remove(PICTURE) {
            Some(Item::ArrayOfTables(tables)) => pictures(&tables)?,
            None => Vec::new(),
            Some(_) => return Err("its pictures are not whole".into()),
        };
        let given = Settings::read(&document.to_string());
        let mut skipped: Vec<String> =
            given.wrong().into_iter().map(|wrong| plumora_base::clean_to(&wrong.place, 80)).collect();
        let mut settings = Settings::default();
        for setting in moved() {
            if let Some(value) = given.chosen(setting.name()).filter(|value| setting.fits(value)) {
                settings.put_back(setting.name(), Some(value));
            }
        }
        let own = OF_THE_COMPUTER.iter().filter(|own| given.chosen(own.name()).is_some());
        skipped.extend(own.map(|own| own.name().to_string()));
        let is_known = |paper: &str| number_of(paper).is_none_or(|number| number < pictures.len());
        // The path of another computer says nothing here.
        let is_right = |paper: &str| !paper.contains('/') && is_known(paper);
        if !is_right(&settings.get(&WALLPAPER)) {
            settings.forget(WALLPAPER.name);
            skipped.push(WALLPAPER.name.into());
        }
        if !is_inside(&settings.get(&SHOT_FOLDER)) {
            settings.forget(SHOT_FOLDER.name);
            skipped.push(SHOT_FOLDER.name.into());
        }
        if settings.chosen(PROGRAM_SETS.name).is_some() {
            let mut sets = settings.get(&PROGRAM_SETS);
            for work in sets.iter_mut().filter_map(|set| set.work.as_mut()) {
                work.wallpaper.take_if(|paper| !is_right(paper));
            }
            settings.set(&PROGRAM_SETS, &sets);
        }
        if settings.chosen(BARS.name).is_some() {
            settings.set(&BARS, &everywhere(settings.get(&BARS)));
        }
        let commands = settings.get(&KEYS).into_iter().filter(|(_, does)| runs(does)).collect();
        Ok(Self { settings, pictures, skipped, commands })
    }

    /// What is then to be chosen: nothing where it is the usual.
    fn chosen(&self, with_commands: bool) -> Vec<(&'static str, Option<Value>)> {
        let mut all = self.settings.clone();
        if !with_commands && !self.commands.is_empty() {
            let keys = all.get(&KEYS).into_iter().filter(|(_, does)| !runs(does)).collect();
            all.set(&KEYS, &keys);
        }
        let there = moved().filter(|setting| all.chosen(setting.name()).is_some());
        let is_usual = |setting: &dyn Named, value: &Value| plain(value) == plain(&setting.usual());
        there.map(|it| (it.name(), Some(all.shown(it)).filter(|value| !is_usual(it, value)))).collect()
    }

    /// What is another than now.
    pub fn changes(&self, now: &Settings, with_commands: bool) -> Vec<Change> {
        let change = |(name, after): (&'static str, Option<Value>)| {
            let setting = called(name)?;
            let (before, after) = (now.shown(setting), after.unwrap_or_else(|| setting.usual()));
            // A picture is always another one, as nobody knows where it will be.
            (plain(&before) != plain(&after)).then_some(Change { name, before, after })
        };
        self.chosen(with_commands).into_iter().filter_map(change).collect()
    }

    /// Changes the settings. The pictures go into the folder `pictures`.
    pub fn settle(&self, settings: &mut Settings, pictures: &Path, with_commands: bool) -> Result<(), String> {
        let places: Vec<PathBuf> =
            self.pictures.iter().map(|(name, data)| keep(name, data, pictures)).collect::<Result<_, _>>()?;
        let place = |paper: &str| places.get(number_of(paper)?).map(|place| place.to_string_lossy().into_owned());
        for (name, value) in self.chosen(with_commands) {
            settings.put_back(name, value);
        }
        if let Some(paper) = place(&settings.get(&WALLPAPER)) {
            settings.set(&WALLPAPER, &paper);
        }
        let mut sets = settings.get(&PROGRAM_SETS);
        for paper in sets.iter_mut().filter_map(|set| set.work.as_mut()?.wallpaper.as_mut()) {
            *paper = place(paper).unwrap_or(std::mem::take(paper));
        }
        if !sets.is_empty() {
            settings.set(&PROGRAM_SETS, &sets);
        }
        Ok(())
    }
}

const NOT_IT: &str = "these are no settings of a desktop";

fn plain(value: &Value) -> String {
    value.to_string().trim().to_string()
}

fn number_of(paper: &str) -> Option<usize> {
    paper.strip_prefix(PICTURE)?.trim().parse::<usize>().ok()?.checked_sub(1)
}

fn pictures(tables: &ArrayOfTables) -> Result<Vec<(String, Vec<u8>)>, String> {
    if tables.len() > MOST_PICTURES {
        return Err("it has too many pictures".into());
    }
    let picture = |table: &Table| {
        let of = |key: &str| table.get(key).and_then(Item::as_str);
        let (name, data) = of("name").zip(of("data")).ok_or("its pictures are not whole")?;
        check_name(name)?;
        Ok((name.to_string(), read(data).ok_or("its pictures are not whole")?))
    };
    tables.iter().map(picture).collect()
}

/// Bars for screens that are not here would be on none. Of those that would then lie at the same edge the first stays.
fn everywhere(bars: Vec<Bar>) -> Vec<Bar> {
    let mut all: Vec<Bar> = Vec::new();
    for bar in bars {
        let is_twice = bar.screen.is_some() && all.iter().any(|known| known.edge == bar.edge);
        if !is_twice {
            all.push(Bar { screen: None, ..bar });
        }
    }
    all
}

/// Where the settings from before the last move are, for the way back.
fn before() -> Result<PathBuf, String> {
    let named = |name| std::env::var_os(name).map(PathBuf::from).filter(|it: &PathBuf| it.is_absolute());
    let folder = named("XDG_STATE_HOME").or_else(|| Some(named("HOME")?.join(".local/state")));
    Ok(folder.ok_or("HOME is not set")?.join("plumora/before-moving.toml"))
}

/// Brings all of it in, and keeps how it was.
pub fn move_in(arrival: &Arrival, pictures: &Path, with_commands: bool) -> Result<(), String> {
    let place = Settings::place()?;
    let mut settings = Settings::load(&place).map_err(|error| error.to_string())?;
    let old = settings.text();
    arrival.settle(&mut settings, pictures, with_commands)?;
    plumora_base::write_whole(&before()?, old.as_bytes()).map_err(|error| error.to_string())?;
    settings.save(&place).map_err(|error| error.to_string())
}

pub fn can_move_back() -> bool {
    before().is_ok_and(|place| place.is_file())
}

/// Makes everything that a move can change as it was before the last one.
pub fn move_back() -> Result<(), String> {
    let (place, before) = (Settings::place()?, before()?);
    if !before.is_file() {
        return Err("nothing was brought here".into());
    }
    let said = |error: io::Error| error.to_string();
    let (old, mut settings) = (Settings::load(&before).map_err(said)?, Settings::load(&place).map_err(said)?);
    for setting in moved() {
        settings.put_back(setting.name(), old.chosen(setting.name()));
    }
    settings.save(&place).map_err(said)?;
    fs::remove_file(before).map_err(said)
}

#[cfg(test)]
#[path = "moving_tests.rs"]
mod tests;
