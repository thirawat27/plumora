//! What is wrong with the computer, as the page "Problems" of the settings shows it.

use std::io::Write;
use std::thread;
use std::time::{Duration, Instant};

use plumora_busy::{Of, Reader, Sensors, works};
use plumora_files::disks;
use plumora_link::{Light, Network, Power, Sound, State, Topic};
use plumora_programs::{Folders, Program, installed};
use plumora_why::{About, Finding, Ground, Mend, Slow, battery, network, slow, sound, sound_answers};
use plumora_words::{Language, Words};
use serde_json::json;

use crate::daemon;
use crate::failure::Failure;

/// What happens in this time says how busy the programs are. Until then the daemon has told what it knows.
const LOOK: Duration = Duration::from_secs(1);

#[derive(Default)]
struct Told {
    network: Option<Network>,
    sound: Option<Sound>,
    power: Option<Power>,
    light: Option<Light>,
    airplane: Option<bool>,
}

/// Looks for everything, or only for `about`.
pub fn show(out: &mut impl Write, about: Option<&str>, json: bool) -> Result<(), Failure> {
    let wanted = match about {
        None => About::ALL.to_vec(),
        Some(name) => vec![About::ALL.into_iter().find(|it| it.name() == name).ok_or_else(|| {
            let names = About::ALL.map(About::name).join(", ");
            Failure::Asked(format!("nobody knows what `{name}` is: it is one of {names}"))
        })?],
    };
    let names = Language::of_session().names();
    let programs = installed(&Folders::of_session(), &names.iter().map(String::as_str).collect::<Vec<_>>());
    let (told, found) = look(&wanted, &programs);
    for finding in &found {
        line(out, finding, &programs, json)?;
    }
    if !json {
        if !told {
            writeln!(out, "No desktop answers, so that not all could be looked for.")?;
        } else if found.is_empty() {
            writeln!(out, "Nothing wrong was found.")?;
        }
    }
    Ok(())
}

/// Says as well whether a daemon has told something.
fn look(wanted: &[About], programs: &[Program]) -> (bool, Vec<Finding>) {
    let (mut reader, mut sensors) = (Reader::default(), Sensors::default());
    reader.read();
    let end = Instant::now() + LOOK;
    let told = ask(end);
    thread::sleep(end.saturating_duration_since(Instant::now()));
    let reading = reader.read();
    let all = works(&reading, programs, plumora_base::User::own_number());
    let (is_told, told) = (told.is_some(), told.unwrap_or_default());
    let of = |about: &About| match about {
        About::Slow => {
            let sensed = sensors.read();
            let (disks, power) = (disks(), told.power.as_ref());
            slow(Slow { whole: &reading.whole, works: &all, disks: &disks, sensed: Some(&sensed), power })
        }
        About::Network => {
            let has_trouble = told.network.as_ref().is_some_and(|it| it.trouble.is_some());
            network(told.network.as_ref(), told.airplane, &Ground::read(has_trouble)).into_iter().collect()
        }
        About::Sound => told.sound.as_ref().map(|it| sound(it, sound_answers())).unwrap_or_default(),
        About::Battery => told.power.as_ref().map(|it| battery(it, told.light, &all)).unwrap_or_default(),
    };
    (is_told, wanted.iter().flat_map(of).collect())
}

fn ask(end: Instant) -> Option<Told> {
    let mut talk = daemon::talk().ok()?;
    talk.follow(&[Topic::Network, Topic::Sound, Topic::Power, Topic::Screen, Topic::Airplane]).ok()?;
    let mut told = Told::default();
    while let Ok(Some(state)) = talk.state_until(end) {
        match state {
            State::Network(is) => told.network = Some(is),
            State::Sound(is) => told.sound = Some(is),
            State::Power(is) => told.power = Some(is),
            State::Screen(is) => told.light = is,
            State::Airplane(is) => told.airplane = is,
            _ => {}
        }
    }
    Some(told)
}

fn line(out: &mut impl Write, finding: &Finding, programs: &[Program], json: bool) -> std::io::Result<()> {
    let name = match &finding.who {
        Some(Of::Program(id)) => programs.iter().find(|it| it.id == *id).map_or(id.as_str(), |it| &it.name),
        Some(Of::Other(name)) => name,
        Some(Of::Desktop) => "the desktop",
        Some(Of::System) => "the system",
        None => "",
    };
    let english = Words::of(Language::from_locale("C"));
    let mut values: Vec<(&str, &str)> = finding.values.iter().map(|(name, value)| (*name, value.as_str())).collect();
    values.push(("program", name));
    let (text, help) = (english.fill(finding.text, &values), english.fill(finding.help, &values));
    let page = if let Some(Mend::Page(page)) = &finding.mend { Some(page) } else { None };
    if json {
        let program = if let Some(Of::Program(id)) = &finding.who { Some(id) } else { None };
        let line = json!({ "about": finding.about.name(), "name": finding.name, "text": text, "help": help,
            "program": program, "page": page });
        return writeln!(out, "{line}");
    }
    writeln!(out, "{:<8} {text}\n{:<8} {help}", finding.about.name(), "")?;
    page.map_or(Ok(()), |page| writeln!(out, "{:<8} plumora settings {page}", ""))
}

#[cfg(test)]
mod tests {
    use plumora_link::Sound;
    use plumora_why::sound;

    use super::{line, show};
    use crate::failure::Failure;

    #[test]
    fn a_finding_is_written_for_people_and_for_programs() {
        let found = sound(&Sound::default(), true);
        let mut out = Vec::new();
        line(&mut out, &found[0], &[], false).unwrap();
        line(&mut out, &found[0], &[], true).unwrap();
        let text = String::from_utf8(out).unwrap();
        assert!(text.starts_with("sound    There are no speakers and no headphones\n"), "{text}");
        assert!(text.contains("\n         plumora settings sound\n"), "{text}");
        let last: serde_json::Value = serde_json::from_str(text.lines().last().unwrap()).unwrap();
        assert_eq!((&last["name"], &last["page"]), (&"no-output".into(), &"sound".into()));
    }

    #[test]
    fn only_what_it_knows_can_be_asked() {
        assert!(matches!(show(&mut Vec::new(), Some("weather"), false), Err(Failure::Asked(_))));
    }
}
