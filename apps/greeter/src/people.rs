//! Who has a home on this computer: whoever may log in and is a person, and not a part of the system.

use std::fs;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};

use plumora_base::clean;

/// Where the settings of most desktops keep the picture of a person.
const PICTURES: &str = "/var/lib/AccountsService/icons";
/// What distributions say, unless their file says something else.
const USUAL: RangeInclusive<u32> = 1000..=60000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Person {
    /// For PAM.
    pub login: String,
    /// For people.
    pub name: String,
    pub picture: Option<PathBuf>,
}

/// As they stand in the files of the system. Whoever is known only to the network can still type a name.
pub fn people() -> Vec<Person> {
    let read = |path: &str| fs::read(path).map(|text| String::from_utf8_lossy(&text).into_owned()).unwrap_or_default();
    let is_there = |path: &Path| path.is_file();
    read_people(&read("/etc/passwd"), &numbers(&read("/etc/login.defs")), &is_there)
}

/// Which numbers people have.
fn numbers(text: &str) -> RangeInclusive<u32> {
    let number = |name: &str| {
        text.lines().find_map(|line| {
            let mut words = line.split_whitespace();
            (words.next()? == name).then(|| words.next()?.parse().ok()).flatten()
        })
    };
    number("UID_MIN").unwrap_or(*USUAL.start())..=number("UID_MAX").unwrap_or(*USUAL.end())
}

/// `login:x:number:group:name,office,phone:home:shell`
fn read_people(text: &str, numbers: &RangeInclusive<u32>, is_there: &dyn Fn(&Path) -> bool) -> Vec<Person> {
    let person = |line: &str| {
        let parts: Vec<&str> = line.split(':').collect();
        let [login, _, number, _, about, home, shell] = parts[..] else { return None };
        // Whoever has no shell in the file has the usual one.
        let shell = if shell.is_empty() { "/bin/sh" } else { shell };
        let is_shell = !["nologin", "false", "true", "sync"].contains(&shell.rsplit('/').next()?);
        let is_person = number.parse().is_ok_and(|number| numbers.contains(&number));
        if login.is_empty() || !is_person || !is_shell || !is_there(Path::new(shell)) {
            return None;
        }
        let name = clean(about.split(',').next().unwrap_or_default());
        let name = if name.is_empty() { clean(login) } else { name };
        let own = Path::new(home);
        let places = [Path::new(PICTURES).join(login), own.join(".face"), own.join(".face.icon")];
        let picture = places.into_iter().find(|place| place.is_absolute() && is_there(place));
        Some(Person { login: login.to_string(), name, picture })
    };
    let mut all: Vec<Person> = Vec::new();
    for person in text.lines().filter_map(person) {
        if all.iter().all(|known| known.login != person.login) {
            all.push(person);
        }
    }
    all.sort_by_key(|person| person.name.to_lowercase());
    all
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{USUAL, numbers, read_people};

    #[test]
    fn only_people_are_in_the_list() {
        let text = "root:x:0:0:root:/root:/bin/bash\n\
                    zoe:x:1002:1002:Zoe,Room 2,,:/home/zoe:/bin/bash\n\
                    emma:x:1000:1000:Emma\u{7} Example:/home/emma:/bin/bash\n\
                    bob:x:1001:1001::/home/bob:\n\
                    mail:x:1003:1003::/var/mail:/usr/sbin/nologin\n\
                    none:x:1004:1004::/:/bin/false\n\
                    gone:x:1005:1005::/home/gone:/opt/shell\n\
                    nobody:x:65534:65534:nobody:/:/bin/bash\n\
                    emma:x:1006:1006:Another:/home/x:/bin/bash\n\
                    broken:x:1007\n:x:1008:1008::/:/bin/sh\n";
        let there =
            ["/bin/bash", "/bin/sh", "/var/lib/AccountsService/icons/emma", "/home/emma/.face", "/home/bob/.face"];
        let people = read_people(text, &USUAL, &|path: &Path| there.iter().any(|it| Path::new(it) == path));
        let all: Vec<_> = people.iter().map(|it| (it.login.as_str(), it.name.as_str())).collect();
        assert_eq!(all, [("bob", "bob"), ("emma", "Emma Example"), ("zoe", "Zoe")]);
        let pictures: Vec<_> = people.iter().map(|it| it.picture.as_ref().and_then(|it| it.to_str())).collect();
        assert_eq!(pictures, [Some("/home/bob/.face"), Some("/var/lib/AccountsService/icons/emma"), None]);
    }

    #[test]
    fn the_system_says_which_numbers_people_have() {
        assert_eq!(numbers("# UID_MIN 5\nUID_MIN\t\t 500\nSYS_UID_MAX 99\nUID_MAX 700 # x\n"), 500..=700);
        assert_eq!(numbers("UID_MIN many\n"), USUAL);
    }
}
