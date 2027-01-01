//! The printers, by the commands of CUPS that every distribution has. Those near by that need no driver come by
//! themselves.

use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

use plumora_base::clean;

use crate::command::{run, with_rights};
use crate::service::Why;

/// For the answer of a printer in the network.
const PATIENCE: Duration = Duration::from_secs(4);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Printer {
    /// For the commands.
    pub id: String,
    pub name: String,
    pub stand: Stand,
    pub is_usual: bool,
    /// Whether somebody has added it, and it did not come by itself.
    pub is_kept: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stand {
    #[default]
    Waits,
    Prints,
    /// It takes nothing until somebody looks after it.
    Stopped,
}

/// Something that is to be printed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Job {
    pub id: String,
    pub printer: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Printers {
    pub all: Vec<Printer>,
    pub jobs: Vec<Job>,
}

pub fn read() -> Result<Printers, Why> {
    let near = run("lpstat", &["-e"])?;
    let told = |what: &[&str]| run("lpstat", what).unwrap_or_default();
    Ok(printers(&near, &told(&["-l", "-p"]), &told(&["-d"]), &told(&["-o"])))
}

/// `near` has all names, `kept` more about some of them.
fn printers(near: &str, kept: &str, usual: &str, jobs: &str) -> Printers {
    let mut all: Vec<Printer> = Vec::new();
    for line in kept.lines() {
        if let Some(text) = line.strip_prefix("printer ") {
            let id = text.split(' ').next().unwrap_or_default().to_string();
            let stand = match &text[id.len()..] {
                text if text.starts_with(" disabled") => Stand::Stopped,
                text if text.starts_with(" now printing") => Stand::Prints,
                _ => Stand::Waits,
            };
            all.push(Printer { name: id.replace('_', " "), id, stand, is_kept: true, is_usual: false });
        } else if let (Some(name), Some(printer)) = (line.trim().strip_prefix("Description:"), all.last_mut())
            && !clean(name.trim()).is_empty()
        {
            printer.name = clean(name.trim());
        }
    }
    for id in near.lines().map(str::trim).filter(|id| is_id(id)) {
        if !all.iter().any(|printer| printer.id == id) {
            all.push(Printer { id: id.into(), name: id.replace('_', " "), ..Printer::default() });
        }
    }
    let usual = usual.split_once(": ").map(|(_, id)| id.trim());
    all.iter_mut().for_each(|printer| printer.is_usual = Some(printer.id.as_str()) == usual);
    all.sort_by_key(|printer| printer.name.to_lowercase());
    let jobs = jobs.lines().filter_map(|line| {
        let id = line.split_whitespace().next()?;
        let (printer, number) = id.rsplit_once('-')?;
        number.parse::<u32>().ok()?;
        Some(Job { id: id.into(), printer: printer.into() })
    });
    Printers { all, jobs: jobs.collect() }
}

/// For this person only, which needs no rights.
pub fn set_usual(id: &str) -> Result<(), Why> {
    run("lpoptions", &["-d", id]).map(drop)
}

pub fn cancel(job: &str) -> Result<(), Why> {
    run("cancel", &[job]).map(drop)
}

/// It goes on after somebody has looked after it.
pub fn go_on(id: &str) -> Result<(), Why> {
    with_rights("cupsenable", &[id])
}

pub fn remove(id: &str) -> Result<(), Why> {
    with_rights("lpadmin", &["-x", id])
}

/// One in the network, which tells by itself what it can do.
pub fn add(name: &str, address: &str) -> Result<(), Why> {
    let place = place_of(address).ok_or_else(|| Why::Other(address.to_string()))?;
    // Before anybody is asked for a password.
    if !answers(&place) {
        return Err(Why::Silent(address.trim().to_string()));
    }
    keep(name, &["-v", &place, "-m", "everywhere"])
}

/// A new one of this name, with what CUPS has to know of it.
pub fn keep(name: &str, about: &[&str]) -> Result<(), Why> {
    let taken = read()?;
    let id = free_id(name, |id| taken.all.iter().any(|printer| printer.id == id));
    let words = [&["-p", id.as_str(), "-D", name, "-E"], about].concat();
    with_rights("lpadmin", &words).inspect_err(|why| {
        // CUPS keeps one that it could not ask, too, and that prints nothing.
        if *why != Why::NotAllowed && run("lpstat", &["-p", &id]).is_ok() {
            let _ = remove(&id);
        }
    })
}

/// Whether something is there. What only CUPS can find is left to it.
fn answers(place: &str) -> bool {
    host_of(place).is_none_or(|at| answers_at(&at))
}

/// At a name in the network, and the number of a door.
pub fn answers_at(at: &str) -> bool {
    match at.to_socket_addrs() {
        Ok(mut all) => all.any(|one| TcpStream::connect_timeout(&one, PATIENCE).is_ok()),
        Err(_) => true,
    }
}

/// The name in the network and the number of the door, which is 631 where none is said.
fn host_of(place: &str) -> Option<String> {
    let at = place.split_once("://")?.1.split('/').next()?;
    let has_door = at.rsplit_once(':').is_some_and(|(_, door)| door.parse::<u16>().is_ok());
    Some(if has_door { at.to_string() } else { format!("{at}:631") })
}

/// A name or a number in the network is enough.
pub fn place_of(address: &str) -> Option<String> {
    let address = address.trim();
    let is_plain = !address.is_empty() && address.chars().all(|sign| sign.is_ascii_graphic());
    match address.split_once("://") {
        _ if !is_plain => None,
        Some((kind, rest)) => (["ipp", "ipps"].contains(&kind) && !rest.is_empty()).then(|| address.to_string()),
        None if address.starts_with(['-', '/']) => None,
        None => Some(format!("ipp://{address}{}", if address.contains('/') { "" } else { "/ipp/print" })),
    }
}

/// CUPS takes no spaces, and nothing that would be an option for a command.
fn id_of(name: &str) -> String {
    let sign = |sign: char| if sign.is_alphanumeric() { sign } else { '_' };
    let id: String = name.trim().chars().map(sign).take(100).collect();
    if id.is_empty() { "printer".into() } else { id }
}

/// None that another printer has, which would change that one.
fn free_id(name: &str, is_taken: impl Fn(&str) -> bool) -> String {
    let id = id_of(name);
    let numbered = (2..).map(|number| format!("{id}_{number}"));
    [id.clone()].into_iter().chain(numbered).find(|id| !is_taken(id)).unwrap_or(id)
}

fn is_id(id: &str) -> bool {
    !id.is_empty() && !id.starts_with('-') && !id.contains(char::is_whitespace)
}

#[cfg(test)]
mod tests {
    use super::{Job, Stand, answers, free_id, host_of, id_of, place_of, printers};
    use std::net::TcpListener;

    #[test]
    fn what_cups_says_is_read() {
        let kept = "printer Office is idle.  enabled since Thu Dec 31 18:00:00 2026\n\tForm mounted:\n\
                    \tDescription: The office\n\tAlerts: none\n\
                    printer Old_One disabled since Thu Dec 31 18:00:00 2026 -\n\tout of paper\n\tDescription: \n\
                    printer Big now printing Big-12.  enabled since Thu Dec 31 18:00:00 2026\n";
        let told = printers(
            "Big\nOffice\nOld_One\nNear_by\n-x\n",
            kept,
            "system default destination: Office\n",
            "Big-12     emma     1024   Thu Dec 31 18:00:00 2026\nnothing\n",
        );
        let short: Vec<_> =
            told.all.iter().map(|one| (one.name.as_str(), one.stand, one.is_usual, one.is_kept)).collect();
        let wanted = [
            ("Big", Stand::Prints, false, true),
            ("Near by", Stand::Waits, false, false),
            ("Old One", Stand::Stopped, false, true),
            ("The office", Stand::Waits, true, true),
        ];
        assert_eq!(short, wanted);
        assert_eq!(told.jobs, [Job { id: "Big-12".into(), printer: "Big".into() }]);
        assert_eq!(printers("", "", "no system default destination\n", ""), super::Printers::default());
    }

    #[test]
    fn an_address_can_be_short() {
        assert_eq!(place_of(" 192.168.1.9 ").as_deref(), Some("ipp://192.168.1.9/ipp/print"));
        assert_eq!(place_of("printer.local/ipp").as_deref(), Some("ipp://printer.local/ipp"));
        assert_eq!(place_of("ipps://a/b").as_deref(), Some("ipps://a/b"));
        assert!(["", "a b", "file:///etc/passwd", "ipp://", "-x", "/dev/lp0"].iter().all(|it| place_of(it).is_none()));
        assert_eq!((id_of("In the -hall").as_str(), id_of(" ").as_str()), ("In_the__hall", "printer"));
        assert_eq!(id_of("-x"), "_x");
    }

    #[test]
    fn nobody_is_asked_for_a_printer_that_is_not_there() {
        assert_eq!(host_of("ipp://192.168.1.9/ipp/print").as_deref(), Some("192.168.1.9:631"));
        assert_eq!(host_of("ipps://[::1]:8631/ipp").as_deref(), Some("[::1]:8631"));
        assert_eq!(host_of("ipp://[::1]/ipp").as_deref(), Some("[::1]:631"));
        let printer = TcpListener::bind("127.0.0.1:0").unwrap();
        let place = format!("ipp://{}/ipp/print", printer.local_addr().unwrap());
        assert!(answers(&place));
        drop(printer);
        assert!(!answers(&place));
    }

    #[test]
    fn a_new_printer_changes_no_other_one() {
        assert_eq!(free_id("The office", |_| false), "The_office");
        assert_eq!(free_id("The office", |id| ["The_office", "The_office_2"].contains(&id)), "The_office_3");
    }
}
