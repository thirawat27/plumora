//! All accounts, and what is kept of them.

use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use plumora_base::{complain, forget, write_whole};
use plumora_link::{Account, AccountAct, AccountStand, Accounts, FarCalendar, Provider, Secret, State, domain};
use serde::{Deserialize, Serialize};

use crate::address::Address;
use crate::dav;
use crate::keys::{Closed, Keys};
use crate::plan::print;
use crate::round::{Kept, sync};
use crate::web::{Client, Trouble, Web};

/// Nobody has more, and each of them is asked again and again.
const MOST: usize = 20;
/// The calendar that is only here.
const OWN: &str = "personal";

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct One {
    id: String,
    address: String,
    name: String,
    /// Only the domain is known, and the server has to be looked for.
    is_sought: bool,
    synced: Option<i64>,
    calendars: Vec<Kept>,
    #[serde(skip)]
    stand: AccountStand,
    /// Only while nobody else keeps it.
    #[serde(skip)]
    password: Option<Secret>,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Pages {
    all: Vec<One>,
    new_ones: String,
}

pub struct Book {
    folder: PathBuf,
    place: PathBuf,
    bus: Option<String>,
    tell: Box<dyn Fn(State) + Send>,
    pages: Pages,
}

impl Book {
    pub fn read(folder: PathBuf, place: PathBuf, bus: Option<String>, tell: Box<dyn Fn(State) + Send>) -> Self {
        let pages = match fs::read(&place) {
            Ok(text) => serde_json::from_slice(&text).unwrap_or_else(|error| {
                // It is kept for whoever can mend it. The events themselves are not in it.
                let _ = fs::rename(&place, place.with_extension("broken"));
                complain!(
                    "plumora-daemon: the accounts of the calendars are broken, and have to be added again: {error}"
                );
                Pages::default()
            }),
            Err(_) => Pages::default(),
        };
        Self { folder, place, bus, tell, pages }
    }

    pub fn is_empty(&self) -> bool {
        self.pages.all.is_empty()
    }

    pub fn tell(&self) {
        let all = self.pages.all.iter().map(|one| Account {
            id: one.id.clone(),
            address: one.address.clone(),
            name: one.name.clone(),
            calendars: one.calendars.iter().map(told).collect(),
            stand: one.stand.clone(),
            synced: one.synced,
            is_forgotten: one.password.is_some(),
        });
        (self.tell)(State::Accounts(Accounts { all: all.collect(), new_ones: self.pages.new_ones.clone() }));
    }

    fn keep(&self) {
        let text = serde_json::to_vec(&self.pages).expect("it has only plain things");
        if let Err(error) = write_whole(&self.place, &text) {
            complain!("plumora-daemon: {}: {error}", self.place.display());
        }
    }

    pub fn act(&mut self, does: AccountAct) {
        match does {
            AccountAct::Add { address, name, password } => self.add(&address, name.trim(), password),
            AccountAct::Password { id, password } => {
                let Some(at) = self.place_of(&id) else { return };
                let is_new = password.is_some();
                let password = password.or_else(|| self.password(at, true));
                if let Some(password) = password {
                    self.pages.all[at].password = is_new.then(|| password.clone());
                    self.sync_one(at, password);
                }
            }
            AccountAct::Address { id, address } => {
                let Some(at) = self.place_of(&id) else { return };
                let Ok(address) = Address::typed(&address) else { return };
                (self.pages.all[at].address, self.pages.all[at].is_sought) = (address.whole(), false);
                self.keep();
                self.sync_at(at);
            }
            AccountAct::Use { id, folder, is } => {
                let Some(at) = self.place_of(&id) else { return };
                let Some(one) = self.pages.all[at].calendars.iter_mut().find(|one| one.folder == folder) else {
                    return;
                };
                one.is_used = is;
                if !is {
                    clear(&self.folder, one);
                    if self.pages.new_ones == folder {
                        self.pages.new_ones.clear();
                    }
                }
                self.keep();
                if is {
                    self.sync_at(at);
                }
            }
            AccountAct::Remove(id) => {
                let Some(at) = self.place_of(&id) else { return };
                let mut one = self.pages.all.remove(at);
                if one.calendars.iter().any(|calendar| calendar.folder == self.pages.new_ones) {
                    self.pages.new_ones.clear();
                }
                one.calendars.iter_mut().for_each(|calendar| clear(&self.folder, calendar));
                self.keep();
                if let Ok(keys) = Keys::open(self.bus.as_deref())
                    && let Err(why) = keys.forget(&one.id)
                {
                    complain!("plumora-daemon: a password for a calendar stays in the keyring: {why:?}");
                }
                if let Some(password) = one.password {
                    forget(password.0);
                }
            }
            AccountAct::NewOnes(folder) => {
                let mut all = self.pages.all.iter().flat_map(|one| &one.calendars);
                if folder.is_empty() || all.any(|one| one.folder == folder && one.is_used && one.can_write) {
                    self.pages.new_ones = folder;
                    self.keep();
                }
            }
            AccountAct::Now => {}
        }
        self.tell();
    }

    fn place_of(&self, id: &str) -> Option<usize> {
        self.pages.all.iter().position(|one| one.id == id)
    }

    fn add(&mut self, address: &str, name: &str, password: Secret) {
        let is_by_name = address.is_empty();
        let (address, is_sought) = match Provider::of(name) {
            _ if !address.is_empty() => (address.to_string(), false),
            Some(Provider::Known(_, address)) => (address.to_string(), false),
            _ => (domain(name).unwrap_or_default(), true),
        };
        let Ok(address) = Address::typed(&address).map(|address| address.whole()) else { return };
        // The same one with another password.
        let known = self.pages.all.iter().position(|one| (is_by_name || one.address == address) && one.name == name);
        let at = known.unwrap_or_else(|| {
            let id = format!("{:016x}", print(format!("{address} {name}").as_bytes()));
            self.pages.all.push(One { id, address, is_sought, name: name.into(), ..One::default() });
            self.pages.all.len() - 1
        });
        if at >= MOST {
            self.pages.all.pop();
            return;
        }
        self.pages.all[at].password = Some(password.clone());
        self.sync_one(at, password);
    }

    pub fn sync_all(&mut self) {
        for at in 0..self.pages.all.len() {
            self.sync_at(at);
        }
    }

    fn sync_at(&mut self, at: usize) {
        if let Some(password) = self.password(at, false) {
            self.sync_one(at, password);
        } else {
            self.tell();
        }
    }

    /// Says in the account why there is none.
    fn password(&mut self, at: usize, may_ask: bool) -> Option<Secret> {
        let one = &mut self.pages.all[at];
        if let Some(password) = &one.password {
            return Some(password.clone());
        }
        let found = Keys::open(self.bus.as_deref()).and_then(|keys| keys.read(&one.id, may_ask));
        one.stand = match found {
            Ok(Some(password)) => return Some(Secret(password)),
            Ok(None) | Err(Closed::Missing) => AccountStand::Password,
            Err(Closed::Locked) => AccountStand::Locked,
            Err(Closed::Other(why)) => AccountStand::Other(why),
        };
        None
    }

    fn sync_one(&mut self, at: usize, password: Secret) {
        self.pages.all[at].stand = AccountStand::Busy;
        self.tell();
        let client = Client::new(&self.pages.all[at].name, &password.0);
        forget(password.0);
        let stand = self.sync_with(at, &client);
        let one = &mut self.pages.all[at];
        // It is right, so it can be kept.
        if matches!(stand, AccountStand::Fine | AccountStand::ReadOnly)
            && let Some(password) = one.password.take()
        {
            let kept = Keys::open(self.bus.as_deref()).and_then(|keys| keys.keep(&one.id, &one.name, &password.0));
            match kept {
                Ok(()) => forget(password.0),
                Err(why) => {
                    complain!("plumora-daemon: the password for a calendar is not kept: {why:?}");
                    one.password = Some(password);
                }
            }
        }
        one.stand = stand;
        self.keep();
        self.tell();
    }

    fn sync_with(&mut self, at: usize, web: &dyn Web) -> AccountStand {
        let folders = self.folders();
        let one = &mut self.pages.all[at];
        if one.is_sought {
            let host = one.address.trim_start_matches("https://").trim_end_matches('/');
            match dav::look_for(host, |ask| Client::nobody().ask(ask)) {
                Ok(address) => (one.address, one.is_sought) = (address.whole(), false),
                Err(why) => return stand(why),
            }
        }
        if let Err(why) = find(web, one, folders, &self.folder) {
            return stand(why);
        }
        let (mut first, mut is_whole) = (None, true);
        for calendar in one.calendars.iter_mut().filter(|calendar| calendar.is_used) {
            match sync(web, &self.folder.join(&calendar.folder), calendar, &mut new_name) {
                Ok(is) => is_whole &= is,
                Err(why) => first = first.or(Some(why)),
            }
        }
        match first {
            Some(why) => stand(why),
            None => {
                one.synced = SystemTime::now().duration_since(UNIX_EPOCH).ok().map(|time| time.as_secs() as i64);
                if is_whole { AccountStand::Fine } else { AccountStand::ReadOnly }
            }
        }
    }

    /// Those that have a calendar already.
    fn folders(&self) -> HashSet<String> {
        self.pages.all.iter().flat_map(|one| &one.calendars).map(|one| one.folder.clone()).collect()
    }
}

/// Which calendars there are now. One that has gone from the server takes its copies along.
fn find(web: &dyn Web, one: &mut One, mut folders: HashSet<String>, all: &Path) -> Result<(), Trouble> {
    let typed = Address::typed(&one.address).map_err(Trouble::Other)?;
    let there = dav::calendars(web, &typed)?;
    one.calendars.retain_mut(|kept| {
        let is_there = there.iter().any(|there| there.at.whole() == kept.at);
        if !is_there {
            clear(all, kept);
        }
        is_there
    });
    for there in there {
        let at = there.at.whole();
        if let Some(kept) = one.calendars.iter_mut().find(|kept| kept.at == at) {
            (kept.name, kept.can_write) = (there.name, there.can_write);
            continue;
        }
        let folder = new_folder(&there.name, |name| folders.contains(name) || all.join(name).exists());
        folders.insert(folder.clone());
        let (name, can_write) = (there.name, there.can_write);
        one.calendars.push(Kept { folder, at, name, can_write, is_used: true, ..Kept::default() });
    }
    Ok(())
}

fn new_folder(name: &str, is_taken: impl Fn(&str) -> bool) -> String {
    let plain: String =
        name.to_lowercase().chars().map(|sign| if sign.is_alphanumeric() { sign } else { '-' }).collect();
    let plain: String = plain.trim_matches('-').chars().take(40).collect();
    let plain = if plain.is_empty() { "calendar".to_string() } else { plain };
    let mut folder = plain.clone();
    let mut number = 2;
    while folder == OWN || is_taken(&folder) {
        folder = format!("{plain}-{number}");
        number += 1;
    }
    folder
}

/// Takes away what the server has as well. Something that is only here stays.
fn clear(all: &Path, kept: &mut Kept) {
    let folder = all.join(&kept.folder);
    for (name, one) in std::mem::take(&mut kept.files) {
        let path = folder.join(name);
        if fs::read(&path).is_ok_and(|text| print(&text) == one.base.print) {
            let _ = fs::remove_file(path);
        }
    }
    kept.stand.clear();
    // It fails while something is in it.
    let _ = fs::remove_dir(folder);
}

fn told(kept: &Kept) -> FarCalendar {
    let (folder, name) = (kept.folder.clone(), kept.name.clone());
    FarCalendar { folder, name, is_used: kept.is_used, can_write: kept.can_write }
}

fn stand(why: Trouble) -> AccountStand {
    match why {
        Trouble::Password => AccountStand::Password,
        Trouble::Away => AccountStand::Away,
        Trouble::NoCalendars => AccountStand::NoCalendars,
        Trouble::Other(why) => AccountStand::Other(why),
    }
}

fn new_name() -> io::Result<String> {
    let mut bytes = [0; 16];
    File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}
