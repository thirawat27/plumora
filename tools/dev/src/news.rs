//! Says whether Luminus and the C libraries of its list have a newer version. Plumora has to bring their fixes itself.

use std::path::Path;
use std::process::Command;

use super::steps::output;

type Version = Vec<u32>;

const LUMINUS: &str = "https://github.com/thirawat27/luminus.git";

pub fn run(root: &Path) -> Result<(), String> {
    let lock = root.join("package/luminus");
    let lock = std::fs::read_to_string(&lock).map_err(|error| format!("{}: {error}", lock.display()))?;
    let lock: Vec<&str> = lock.lines().filter(|line| !line.starts_with('#')).flat_map(str::split_whitespace).collect();
    let [version, commit, _] = lock[..] else { return Err("package/luminus has no version, commit and sum".into()) };
    let list = format!("https://raw.githubusercontent.com/thirawat27/luminus/{commit}/package/libraries");
    let list = output(Command::new("curl").args(["--fail", "--silent", "--show-error", "--location", &list]))?;

    let mut old = 0;
    // One that is not finished is older than any finished one, and there may be none yet.
    let tags = output(Command::new("git").args(["ls-remote", "--tags", "--refs", LUMINUS]))?;
    if let Some(newest) = newest(&tags).filter(|newest| version_in(version).is_none_or(|here| *newest > here)) {
        old += 1;
        println!("luminus: {} is there, and here is {version}", shown(&newest));
    }
    let more = root.join("package/any/libraries");
    let more = std::fs::read_to_string(&more).map_err(|error| format!("{}: {error}", more.display()))?;
    for line in list.lines().chain(more.lines()).filter(|line| !line.starts_with('#')) {
        let words: Vec<&str> = line.split_whitespace().collect();
        let [name, _, here, home, ..] = words[..] else { return Err(format!("this is no library: {line}")) };
        let here_as_version = version_in(here).ok_or_else(|| format!("{name}: {here} is no version"))?;
        let tags = output(Command::new("git").args(["ls-remote", "--tags", "--refs", home]))?;
        let newest = newest(&tags).ok_or_else(|| format!("{name}: {home} has no versions"))?;
        if newest > here_as_version {
            old += 1;
            println!("{name}: {} is there, and here is {here}", shown(&newest));
        }
    }
    if old == 0 {
        println!("All libraries are the newest ones.");
        return Ok(());
    }
    Err(format!(
        "{old} are old. Luminus keeps the list of the libraries, and package/luminus says which version of it is used. \
         package/any/libraries has those that only the archive for all distributions brings."
    ))
}

/// The highest of the tags, as `git ls-remote` lists them.
fn newest(tags: &str) -> Option<Version> {
    tags.lines().filter_map(|line| version_in(line.rsplit_once("refs/tags/")?.1)).max()
}

/// `1.2.3`, also behind a name as in `pixman-1.2.3` or `v1.2.3`. One that is not finished counts as none: `1.2.0-rc1`,
/// and `1.2.91`
/// of Wayland.
fn version_in(tag: &str) -> Option<Version> {
    let number = tag.rsplit_once('-').map_or(tag, |(_, number)| number);
    let number = number.strip_prefix('v').unwrap_or(number);
    let is_name = |name: &str| name.chars().all(|sign| sign.is_ascii_lowercase());
    if !is_name(tag[..tag.len() - number.len()].trim_end_matches('-')) {
        return None;
    }
    let parts: Option<Version> = number.split('.').map(|part| part.parse().ok()).collect();
    parts.filter(|parts| (2..=3).contains(&parts.len()) && parts.get(2).is_none_or(|part| !(90..100).contains(part)))
}

fn shown(version: &Version) -> String {
    version.iter().map(u32::to_string).collect::<Vec<_>>().join(".")
}

#[cfg(test)]
mod tests {
    use super::{newest, version_in};

    #[test]
    fn only_finished_versions_count() {
        assert_eq!(version_in("0.20.3"), Some(vec![0, 20, 3]));
        assert_eq!(version_in("pixman-0.46.4"), Some(vec![0, 46, 4]));
        assert_eq!(version_in("v0.5.0"), Some(vec![0, 5, 0]));
        assert_eq!(version_in("1.50"), Some(vec![1, 50]));
        assert_eq!(version_in("libdrm-2.4.134"), Some(vec![2, 4, 134]));
        for other in ["0.21.0-rc1", "xkbcommon-1.14.0-beta2", "1.25.91", "trunk-20030916", "via-1-2-0-2004-merge", ""] {
            assert_eq!(version_in(other), None, "{other}");
        }
    }

    #[test]
    fn the_newest_is_the_highest_number() {
        let tags = "aa\trefs/tags/0.9.0\nbb\trefs/tags/0.20.3\ncc\trefs/tags/0.21.0-rc1\ndd\trefs/tags/0.3";
        assert_eq!(newest(tags), Some(vec![0, 20, 3]));
        assert_eq!(newest(""), None);
    }
}
