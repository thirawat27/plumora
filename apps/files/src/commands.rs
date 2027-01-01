//! The commands that somebody has made, for the menu of files. They are in a file of their own, one in each line, such as
//! `Make smaller = mogrify -resize 50% %F`.

use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use plumora_base::write_whole;
use plumora_look::programs::{StartError, own_folder, run, text_of};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Own {
    pub name: String,
    pub line: String,
}

/// Nobody makes more by hand.
const LARGEST: u64 = 1 << 18;
const SENDS: &str = "plumora-send";

pub fn place() -> Option<PathBuf> {
    Some(own_folder(&|name| std::env::var_os(name), "XDG_CONFIG_HOME", ".config")?.join("plumora/file-commands"))
}

pub fn read(text: &str) -> Vec<Own> {
    let lines = text.lines().map(str::trim).filter(|line| !line.starts_with('#'));
    let own = |line: &str| {
        let (name, line) = line.split_once('=')?;
        let own = Own { name: name.trim().into(), line: line.trim().into() };
        (!own.name.is_empty() && !own.line.is_empty()).then_some(own)
    };
    lines.filter_map(own).collect()
}

pub fn load() -> Vec<Own> {
    place().and_then(|place| text_of(&place, LARGEST)).map(|text| read(&text)).unwrap_or_default()
}

pub fn save(all: &[Own]) -> io::Result<()> {
    let place = place().ok_or(io::ErrorKind::NotFound)?;
    std::fs::create_dir_all(place.parent().ok_or(io::ErrorKind::NotFound)?)?;
    let plain = |text: &str| text.replace(['\n', '\r'], " ").trim().to_string();
    let lines = all.iter().map(|own| format!("{} = {}\n", plain(&own.name).replace('=', "-"), plain(&own.line)));
    write_whole(&place, lines.collect::<String>().as_bytes())
}

impl Own {
    /// What the shell gets. The files come beside the line and never in it, so that no name of a file is ever read as a
    /// command. `%F` are all of them, `%f` is the first one, and without either they come at the end.
    fn script(&self) -> String {
        let mut script = String::new();
        let (mut signs, mut has_files) = (self.line.chars().peekable(), false);
        while let Some(sign) = signs.next() {
            let word = match (sign, signs.peek()) {
                ('%', Some('F')) => Some("\"$@\""),
                ('%', Some('f')) => Some("\"$1\""),
                ('%', Some('%')) => Some("%"),
                _ => None,
            };
            match word {
                Some(word) => {
                    has_files |= word != "%";
                    signs.next();
                    script.push_str(word);
                }
                None => script.push(sign),
            }
        }
        if !has_files {
            script.push_str(" \"$@\"");
        }
        script
    }

    /// Runs it in this folder, and does not wait.
    pub fn run(&self, folder: &Path, files: &[PathBuf]) -> io::Result<()> {
        let mut command = Command::new("sh");
        command
            .args(["-c", &self.script(), "sh"])
            .args(files)
            .current_dir(folder)
            .stdin(Stdio::null())
            .stdout(Stdio::null());
        let mut child = command.spawn()?;
        // Somebody has to hear that it has ended, or it would stay in the list of processes.
        _ = std::thread::Builder::new().name("command".into()).spawn(move || child.wait());
        Ok(())
    }
}

/// Opens the window with the code for these files.
pub fn to_phone(files: Vec<PathBuf>) -> Result<(), StartError> {
    let words = [plumora_base::place_of(SENDS).into(), "give".into()];
    run(&words.into_iter().chain(files.into_iter().map(Into::into)).collect::<Vec<_>>())
}

pub fn from_phone() -> Result<(), StartError> {
    run(&[plumora_base::place_of(SENDS).into(), "take".into()])
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::time::{Duration, Instant};

    use super::{Own, read};
    use crate::testing::Disk;

    #[test]
    fn lines_become_commands() {
        let all = read("# mine\nSmaller = mogrify -resize 50% %F\n\n= none\nodd\nA=b=c\n");
        let names: Vec<_> = all.iter().map(|own| (own.name.as_str(), own.line.as_str())).collect();
        assert_eq!(names, [("Smaller", "mogrify -resize 50% %F"), ("A", "b=c")]);
        let script = |line: &str| Own { name: "a".into(), line: line.into() }.script();
        assert_eq!(script("a 50%% %f"), "a 50% \"$1\"");
        assert_eq!(script("a 50% %F -b"), "a 50% \"$@\" -b");
        assert_eq!(script("a"), "a \"$@\"");
    }

    #[test]
    fn a_name_is_never_read_as_a_command() {
        let disk = Disk::new("command");
        let odd = disk.path("$(touch bad); touch bad \"'");
        fs::write(&odd, "is here").unwrap();
        let own = Own { name: "a".into(), line: "cat %F > out.part; mv out.part out".into() };
        own.run(&disk.0, std::slice::from_ref(&odd)).unwrap();
        let begun = Instant::now();
        while !disk.path("out").exists() && begun.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(fs::read_to_string(disk.path("out")).unwrap(), "is here");
        assert!(!disk.path("bad").exists());
    }
}
