//! Two sides that change the same events, with a server that is only a list.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::address::Address;
use crate::dav::{calendars, look_for};
use crate::round::{Kept, sync};
use crate::web::{Answer, Ask, Trouble, Web};

#[derive(Default)]
struct Server {
    files: RefCell<BTreeMap<String, (u32, String)>>,
    count: RefCell<u32>,
    /// What was asked.
    asked: RefCell<Vec<String>>,
}

impl Server {
    fn put(&self, name: &str, text: &str) {
        *self.count.borrow_mut() += 1;
        let version = *self.count.borrow();
        self.files.borrow_mut().insert(format!("/home/work/{name}"), (version, text.into()));
    }

    fn drop(&self, name: &str) {
        *self.count.borrow_mut() += 1;
        self.files.borrow_mut().remove(&format!("/home/work/{name}"));
    }

    fn texts(&self) -> Vec<String> {
        self.files.borrow().values().map(|(_, text)| text.clone()).collect()
    }

    fn many(parts: &str) -> Answer {
        let body = format!(
            "<multistatus xmlns=\"DAV:\" xmlns:c=\"urn:ietf:params:xml:ns:caldav\" \
             xmlns:s=\"http://calendarserver.org/ns/\">{parts}</multistatus>"
        );
        Answer { code: 207, body: body.into(), ..Answer::default() }
    }

    fn part(at: &str, known: &str) -> String {
        format!(
            "<response><href>{at}</href><propstat><prop>{known}</prop><status>HTTP/1.1 200 OK</status></propstat>\
             <propstat><prop><displayname>no</displayname></prop><status>HTTP/1.1 404 Not Found</status></propstat></response>"
        )
    }
}

impl Web for Server {
    fn ask(&self, ask: &Ask) -> Result<Answer, Trouble> {
        let (path, body) = (ask.at.path.as_str(), String::from_utf8_lossy(ask.body).into_owned());
        let head = |name: &str| ask.heads.iter().find(|(head, _)| *head == name).map(|(_, word)| *word);
        self.asked.borrow_mut().push(format!("{} {path}", ask.what));
        let code = |code| Ok(Answer { code, ..Answer::default() });
        let version = self.files.borrow().get(path).map(|(version, _)| format!("\"{version}\""));
        match (ask.what, path) {
            ("PROPFIND", "/.well-known/caldav") => {
                let person = "<current-user-principal><href>/people/emma/</href></current-user-principal>";
                Ok(Self::many(&Self::part("/", person)))
            }
            ("PROPFIND", "/people/emma/") => {
                Ok(Self::many(&Self::part(path, "<c:calendar-home-set><href>/home/</href></c:calendar-home-set>")))
            }
            ("PROPFIND", "/home/") => {
                let one = |kind: &str, name: &str| {
                    format!(
                        "<resourcetype><collection/><c:calendar/></resourcetype><displayname>{name}</displayname>\
                         <c:supported-calendar-component-set><c:comp name=\"{kind}\"/></c:supported-calendar-component-set>"
                    )
                };
                let parts = Self::part("/home/work/", &one("VEVENT", "Work &amp; more"));
                Ok(Self::many(&(parts + &Self::part("/home/do/", &one("VTODO", "To do")))))
            }
            ("PROPFIND", "/home/work/") if body.contains("getctag") => {
                Ok(Self::many(&Self::part(path, &format!("<s:getctag>{}</s:getctag>", self.count.borrow()))))
            }
            ("PROPFIND", "/home/work/") => {
                let folder = Self::part(path, "<getetag>x</getetag><resourcetype><collection/></resourcetype>");
                let files = self.files.borrow();
                let files = files.iter().map(|(at, (version, _))| {
                    Self::part(at, &format!("<getetag>\"{version}\"</getetag><resourcetype/>"))
                });
                Ok(Self::many(&(folder + &files.collect::<String>())))
            }
            ("REPORT", "/home/work/") => {
                let files = self.files.borrow();
                let files = files.iter().filter(|(at, _)| body.contains(&format!("<d:href>{at}</d:href>")));
                let files = files.map(|(at, (version, text))| {
                    Self::part(
                        at,
                        &format!("<getetag>\"{version}\"</getetag><c:calendar-data>{text}</c:calendar-data>"),
                    )
                });
                Ok(Self::many(&files.collect::<String>()))
            }
            ("PUT", _) => {
                let may = match head("If-Match") {
                    Some(only) => version.as_deref() == Some(only),
                    None => head("If-None-Match") == Some("*") && version.is_none(),
                };
                if !may {
                    return code(412);
                }
                self.put(path.rsplit('/').next().unwrap(), &body);
                Ok(Answer { code: 201, tag: format!("\"{}\"", self.count.borrow()), ..Answer::default() })
            }
            ("DELETE", _) if version.as_deref() == head("If-Match") => {
                self.drop(path.rsplit('/').next().unwrap());
                code(204)
            }
            ("DELETE", _) => code(412),
            _ => code(404),
        }
    }
}

#[test]
fn the_server_of_an_email_address_is_found() {
    let answer = |code| Ok(Answer { code, ..Answer::default() });
    let found = look_for("example.org", |ask| match ask.at.host.as_str() {
        "https://example.org" => answer(200),
        "https://dav.example.org" => answer(404),
        "https://cloud.example.org" => Err(Trouble::Password),
        _ => Err(Trouble::Away),
    });
    assert_eq!(found.unwrap().whole(), "https://cloud.example.org/");
    assert_eq!(look_for("example.org", |_| Err(Trouble::Away)), Err(Trouble::Away));
    assert_eq!(look_for("example.org", |_| answer(200)), Err(Trouble::NoCalendars));
}

struct Trial {
    server: Server,
    folder: PathBuf,
    kept: Kept,
    names: u32,
}

impl Trial {
    fn new(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("plumora-sync-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let at = "https://a.org/home/work/".to_string();
        Self { server: Server::default(), folder, kept: Kept { at, can_write: true, ..Kept::default() }, names: 0 }
    }

    fn sync(&mut self) -> bool {
        let names = &mut self.names;
        let mut new_name = || {
            *names += 1;
            Ok(format!("new{names}"))
        };
        sync(&self.server, &self.folder, &mut self.kept, &mut new_name).unwrap()
    }

    fn write(&self, name: &str, text: &str) {
        fs::write(self.folder.join(name), text).unwrap();
    }

    fn texts(&self) -> Vec<String> {
        let mut files: Vec<_> = fs::read_dir(&self.folder).unwrap().map(|file| file.unwrap().path()).collect();
        files.sort();
        files.iter().map(|file| fs::read_to_string(file).unwrap()).collect()
    }

    /// Both sides have these.
    fn has(&self, texts: &[&str]) {
        assert_eq!(self.texts(), texts);
        assert_eq!(self.server.texts(), texts);
    }
}

impl Drop for Trial {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

#[test]
fn the_calendars_are_found_from_the_name_of_the_server() {
    let found = calendars(&Server::default(), &Address::typed("a.org").unwrap()).unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!((found[0].name.as_str(), found[0].can_write), ("Work & more", true));
    assert_eq!(found[0].at.whole(), "https://a.org/home/work/");
}

#[test]
fn each_side_hears_of_the_other() {
    let mut trial = Trial::new("both");
    trial.server.put("a.ics", "one");
    assert!(trial.sync());
    trial.has(&["one"]);
    trial.write("b.ics", "two");
    trial.sync();
    trial.has(&["one", "two"]);
    trial.write("a.ics", "one more");
    trial.server.put("b.ics", "two more");
    trial.sync();
    trial.has(&["one more", "two more"]);
    fs::remove_file(trial.folder.join("a.ics")).unwrap();
    trial.sync();
    trial.has(&["two more"]);
    trial.server.drop("b.ics");
    trial.sync();
    trial.has(&[]);
    // Once everything is the same, one question is enough.
    trial.sync();
    trial.server.asked.borrow_mut().clear();
    trial.sync();
    assert_eq!(*trial.server.asked.borrow(), ["PROPFIND /home/work/"]);
}

#[test]
fn what_both_have_changed_is_there_twice() {
    let mut trial = Trial::new("twice");
    trial.server.put("a.ics", "UID:a\nx");
    trial.sync();
    trial.write("a.ics", "UID:a\n b\nmine");
    trial.server.put("a.ics", "UID:a\nyours");
    trial.sync();
    trial.has(&["UID:a\nyours", "UID:new1\r\nmine"]);
}

#[test]
fn what_is_newer_is_not_deleted() {
    let mut trial = Trial::new("newer");
    trial.server.put("a.ics", "one");
    trial.server.put("b.ics", "two");
    trial.sync();
    fs::remove_file(trial.folder.join("a.ics")).unwrap();
    trial.server.put("a.ics", "one is newer");
    trial.write("b.ics", "two is newer");
    trial.server.drop("b.ics");
    trial.sync();
    trial.has(&["one is newer", "two is newer"]);
}

#[test]
fn a_folder_that_is_gone_deletes_nothing() {
    let mut trial = Trial::new("gone");
    for number in 0..12 {
        trial.server.put(&format!("{number:02}.ics"), "x");
    }
    trial.sync();
    fs::remove_dir_all(&trial.folder).unwrap();
    trial.sync();
    trial.has(&["x"; 12]);
    // Nor does a server that has lost everything.
    trial.server.files.borrow_mut().clear();
    *trial.server.count.borrow_mut() += 1;
    let gone = sync(&trial.server, &trial.folder, &mut trial.kept, &mut || Ok("n".into()));
    assert!(matches!(gone, Err(Trouble::Other(_))));
    assert_eq!(trial.texts().len(), 12);
}

#[test]
fn a_calendar_that_can_only_be_read_stays_as_it_is() {
    let mut trial = Trial::new("read");
    trial.server.put("a.ics", "one");
    trial.sync();
    trial.kept.can_write = false;
    fs::remove_file(trial.folder.join("a.ics")).unwrap();
    trial.sync();
    trial.has(&["one"]);
    trial.write("b.ics", "mine");
    assert!(!trial.sync());
    assert_eq!(trial.server.texts(), ["one"]);
    assert_eq!(trial.texts(), ["one", "mine"]);
}

#[test]
fn names_of_the_server_stay_in_the_folder() {
    let mut trial = Trial::new("names");
    for name in ["..%2Fout.ics", ".hidden.ics", "without-end"] {
        trial.server.put(name, "x");
    }
    trial.sync();
    assert_eq!(trial.texts(), ["x"; 3]);
    assert!(!Path::new(&trial.folder).with_file_name("out.ics").exists());
    trial.sync();
    assert_eq!(trial.server.files.borrow().len(), 3);
}
