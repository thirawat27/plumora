//! The desktops that somebody can log in to, from their files in `wayland-sessions`. Those of X11 are not in there: they
//! need somebody who starts an X server first.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::entry::{Entry, shown};
use crate::exec::{About, Line};
use crate::files::{find_program, programs_in, text_of};
use crate::folders::home;
use crate::program::LARGEST;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Session {
    /// The name of its file: `plumora`.
    pub id: String,
    /// In the language of the screen.
    pub name: String,
    /// What to start, in its words.
    pub words: Vec<String>,
    /// What it calls itself, for `XDG_CURRENT_DESKTOP`.
    pub desktops: Vec<String>,
}

/// All of them, by their names. `data` are folders such as `/usr/share`, the most important first.
pub fn sessions(data: &[PathBuf], languages: &[&str]) -> Vec<Session> {
    let mut found = BTreeMap::new();
    for folder in data {
        for (id, path) in programs_in(&folder.join("wayland-sessions"), &mut |_| {}) {
            // The first one counts, whatever is in it: an empty file hides those behind it.
            found.entry(id).or_insert_with_key(|id| read(id, &path, languages));
        }
    }
    let mut all: Vec<Session> = found.into_values().flatten().collect();
    all.sort_by_key(|session| session.name.to_lowercase());
    all
}

fn read(id: &str, path: &Path, languages: &[&str]) -> Option<Session> {
    let text = text_of(path, LARGEST)?;
    let entry = Entry::read(&text);
    let part = entry.part("Desktop Entry")?;
    if part.yes("Hidden") || part.yes("NoDisplay") {
        return None;
    }
    // Something that was taken away can leave its file behind.
    if part.text("TryExec").is_some_and(|program| find_program(&program, &home()).is_none()) {
        return None;
    }
    let name = part.local("Name", languages).map(shown).filter(|name| !name.is_empty())?;
    let line = Line::read(&part.text("Exec")?).ok()?;
    let about = About { name: &name, icon: "", file: path };
    let words = line.commands(&[], &about).ok()?.pop()?;
    let words = words.into_iter().map(OsString::into_string).collect::<Result<Vec<_>, _>>().ok()?;
    Some(Session { id: id.to_string(), words, desktops: part.list("DesktopNames"), name })
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::sessions;

    #[test]
    fn only_what_somebody_can_begin_is_there() {
        let folder = std::env::temp_dir().join(format!("plumora-sessions-{}", std::process::id()));
        let [first, second] = ["one", "two"].map(|name| folder.join(name));
        let write = |data: &std::path::Path, kind: &str, id: &str, lines: &str| {
            fs::create_dir_all(data.join(kind)).unwrap();
            let text = format!("[Desktop Entry]\n{lines}\n");
            fs::write(data.join(kind).join(format!("{id}.desktop")), text).unwrap();
        };
        let own = "wayland-sessions";
        write(&first, own, "sway", "Name=Sway\nExec=sway");
        write(&second, own, "sway", "Name=Another\nExec=no");
        write(
            &second,
            own,
            "plumora",
            "Name=Plumora\nName[th]=พลูโมรา\nExec=plumora-session \"a b\" %U\nDesktopNames=Plumora;X;",
        );
        write(&first, own, "hidden", "Name=A\nExec=a\nHidden=true");
        write(&second, own, "hidden", "Name=A\nExec=a");
        write(&second, own, "not-shown", "Name=B\nExec=b\nNoDisplay=true");
        write(&second, own, "gone", "Name=C\nExec=c\nTryExec=/nothing/there");
        write(&second, own, "there", "Name=cat\nExec=cat\nTryExec=sh");
        write(&second, own, "nothing", "Name=D");
        write(&second, "xsessions", "old", "Name=E\nExec=e");
        let all = sessions(&[first, second], &["th_TH", "th"]);
        fs::remove_dir_all(&folder).unwrap();
        assert_eq!(all.iter().map(|it| it.id.as_str()).collect::<Vec<_>>(), ["there", "sway", "plumora"]);
        let plumora = &all[2];
        assert_eq!(
            (plumora.name.as_str(), plumora.words.as_slice()),
            ("พลูโมรา", &["plumora-session", "a b"].map(String::from)[..])
        );
        assert_eq!(plumora.desktops, ["Plumora", "X"]);
        assert!(sessions(&["/nothing".into()], &[]).is_empty());
    }
}
