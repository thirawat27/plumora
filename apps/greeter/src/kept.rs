//! Who was here last, and with which desktop. Only what somebody has really logged in with is kept: a password that was
//! typed as a name is not.

use std::collections::BTreeMap;
use std::env::var_os;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use plumora_base::{complain, write_whole};

/// Whoever sets up the computer can make it for the login screen.
const FOLDER: &str = "/var/lib/plumora-greeter";
const FILE: &str = "last.json";
/// Nobody has more people.
const MOST: usize = 200;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    pub person: String,
    /// The desktop that was chosen last, by the name of its file, for each person.
    pub sessions: BTreeMap<String, String>,
}

/// Where it is kept, if there is a place at all.
pub fn place() -> Option<PathBuf> {
    if Path::new(FOLDER).is_dir() {
        return Some(Path::new(FOLDER).join(FILE));
    }
    let named = |name| var_os(name).map(PathBuf::from).filter(|it| it.is_absolute());
    let folder = named("XDG_STATE_HOME").or_else(|| Some(named("HOME")?.join(".local/state")))?;
    Some(folder.join("plumora-greeter").join(FILE))
}

impl Kept {
    /// Without a file, or with a broken one, nothing is known.
    pub fn read(place: Option<&Path>) -> Self {
        let text = place.and_then(|place| fs::read(place).ok()).unwrap_or_default();
        serde_json::from_slice(&text).unwrap_or_default()
    }

    /// The desktop that this person had last, or else the last person.
    pub fn session(&self, login: &str) -> Option<&str> {
        self.sessions.get(login).or_else(|| self.sessions.get(&self.person)).map(String::as_str)
    }

    /// The next one can log in too when it cannot be written.
    pub fn keep(&mut self, place: Option<&Path>, login: &str, session: &str) {
        if self.sessions.len() >= MOST {
            self.sessions.clear();
        }
        self.person = login.to_string();
        self.sessions.insert(login.to_string(), session.to_string());
        let written = place.map(|place| write_whole(place, &serde_json::to_vec(self).unwrap_or_default()));
        if let Some(Err(error)) = written {
            complain!("plumora-greeter: the last person is not remembered: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Kept;

    #[test]
    fn everybody_finds_their_own_desktop_again() {
        let folder = std::env::temp_dir().join(format!("plumora-kept-{}", std::process::id()));
        let place = folder.join("state/last.json");
        let mut kept = Kept::read(Some(&place));
        assert_eq!((kept.person.as_str(), kept.session("emma")), ("", None));
        kept.keep(Some(&place), "emma", "sway");
        kept.keep(Some(&place), "bob", "plumora");
        let kept = Kept::read(Some(&place));
        assert_eq!(kept.person, "bob");
        assert_eq!([kept.session("emma"), kept.session("zoe")], [Some("sway"), Some("plumora")]);
        std::fs::write(&place, "{\"person\":").unwrap();
        assert_eq!(Kept::read(Some(&place)), Kept::default());
        std::fs::remove_dir_all(&folder).unwrap();
        // There is a place where nobody can write, or none at all.
        Kept::default().keep(Some("/proc/plumora/last.json".as_ref()), "emma", "sway");
        Kept::default().keep(None, "emma", "sway");
    }
}
