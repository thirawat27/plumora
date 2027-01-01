//! Shortcuts in the desktop folder, as people know them: something there starts a program or opens a page, a file or a
//! folder that lies elsewhere. They are files that every desktop knows, and files and folders are links.

use std::fs::{self, OpenOptions, Permissions};
use std::io::{self, ErrorKind, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};

use crate::edit::{key, lines};
use crate::entry::{Entry, written};
use crate::exec::Line;
use crate::files::text_of;
use crate::program::{LARGEST, Program};

const PART: &str = "[Desktop Entry]";
/// The address as somebody has written it, because that in the command has other signs.
const PAGE: &str = "X-Plumora-Page";
/// Only a file that may run is shown as a program.
const MODE: u32 = 0o755;
/// Of a name, in bytes. File systems take 255, and a number and the end have to fit as well.
const LONGEST: usize = 200;
const MOST_ALIKE: u32 = 1000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Goal {
    /// With this command.
    Program(String),
    /// At this address.
    Page(String),
    File(PathBuf),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shortcut {
    pub name: String,
    /// Of files and folders it is that of what they are.
    pub icon: String,
    pub goal: Goal,
}

/// Where the shortcut to this program would be.
pub fn shortcut_of(folder: &Path, id: &str) -> PathBuf {
    folder.join(format!("{id}.desktop"))
}

/// Puts a shortcut to a program there, with everything that its own file says.
pub fn put_program(folder: &Path, program: &Program) -> io::Result<PathBuf> {
    let gone = || io::Error::new(ErrorKind::NotFound, "the file of the program has gone");
    let text = text_of(&program.file, LARGEST).ok_or_else(gone)?;
    fs::create_dir_all(folder)?;
    let place = shortcut_of(folder, &program.id);
    write_new(&place, &text)?;
    Ok(place)
}

/// The address as a browser takes it, or nothing if it is none.
pub fn address(text: &str) -> Option<String> {
    let text = text.trim();
    let (scheme, rest) = text.split_once("://").unwrap_or(("https", text));
    let is_web = scheme.eq_ignore_ascii_case("https") || scheme.eq_ignore_ascii_case("http");
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let is_odd = |sign: char| sign.is_whitespace() || sign.is_control();
    if !is_web || host.is_empty() || host.starts_with(['.', '-']) || rest.contains(is_odd) {
        return None;
    }
    // These mean something in a command.
    let rest = rest.replace('"', "%22").replace('`', "%60").replace('$', "%24").replace('\\', "%5C");
    Some(format!("{}://{rest}", scheme.to_lowercase()))
}

impl Shortcut {
    /// What somebody can change of it. Nothing if the file is no shortcut.
    pub fn read(file: &Path, languages: &[&str]) -> Option<Self> {
        if let Some(program) = Program::read(file, languages) {
            let text = text_of(file, LARGEST)?;
            let page = Entry::read(&text).part("Desktop Entry").and_then(|part| part.text(PAGE));
            let goal = page.map_or(Goal::Program(program.line), Goal::Page);
            return Some(Self { name: program.name, icon: program.icon, goal });
        }
        let to = fs::read_link(file).ok()?;
        let name = file.file_name()?.to_string_lossy().into_owned();
        Some(Self { name, icon: String::new(), goal: Goal::File(file.parent()?.join(to)) })
    }

    /// Makes it in this folder, and says where it is.
    pub fn make(&self, folder: &Path) -> io::Result<PathBuf> {
        let name = self.file_name()?;
        fs::create_dir_all(folder)?;
        match &self.goal {
            Goal::File(to) => free(folder, &name, |place| symlink(to, place)),
            _ => {
                let text = with(&format!("{PART}\nType=Application\n"), &self.lines()?);
                free(folder, &name, |place| write_new(place, &text))
            }
        }
    }

    /// Changes the one that is there, and says where it is then: the name of a link is that of its file.
    pub fn change(&self, file: &Path) -> io::Result<PathBuf> {
        let folder = file.parent().ok_or(ErrorKind::InvalidInput)?;
        let name = self.file_name()?;
        if let Goal::File(to) = &self.goal {
            let place = folder.join(&name);
            if place != file && place.symlink_metadata().is_ok() {
                return Err(ErrorKind::AlreadyExists.into());
            }
            if !file.symlink_metadata()?.is_symlink() {
                return Err(ErrorKind::InvalidInput.into());
            }
            let new = beside(file)?;
            symlink(to, &new)?;
            exchange(&new, &place)?;
            if place != file {
                fs::remove_file(file)?;
            }
            return Ok(place);
        }
        let gone = || io::Error::new(ErrorKind::NotFound, "the shortcut has gone");
        let text = with(&text_of(file, LARGEST).ok_or_else(gone)?, &self.lines()?);
        // A link to the file of the system becomes a file of its own, and that of the system stays as it is.
        let new = beside(file)?;
        write_new(&new, &text)?;
        exchange(&new, file)?;
        Ok(file.to_path_buf())
    }

    fn file_name(&self) -> io::Result<String> {
        let name = self.name.trim();
        if name.is_empty() || name.contains(char::is_control) {
            return Err(io::Error::new(ErrorKind::InvalidInput, "that is no name"));
        }
        let name = name.replace('/', "-");
        // With a dot before it nobody would see it.
        let name = name.trim_start_matches('.');
        let name = &name[..name.floor_char_boundary(LONGEST)];
        if name.is_empty() {
            return Err(io::Error::new(ErrorKind::InvalidInput, "that is no name"));
        }
        let Goal::File(to) = &self.goal else { return Ok(format!("{name}.desktop")) };
        // By its end everybody knows what kind of file it is.
        let end = to.extension().filter(|_| !to.is_dir()).and_then(|end| end.to_str());
        let has = |end: &str| Path::new(name).extension().is_some_and(|it| it.eq_ignore_ascii_case(end));
        Ok(end.filter(|end| !has(end)).map_or_else(|| name.to_string(), |end| format!("{name}.{end}")))
    }

    /// Those of the file that say all this.
    fn lines(&self) -> io::Result<Vec<(&'static str, String)>> {
        let broken = || io::Error::new(ErrorKind::InvalidInput, "nothing could start like that");
        if self.icon.contains(char::is_control) {
            return Err(broken());
        }
        let (line, page) = match &self.goal {
            Goal::Program(line) => (line.clone(), None),
            Goal::Page(page) => {
                let page = address(page).ok_or_else(broken)?;
                (format!("xdg-open \"{}\"", page.replace('%', "%%")), Some(page))
            }
            Goal::File(_) => return Err(broken()),
        };
        if line.contains(char::is_control) || Line::read(&line).is_err() {
            return Err(broken());
        }
        let mut all = vec![("Name", written(self.name.trim())), ("Exec", written(&line))];
        all.extend((!self.icon.is_empty()).then(|| ("Icon", written(&self.icon))));
        all.extend(page.map(|page| (PAGE, page)));
        Ok(all)
    }
}

/// The text with these values, each in the place of all that it had in any language.
fn with(text: &str, values: &[(&str, String)]) -> String {
    let (mut after, mut is_begun) = (String::new(), false);
    for (line, is_inside) in lines(text) {
        if is_inside && values.iter().any(|(name, _)| *name == key(line)) {
            continue;
        }
        after.extend([line, "\n"]);
        if line.trim() == PART && !std::mem::replace(&mut is_begun, true) {
            values.iter().for_each(|(name, value)| after.extend([name, "=", value.as_str(), "\n"]));
        }
    }
    after
}

fn write_new(place: &Path, text: &str) -> io::Result<()> {
    let mut file = OpenOptions::new().write(true).create_new(true).mode(MODE).open(place)?;
    let written = file.write_all(text.as_bytes()).and_then(|()| file.set_permissions(Permissions::from_mode(MODE)));
    if written.is_err() {
        _ = fs::remove_file(place);
    }
    written
}

/// A place that nobody sees until it is done.
fn beside(file: &Path) -> io::Result<PathBuf> {
    let name = file.file_name().ok_or(ErrorKind::InvalidInput)?.to_string_lossy().into_owned();
    Ok(file.with_file_name(format!(".{}.new-{}", &name[..name.floor_char_boundary(LONGEST)], std::process::id())))
}

fn exchange(new: &Path, place: &Path) -> io::Result<()> {
    fs::rename(new, place).inspect_err(|_| _ = fs::remove_file(new))
}

/// Never over something else: a name that is taken gets a number.
fn free(folder: &Path, name: &str, make: impl Fn(&Path) -> io::Result<()>) -> io::Result<PathBuf> {
    let (stem, end) = name.rsplit_once('.').filter(|(stem, _)| !stem.is_empty()).unwrap_or((name, ""));
    for number in 1..MOST_ALIKE {
        let place = folder.join(match (number, end) {
            (1, _) => name.to_string(),
            (_, "") => format!("{stem} {number}"),
            _ => format!("{stem} {number}.{end}"),
        });
        match make(&place) {
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
            other => return other.map(|()| place),
        }
    }
    Err(ErrorKind::AlreadyExists.into())
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::{PermissionsExt, symlink};
    use std::path::{Path, PathBuf};

    use super::{Goal, Shortcut, address, put_program};
    use crate::program::Program;

    struct Disk(PathBuf);

    impl Disk {
        fn new(name: &str) -> Self {
            let folder = std::env::temp_dir().join(format!("plumora-shortcut-{}-{name}", std::process::id()));
            fs::create_dir_all(&folder).unwrap();
            Self(folder)
        }
    }

    impl Drop for Disk {
        fn drop(&mut self) {
            _ = fs::remove_dir_all(&self.0);
        }
    }

    const WEB: &str = "[Desktop Entry]\nType=Application\nName=Web\nName[th]=เว็บ\nExec=sh %U\nIcon=web\nTerminal=true\n\
                       Actions=new;\n[Desktop Action new]\nName=New\nExec=sh -n\n";

    fn page(name: &str, address: &str) -> Shortcut {
        Shortcut { name: name.into(), icon: "web".into(), goal: Goal::Page(address.into()) }
    }

    #[test]
    fn a_program_is_put_there_and_changed_without_its_own_file() {
        let disk = Disk::new("program");
        let (own, desktop) = (disk.0.join("org.web.desktop"), disk.0.join("Desktop"));
        fs::write(&own, WEB).unwrap();
        let place = put_program(&desktop, &Program::read(&own, &["th"]).unwrap()).unwrap();
        assert_eq!(
            (place.file_name().unwrap(), fs::read_to_string(&place).unwrap()),
            ("org.web.desktop".as_ref(), WEB.into())
        );
        assert_eq!(fs::metadata(&place).unwrap().permissions().mode() & 0o777, 0o755);
        assert!(put_program(&desktop, &Program::read(&own, &[]).unwrap()).is_err(), "it is there already");
        let mut is = Shortcut::read(&place, &["th"]).unwrap();
        assert_eq!(is, Shortcut { name: "เว็บ".into(), icon: "web".into(), goal: Goal::Program("sh %U".into()) });
        (is.name, is.icon, is.goal) = ("ของฉัน".into(), "/a b.png".into(), Goal::Program(r"sh -c 'a\b'".into()));
        assert_eq!(is.change(&place).unwrap(), place);
        assert_eq!(Shortcut::read(&place, &["th"]).unwrap(), is);
        let program = Program::read(&place, &["de"]).unwrap();
        assert!(program.in_terminal && program.actions[0].name == "New" && program.name == "ของฉัน");
        assert_eq!(fs::read_to_string(&own).unwrap(), WEB);
        for (name, line) in [(" ", "sh"), ("a\nb", "sh"), ("a", ""), ("a", "sh 'open"), ("a", "sh\nExec=b")] {
            let broken = Shortcut { name: name.into(), icon: String::new(), goal: Goal::Program(line.into()) };
            assert!(broken.change(&place).is_err() && broken.make(&desktop).is_err(), "{name} {line}");
        }
        assert_eq!(fs::read_dir(&desktop).unwrap().count(), 1, "nothing is left behind");
    }

    #[test]
    fn a_link_to_the_file_of_the_system_becomes_an_own_one() {
        let disk = Disk::new("system");
        let (own, place) = (disk.0.join("own"), disk.0.join("web.desktop"));
        fs::write(&own, WEB).unwrap();
        fs::set_permissions(&own, fs::Permissions::from_mode(0o644)).unwrap();
        symlink(&own, &place).unwrap();
        let is = Shortcut { name: "B".into(), ..Shortcut::read(&place, &[]).unwrap() };
        is.change(&place).unwrap();
        assert_eq!((fs::read_to_string(&own).unwrap().as_str(), Shortcut::read(&place, &[]).unwrap()), (WEB, is));
    }

    #[test]
    fn a_page_is_opened_at_its_address() {
        let disk = Disk::new("page");
        let one = page("A/B", "example.com/a%20b?q=$(touch x)&r=`y`".replace(' ', "+").as_str());
        let place = one.make(&disk.0).unwrap();
        assert_eq!(place, disk.0.join("A-B.desktop"));
        let program = Program::read(&place, &[]).unwrap();
        let words = crate::exec::Line::read(&program.line).unwrap().commands(&[], &program.about()).unwrap();
        assert_eq!(words, [["xdg-open", "https://example.com/a%20b?q=%24(touch+x)&r=%60y%60"]]);
        let Goal::Page(known) = Shortcut::read(&place, &[]).unwrap().goal else { panic!("it is a page") };
        assert_eq!(Some(known.clone()), address(&known));
        assert_eq!(one.make(&disk.0).unwrap(), disk.0.join("A-B 2.desktop"));
        page("C", "http://localhost:80").change(&place).unwrap();
        assert!(fs::read_to_string(&place).unwrap().contains("\nExec=xdg-open \"http://localhost:80\"\n"));
    }

    #[test]
    fn only_addresses_of_pages_are_taken() {
        assert_eq!(address(" Example.com ").as_deref(), Some("https://Example.com"));
        assert_eq!(address("HTTP://a/b").as_deref(), Some("http://a/b"));
        for wrong in ["", "https://", "file:///etc", "javascript://a", "a b", "a\nb", "/home", "-x"] {
            assert_eq!(address(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn files_and_folders_are_links() {
        let disk = Disk::new("link");
        let (letter, desktop) = (disk.0.join("letter.txt"), disk.0.join("Desktop"));
        fs::write(&letter, "text").unwrap();
        let to =
            |name: &str, to: &Path| Shortcut { name: name.into(), icon: String::new(), goal: Goal::File(to.into()) };
        let place = to("จดหมาย", &letter).make(&desktop).unwrap();
        assert_eq!(place, desktop.join("จดหมาย.txt"));
        assert_eq!(fs::read_to_string(&place).unwrap(), "text");
        assert_eq!(Shortcut::read(&place, &[]).unwrap(), to("จดหมาย.txt", &letter));
        let other = to("letter.TXT", &letter).make(&desktop).unwrap();
        assert_eq!(other, desktop.join("letter.TXT"));
        assert!(to("letter.TXT", &disk.0).change(&place).is_err(), "never over another one");
        let moved = to("Folder", &disk.0).change(&place).unwrap();
        assert!(moved.is_dir() && moved == desktop.join("Folder") && place.symlink_metadata().is_err());
        assert!(to("a", &disk.0).change(&letter).is_err() && letter.exists(), "a file is no shortcut");
        assert_eq!(Shortcut::read(&letter, &[]), None);
        assert_eq!(fs::read_dir(&desktop).unwrap().count(), 2);
    }
}
