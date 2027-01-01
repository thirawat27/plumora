//! Programs that have ended by themselves. What is known of them stays on this computer.

use serde::{Deserialize, Serialize};

/// Why a program has ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Ended {
    /// With a signal of the kernel.
    Signal(i32),
    /// With a number of its own.
    Code(i32),
}

/// There is nothing in it that a program was given, as what it was to open, and nothing of its surroundings: both can be
/// private.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Crash {
    /// It has this one as long as it is kept, and no other gets it.
    pub number: u32,
    /// The name of its .desktop file without the end, or nothing.
    pub program: String,
    pub name: String,
    /// The file that ran.
    pub file: String,
    /// The number of its process.
    pub process: u32,
    pub how: Ended,
    /// When it has ended, in seconds since 1970. The last time, if it was more than once.
    pub time: i64,
    /// How many seconds it ran.
    pub long: u64,
    /// How often this has happened.
    pub times: u32,
    /// A part of the desktop itself. The session starts it again.
    #[serde(default)]
    pub is_part: bool,
    /// Where the system has kept what was in its memory, if it has.
    #[serde(default)]
    pub record: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CrashAct {
    /// Another part of the desktop has seen one. Its number does not count.
    Tell(Crash),
    /// Somebody goes, and the windows are asked to close. Nobody wants to hear what breaks on the way out.
    Leaving,
    Forget(u32),
    ForgetAll,
}

impl Ended {
    /// Whether a part of the desktop has found a mistake in itself, or the kernel has. Nobody has ended it then.
    pub const fn is_crash(self) -> bool {
        matches!(self, Self::Signal(4..=8 | 11 | 31) | Self::Code(101))
    }

    /// For those who look for the mistake. The same in every language.
    pub fn technical(self) -> String {
        let (number, name, what) = match self {
            Self::Code(code @ (126 | 127)) => return format!("code {code}, it could not run at all"),
            Self::Code(code) => return format!("code {code}"),
            Self::Signal(number) => match number {
                4 => (number, "SIGILL", "an instruction that the processor does not know"),
                5 => (number, "SIGTRAP", "stopped itself at a check"),
                6 => (number, "SIGABRT", "stopped itself after a mistake"),
                7 => (number, "SIGBUS", "memory that is not there"),
                8 => (number, "SIGFPE", "a calculation that is not possible"),
                11 => (number, "SIGSEGV", "memory that is not its own"),
                31 => (number, "SIGSYS", "a call that was forbidden to it"),
                _ => return format!("signal {number}"),
            },
        };
        format!("signal {number} ({name}), {what}")
    }
}

impl Crash {
    /// All that is known, to copy it into a report. `time` is when it was, as it is to be written.
    pub fn report(&self, time: &str) -> String {
        let id = if self.program.is_empty() { String::new() } else { format!(" ({})", self.program) };
        let times = if self.times > 1 { format!(", {} times so far", self.times) } else { String::new() };
        let mut lines = vec![
            format!("Program: {}{id}", self.name),
            format!("File: {}", without_home(&self.file, std::env::var("HOME").ok().as_deref())),
            format!("Ended with: {}", self.how.technical()),
            format!("When: {time}, after {} s{times}", self.long),
        ];
        lines.extend(self.record.as_ref().map(|record| format!("Memory kept in: {record}")));
        lines.push(format!("System: {}", system()));
        lines.push(format!("Desktop: Plumora {}", env!("CARGO_PKG_VERSION")));
        lines.join("\n") + "\n"
    }
}

/// The name of a person is mostly in that of their folder, and a report may go to others.
fn without_home(file: &str, home: Option<&str>) -> String {
    let inside = home.filter(|home| home.len() > 1).and_then(|home| file.strip_prefix(home.trim_end_matches('/')));
    inside.filter(|rest| rest.starts_with('/')).map_or_else(|| file.to_string(), |rest| format!("~{rest}"))
}

fn system() -> String {
    let text = ["/etc/os-release", "/usr/lib/os-release"].iter().find_map(|file| std::fs::read_to_string(file).ok());
    let name = text.as_deref().and_then(|text| text.lines().find_map(|line| line.strip_prefix("PRETTY_NAME=")));
    let name = name.map(|name| name.trim_matches(['"', '\'']).to_string());
    let kernel = rustix::system::uname();
    let kernel = format!("{} {}", kernel.sysname().to_string_lossy(), kernel.release().to_string_lossy());
    let machine = std::env::consts::ARCH;
    name.into_iter().chain([kernel, machine.into()]).collect::<Vec<_>>().join(", ")
}

#[cfg(test)]
mod tests {
    use super::{Crash, Ended, without_home};

    #[test]
    fn a_report_does_not_name_the_person() {
        let of = |file, home| without_home(file, Some(home));
        assert_eq!(of("/home/emma/bin/a", "/home/emma"), "~/bin/a");
        assert_eq!(of("/home/emmanuel/a", "/home/emma"), "/home/emmanuel/a");
        assert_eq!(
            (of("/usr/bin/a", "/"), of("/usr/bin/a", "/home/emma/")),
            ("/usr/bin/a".into(), "/usr/bin/a".into())
        );
    }

    #[test]
    fn a_report_has_all_that_is_known() {
        let crash = Crash {
            number: 3,
            program: "org.a.B".into(),
            name: "B".into(),
            file: "/usr/bin/b".into(),
            process: 77,
            how: Ended::Signal(11),
            time: 0,
            long: 12,
            times: 2,
            is_part: false,
            record: Some("/var/lib/c".into()),
        };
        let report = crash.report("1970-01-01 00:00");
        for part in ["B (org.a.B)", "/usr/bin/b", "SIGSEGV", "1970-01-01 00:00, after 12 s, 2 times", "/var/lib/c"] {
            assert!(report.contains(part), "{report}");
        }
        let plain = Crash { program: String::new(), record: None, times: 1, how: Ended::Code(127), ..crash };
        let report = plain.report("now");
        assert!(!report.contains("()") && !report.contains("times") && !report.contains("Memory"), "{report}");
    }
}
