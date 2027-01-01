//! Makes one calendar the same on both sides: a folder with a file for each event, and a folder on the server.

use std::collections::{BTreeMap, HashMap};
use std::fs::{self, File};
use std::io::{self, Read};
use std::os::unix::fs::DirBuilderExt;
use std::path::Path;

use plumora_base::write_whole;
use serde::{Deserialize, Serialize};

use crate::address::Address;
use crate::dav::{self, Item, Sent};
use crate::plan::{Base, Step, print, step};
use crate::web::{Trouble, Web};

/// The same as the calendar here reads.
const BIGGEST: u64 = 1 << 20;
/// Somebody can be faster than we are, but not for ever.
const TRIES: usize = 3;
/// Nobody deletes more than these at once. Rather the folder is another one, or the server is not well.
const MANY: usize = 10;

/// What is known of a calendar since the last time.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kept {
    /// The folder here.
    pub folder: String,
    /// The address on the server.
    pub at: String,
    pub name: String,
    pub can_write: bool,
    /// Somebody wants to see it.
    pub is_used: bool,
    /// The word of the server for how everything was.
    pub stand: String,
    pub files: BTreeMap<String, One>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct One {
    /// Its place on the server.
    pub path: String,
    pub base: Base,
}

/// What is in the folder. Nothing stands for a file that cannot be read.
type Here = HashMap<String, Option<u64>>;

/// `new_name` makes names that nobody has. Whether everything from here is on the server, as far as that wants it.
pub fn sync(
    web: &dyn Web,
    folder: &Path,
    kept: &mut Kept,
    new_name: &mut dyn FnMut() -> io::Result<String>,
) -> Result<bool, Trouble> {
    for _ in 0..TRIES {
        let mut pass = Pass { web, folder, kept, new_name, is_again: false, is_refused: false };
        pass.run()?;
        if !pass.is_again {
            return Ok(!pass.is_refused);
        }
    }
    Ok(true)
}

struct Pass<'a> {
    web: &'a dyn Web,
    folder: &'a Path,
    kept: &'a mut Kept,
    new_name: &'a mut dyn FnMut() -> io::Result<String>,
    /// Something has changed meanwhile, or there is something new to send.
    is_again: bool,
    is_refused: bool,
}

impl Pass<'_> {
    fn run(&mut self) -> Result<(), Trouble> {
        fs::DirBuilder::new().recursive(true).mode(0o700).create(self.folder).map_err(|error| wrong(&error))?;
        let calendar = Address::typed(&self.kept.at).map_err(Trouble::Other)?;
        let mut here = read_all(self.folder).map_err(|error| wrong(&error))?;
        // Somebody has taken the folder away, and not every event in it.
        if here.is_empty() && self.kept.files.len() > MANY {
            self.kept.files.clear();
            self.kept.stand.clear();
        }
        let stand = dav::stand(self.web, &calendar)?;
        let is_same = here.len() == self.kept.files.len()
            && here
                .iter()
                .all(|(name, print)| self.kept.files.get(name).is_some_and(|one| *print == Some(one.base.print)));
        if is_same && !stand.is_empty() && stand == self.kept.stand {
            return Ok(());
        }
        let there = dav::items(self.web, &calendar)?;
        if there.is_empty() && self.kept.files.len() > MANY {
            return Err(Trouble::Other(
                "the server has none of the events any more, so nothing was deleted here".into(),
            ));
        }
        let names = self.names(&there, &here);
        let there: HashMap<&str, &Item> = there.iter().map(|item| (item.at.path.as_str(), item)).collect();
        let (mut brings, mut is_changed) = (Vec::new(), false);
        for (name, path) in names {
            let base = self.kept.files.get(&name).map(|one| one.base.clone());
            let is_here = here.get(&name).copied();
            if is_here == Some(None) {
                continue;
            }
            let at = path.map_or_else(|| calendar.file(&name), |path| Address { host: calendar.host.clone(), path });
            let item = there.get(at.path.as_str());
            let Some(step) = step(base.as_ref(), item.map(|item| item.tag.as_str()), is_here.flatten()) else {
                continue;
            };
            is_changed = true;
            match step {
                Step::Bring | Step::Both => brings.push((name, at)),
                Step::Send(only) => self.send(&name, &at, only.as_deref())?,
                Step::DropThere(only) => self.drop_there(name, at, &only, &mut brings)?,
                Step::DropHere => self.drop_here(&name, is_here.flatten())?,
                Step::Forget => drop(self.kept.files.remove(&name)),
            }
        }
        self.bring(&calendar, brings, &mut here)?;
        // After a change of our own the word is another one, and the next look says which.
        self.kept.stand = if is_changed { String::new() } else { stand };
        Ok(())
    }

    /// Every file that is known, here or there, with its place on the server if it has one.
    fn names(&self, there: &[Item], here: &Here) -> BTreeMap<String, Option<String>> {
        let known = self.kept.files.iter().map(|(name, one)| (name.clone(), Some(one.path.clone())));
        let mut names: BTreeMap<String, Option<String>> = known.collect();
        let paths: HashMap<&str, ()> = self.kept.files.values().map(|one| (one.path.as_str(), ())).collect();
        for item in there.iter().filter(|item| !paths.contains_key(item.at.path.as_str())) {
            let name = item.at.name();
            let name = if is_name(&name) && !names.contains_key(&name) { name } else { own_name(&item.at.path) };
            names.insert(name, Some(item.at.path.clone()));
        }
        for name in here.keys() {
            names.entry(name.clone()).or_insert(None);
        }
        names
    }

    fn send(&mut self, name: &str, at: &Address, only: Option<&str>) -> Result<(), Trouble> {
        if !self.kept.can_write {
            self.is_refused = true;
            return Ok(());
        }
        let text = read(&self.folder.join(name)).map_err(|error| wrong(&error))?;
        match dav::send(self.web, at, only, &text)? {
            Sent::Done(tag) => {
                let base = Base { tag, print: print(&text) };
                self.kept.files.insert(name.into(), One { path: at.path.clone(), base });
            }
            Sent::Newer => self.is_again = true,
            Sent::Refused => self.is_refused = true,
        }
        Ok(())
    }

    fn drop_there(
        &mut self,
        name: String,
        at: Address,
        only: &str,
        brings: &mut Vec<(String, Address)>,
    ) -> Result<(), Trouble> {
        let sent = if self.kept.can_write { dav::delete(self.web, &at, only)? } else { Sent::Refused };
        match sent {
            Sent::Done(_) => drop(self.kept.files.remove(&name)),
            Sent::Newer => self.is_again = true,
            // It is still there, so it is here again.
            Sent::Refused => brings.push((name, at)),
        }
        Ok(())
    }

    fn drop_here(&mut self, name: &str, was: Option<u64>) -> Result<(), Trouble> {
        let path = self.folder.join(name);
        if read(&path).map(|text| print(&text)).ok() != was {
            self.is_again = true;
            return Ok(());
        }
        fs::remove_file(path).map_err(|error| wrong(&error))?;
        self.kept.files.remove(name);
        Ok(())
    }

    fn bring(&mut self, calendar: &Address, all: Vec<(String, Address)>, here: &mut Here) -> Result<(), Trouble> {
        let names: HashMap<&str, &str> = all.iter().map(|(name, at)| (at.path.as_str(), name.as_str())).collect();
        let places: Vec<Address> = all.iter().map(|(_, at)| at.clone()).collect();
        for (item, text) in dav::fetch(self.web, calendar, &places)? {
            let Some(name) = names.get(item.at.path.as_str()) else { continue };
            let path = self.folder.join(name);
            let was = self.kept.files.get(*name).map(|one| one.base.print);
            let now = here.get(*name).copied().flatten();
            match read(&path) {
                Ok(own) if own == text => {}
                // Somebody has written there since we looked.
                Ok(own) if Some(print(&own)) != now => {
                    self.is_again = true;
                    continue;
                }
                Ok(own) if was != now => self.keep_beside(&own)?,
                _ => {}
            }
            write_whole(&path, &text).map_err(|error| wrong(&error))?;
            let base = Base { tag: item.tag, print: print(&text) };
            self.kept.files.insert(name.to_string(), One { path: item.at.path, base });
        }
        Ok(())
    }

    /// What was written here becomes an event of its own, next to that of the server.
    fn keep_beside(&mut self, own: &[u8]) -> Result<(), Trouble> {
        let uid = (self.new_name)().map_err(|error| wrong(&error))?;
        let path = self.folder.join(format!("{uid}.ics"));
        self.is_again = true;
        write_whole(&path, &with_uid(own, &uid)).map_err(|error| wrong(&error))
    }
}

fn wrong(error: &io::Error) -> Trouble {
    Trouble::Other(error.to_string())
}

fn is_name(name: &str) -> bool {
    let is_sign = |sign: char| !sign.is_control() && sign != '/';
    name.ends_with(".ics") && !name.starts_with('.') && name.len() <= 200 && name.chars().all(is_sign)
}

fn own_name(path: &str) -> String {
    format!("{:016x}.ics", print(path.as_bytes()))
}

fn read_all(folder: &Path) -> io::Result<Here> {
    let mut all = Here::new();
    for file in fs::read_dir(folder)? {
        let Ok(name) = file?.file_name().into_string() else { continue };
        if is_name(&name) {
            let print = read(&folder.join(&name)).ok().map(|text| print(&text));
            all.insert(name, print);
        }
    }
    Ok(all)
}

fn read(path: &Path) -> io::Result<Vec<u8>> {
    // Not something that never ends, such as a pipe.
    if !fs::metadata(path)?.is_file() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let mut text = Vec::new();
    File::open(path)?.take(BIGGEST + 1).read_to_end(&mut text)?;
    if text.len() as u64 > BIGGEST { Err(io::ErrorKind::FileTooLarge.into()) } else { Ok(text) }
}

/// The same events by another name of their own. A line goes on where the next one begins with a space.
fn with_uid(text: &[u8], uid: &str) -> Vec<u8> {
    let (mut all, mut is_uid) = (Vec::with_capacity(text.len()), false);
    for line in text.split_inclusive(|byte| *byte == b'\n') {
        if is_uid && matches!(line.first(), Some(b' ' | b'\t')) {
            continue;
        }
        is_uid = line
            .get(..4)
            .is_some_and(|start| start.eq_ignore_ascii_case(b"UID:") || start.eq_ignore_ascii_case(b"UID;"));
        if is_uid {
            all.extend_from_slice(format!("UID:{uid}\r\n").as_bytes());
        } else {
            all.extend_from_slice(line);
        }
    }
    all
}
