//! The people who use this computer, as the accounts service of the system knows them.

use std::collections::HashMap;
use std::fs::File;
use std::io::Read;

use plumora_base::{clean, forget};
use sha_crypt::{PasswordHasher, ShaCrypt};
use zbus::{Connection, Message, OwnedObjectPath, OwnedVariant};

const ACCOUNTS: &str = "org.freedesktop.Accounts";
const PLACE: &str = "/org/freedesktop/Accounts";
const USER: &str = "org.freedesktop.Accounts.User";
/// Bytes that make 16 letters. The system reads no more letters than that, and writes no more, so that a password with
/// a longer salt never fits.
const SALT: usize = 12;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Person {
    pub place: String,
    pub number: u32,
    pub login: String,
    /// The login where nobody has given a name.
    pub name: String,
    pub is_admin: bool,
    /// Whoever looks at it now.
    pub is_own: bool,
}

/// What somebody fills in now.
pub enum Form {
    Name(String),
    Password { place: String, new: Twice },
    Add { name: String, login: String, new: Twice, is_admin: bool },
    Remove(u32),
}

/// A password that nobody sees is typed twice.
#[derive(Default)]
pub struct Twice(pub [String; 2]);

impl Twice {
    pub fn is_good(&self) -> bool {
        !self.0[0].is_empty() && self.0[0] == self.0[1]
    }

    pub fn take(&mut self) -> String {
        std::mem::take(&mut self.0[0])
    }
}

impl Drop for Twice {
    fn drop(&mut self) {
        self.0.iter_mut().for_each(|one| forget(std::mem::take(one)));
    }
}

/// Whoever looks at it first, and the others as the system has them.
pub fn read(connection: &Connection) -> zbus::Result<Vec<Person>> {
    let own = rustix::process::getuid().as_raw();
    let listed = call(connection, PLACE, ACCOUNTS, "ListCachedUsers", &())?.body();
    let mut places: Vec<OwnedObjectPath> = listed.deserialize()?;
    // Those of a company are only listed when they have been here.
    if let Ok(found) = call(connection, PLACE, ACCOUNTS, "FindUserById", &(i64::from(own),)) {
        places.push(found.body().deserialize()?);
    }
    let mut all = Vec::new();
    for place in places {
        let told = call(connection, place.as_str(), "org.freedesktop.DBus.Properties", "GetAll", &(USER,))?.body();
        let told: HashMap<String, OwnedVariant> = told.deserialize()?;
        all.extend(person(place.as_str(), &told, own));
    }
    all.sort_by_key(|person| (!person.is_own, person.number));
    all.dedup_by_key(|person| person.number);
    Ok(all)
}

fn person(place: &str, told: &HashMap<String, OwnedVariant>, own: u32) -> Option<Person> {
    let text = |name: &str| told.get(name).and_then(|is| <&str>::try_from(&**is).ok()).map(clean).unwrap_or_default();
    let number = u32::try_from(u64::try_from(&**told.get("Uid")?).ok()?).ok()?;
    if told.get("SystemAccount").and_then(|is| bool::try_from(&**is).ok()) == Some(true) && number != own {
        return None;
    }
    let (login, name) = (text("UserName"), text("RealName"));
    let is_admin = told.get("AccountType").and_then(|is| i32::try_from(&**is).ok()) == Some(1);
    let name = if name.is_empty() { login.clone() } else { name };
    Some(Person { place: place.into(), number, login, name, is_admin, is_own: number == own })
}

pub fn set_name(connection: &Connection, place: &str, name: &str) -> zbus::Result<()> {
    call(connection, place, USER, "SetRealName", &(name,)).map(drop)
}

/// It reads the file as whoever asks for it. An empty name takes the picture away.
pub fn set_picture(connection: &Connection, place: &str, file: &str) -> zbus::Result<()> {
    call(connection, place, USER, "SetIconFile", &(file,)).map(drop)
}

pub fn set_admin(connection: &Connection, place: &str, is: bool) -> zbus::Result<()> {
    call(connection, place, USER, "SetAccountType", &(i32::from(is),)).map(drop)
}

/// The service gets it as it is kept, and nobody on the bus can read the password itself.
pub fn set_password(connection: &Connection, place: &str, password: &str) -> zbus::Result<()> {
    let mut salt = [0; SALT];
    File::open("/dev/urandom").and_then(|mut chance| chance.read_exact(&mut salt)).map_err(zbus::Error::from)?;
    let kept = ShaCrypt::default().hash_password_with_salt(password.as_bytes(), &salt);
    let kept = kept.map_err(|error| zbus::Error::Failure(error.to_string()))?;
    call(connection, place, USER, "SetPassword", &(kept.as_str(), "")).map(drop)
}

pub fn add(connection: &Connection, login: &str, name: &str, is_admin: bool, password: &str) -> zbus::Result<()> {
    let made = call(connection, PLACE, ACCOUNTS, "CreateUser", &(login, name, i32::from(is_admin)))?.body();
    let place: OwnedObjectPath = made.deserialize()?;
    set_password(connection, place.as_str(), password)
}

pub fn remove(connection: &Connection, number: u32, with_files: bool) -> zbus::Result<()> {
    call(connection, PLACE, ACCOUNTS, "DeleteUser", &(i64::from(number), with_files)).map(drop)
}

fn call<B>(connection: &Connection, place: &str, interface: &str, what: &str, about: &B) -> zbus::Result<Message>
where
    B: serde::Serialize + zbus::DynamicType,
{
    zbus::block_on(connection.call_method(Some(ACCOUNTS), place, Some(interface), what, about))
}

/// What every distribution takes as the name for the login.
pub fn is_login(name: &str) -> bool {
    let is_first = |sign: char| sign.is_ascii_lowercase() || sign == '_';
    let is_next = |sign: char| is_first(sign) || sign.is_ascii_digit() || sign == '-';
    name.len() <= 31 && name.starts_with(is_first) && name.chars().all(is_next)
}

/// From the name of somebody, as far as it has letters that can be in it.
pub fn login_of(name: &str) -> String {
    let word = name.split_whitespace().next().unwrap_or_default().to_ascii_lowercase();
    let login: String = word.chars().filter(|sign| is_login(&format!("a{sign}"))).collect();
    if is_login(&login) { login } else { String::new() }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use plumora_bus::Trial;
    use sha_crypt::{PasswordHashRef, PasswordVerifier, ShaCrypt};
    use zbus::{OwnedObjectPath, connection};

    use super::{
        ACCOUNTS, PLACE, add, is_login, login_of, read, remove, set_admin, set_name, set_password, set_picture,
    };

    type Done = Arc<Mutex<Vec<String>>>;

    struct Accounts(Done);

    #[zbus::interface(name = "org.freedesktop.Accounts")]
    impl Accounts {
        fn list_cached_users(&self) -> Vec<OwnedObjectPath> {
            ["/user/1", "/user/2"].map(|place| OwnedObjectPath::try_from(place).unwrap()).into()
        }

        fn find_user_by_id(&self, _number: i64) -> OwnedObjectPath {
            OwnedObjectPath::try_from("/user/1").unwrap()
        }

        fn create_user(&self, login: &str, name: &str, kind: i32) -> OwnedObjectPath {
            self.0.lock().unwrap().push(format!("add {login} {name} {kind}"));
            OwnedObjectPath::try_from("/user/2").unwrap()
        }

        fn delete_user(&self, number: i64, with_files: bool) {
            self.0.lock().unwrap().push(format!("remove {number} {with_files}"));
        }
    }

    struct User {
        number: u64,
        login: &'static str,
        name: String,
        kind: i32,
        done: Done,
    }

    #[zbus::interface(name = "org.freedesktop.Accounts.User")]
    impl User {
        #[zbus(property)]
        fn uid(&self) -> u64 {
            self.number
        }

        #[zbus(property)]
        fn user_name(&self) -> &str {
            self.login
        }

        #[zbus(property)]
        fn real_name(&self) -> &str {
            &self.name
        }

        #[zbus(property)]
        fn account_type(&self) -> i32 {
            self.kind
        }

        #[zbus(name = "SetRealName")]
        fn rename(&mut self, name: String) {
            self.name = name;
        }

        #[zbus(name = "SetAccountType")]
        fn change(&mut self, kind: i32) {
            self.kind = kind;
        }

        fn set_icon_file(&self, file: &str) {
            self.done.lock().unwrap().push(format!("picture of {} {file}", self.login));
        }

        fn set_password(&self, kept: &str, hint: &str) {
            let kept = PasswordHashRef::new(kept).unwrap();
            ShaCrypt::default().verify_password(b"open sesame", kept).unwrap();
            let salt = kept.as_str().rsplit('$').nth(1).unwrap();
            assert_eq!(salt.len(), 16, "the system reads no more of it, and then the password never fits");
            self.done.lock().unwrap().push(format!("password of {} {hint}", self.login));
        }
    }

    #[test]
    fn people_are_read_changed_added_and_removed() {
        let (bus, done) = (Trial::new(), Done::default());
        let own = rustix::process::getuid().as_raw();
        let user =
            |number, login, name: &str, kind| User { number, login, name: name.into(), kind, done: done.clone() };
        let service = connection::Builder::address(bus.address.as_str())
            .name(ACCOUNTS)
            .serve_at(PLACE, Accounts(done.clone()))
            .serve_at("/user/1", user(own.into(), "emma", "Emma", 1))
            .serve_at("/user/2", user(u64::from(own) + 1, "bob", "", 0));
        let _service = zbus::block_on(service.build()).unwrap();
        let us = zbus::block_on(connection::Builder::address(bus.address.as_str()).build()).unwrap();
        let all = read(&us).unwrap();
        let short: Vec<_> = all.iter().map(|one| (one.name.as_str(), one.is_admin, one.is_own)).collect();
        assert_eq!(short, [("Emma", true, true), ("bob", false, false)]);
        set_name(&us, "/user/2", "Bob").unwrap();
        set_admin(&us, "/user/2", true).unwrap();
        let bob = read(&us).unwrap().remove(1);
        assert_eq!((bob.name.as_str(), bob.is_admin), ("Bob", true));
        set_picture(&us, "/user/1", "/home/emma/.face").unwrap();
        set_password(&us, "/user/1", "open sesame").unwrap();
        add(&us, "ann", "Ann", false, "open sesame").unwrap();
        remove(&us, 7, true).unwrap();
        let wanted = [
            "picture of emma /home/emma/.face",
            "password of emma ",
            "add ann Ann 0",
            "password of bob ",
            "remove 7 true",
        ];
        assert_eq!(*done.lock().unwrap(), wanted);
    }

    #[test]
    fn a_login_has_only_plain_letters() {
        assert!(is_login("emma-2") && is_login("_x"));
        assert!(!is_login("") && !is_login("2emma") && !is_login("Emma") && !is_login("a b") && !is_login("เอ็มมา"));
        assert!(!is_login(&"a".repeat(32)));
        assert_eq!((login_of("Emma Example").as_str(), login_of("O'Neil X").as_str()), ("emma", "oneil"));
        assert_eq!((login_of("สมชาย ใจดี").as_str(), login_of("").as_str()), ("", ""));
    }
}
