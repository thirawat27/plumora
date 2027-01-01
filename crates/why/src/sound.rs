//! Why nothing is heard.

use plumora_link::{Act, Level, Sound, SoundAct, Source};
use plumora_words::to_say;

use crate::finding::{About, Finding, Mend};

/// Nobody hears less than this.
const QUIET: u16 = 5;
/// What can be heard, and frightens nobody.
const HEARD: u16 = 40;

/// `answers` says whether there is somebody who plays sounds at all.
pub fn sound(is: &Sound, answers: bool) -> Vec<Finding> {
    let new = |name, text, help| Finding::new(About::Sound, name, text, help);
    if is.outputs.is_empty() {
        let found = if answers {
            let help = to_say("Plug them in, or connect them with Bluetooth");
            new("no-output", to_say("There are no speakers and no headphones"), help).mend(Mend::Page("sound"))
        } else {
            let help = to_say("PipeWire or PulseAudio has to run. Logging out and in again starts it");
            new("no-service", to_say("The service for the sound does not run"), help)
        };
        return vec![found];
    }
    let mut found = Vec::new();
    match is.outputs.iter().find(|output| output.is_chosen) {
        None => {
            let (text, help) = (to_say("No speaker is chosen"), to_say("{device} could play it"));
            let first = &is.outputs[0];
            let act = Act::Sound(SoundAct::Choose(Source::Output(first.id.clone())));
            found.push(new("none-chosen", text, help).with("device", &*first.name).does(act));
        }
        Some(output) => {
            let source = Source::Output(output.id.clone());
            let (muted, low) = (to_say("The sound is off"), to_say("The volume is nearly zero"));
            let level = (output.level, "muted", muted, "quiet", low, HEARD);
            let help = to_say("It would come out of {device}");
            found.extend(of_level(level, help, source).map(|it| it.with("device", &*output.name)));
        }
    }
    for player in &is.players {
        let source = Source::Player(player.number);
        let (muted, low) = (to_say("The sound of {name} is off"), to_say("{name} plays with nearly no volume"));
        let level = (player.level, "program-muted", muted, "program-quiet", low, 100);
        let help = to_say("Only this program cannot be heard");
        found.extend(of_level(level, help, source).map(|it| it.with("name", &*player.name)));
    }
    found
}

type Names = (Level, &'static str, &'static str, &'static str, &'static str, u16);

fn of_level((level, off, muted, quiet, low, loud): Names, help: &'static str, source: Source) -> Option<Finding> {
    if level.is_silent {
        let act = Act::Sound(SoundAct::Silent(source, false));
        return Some(Finding::new(About::Sound, off, muted, help).does(act));
    }
    let act = Act::Sound(SoundAct::Loud(source, loud));
    (level.loud < QUIET).then(|| Finding::new(About::Sound, quiet, low, help).does(act))
}

#[cfg(test)]
mod tests {
    use plumora_link::{Act, Device, Level, Player, Sound, SoundAct, Source};

    use super::sound;
    use crate::finding::Mend;

    fn output(loud: u16, is_silent: bool, is_chosen: bool) -> Sound {
        let level = Level { loud, is_silent };
        Sound {
            outputs: vec![Device { id: "a".into(), name: "Speakers".into(), level, is_chosen }],
            ..Sound::default()
        }
    }

    fn names(is: &Sound) -> Vec<&'static str> {
        sound(is, true).iter().map(|it| it.name).collect()
    }

    #[test]
    fn what_keeps_it_silent_is_found() {
        assert_eq!(sound(&Sound::default(), false)[0].name, "no-service");
        assert_eq!(names(&Sound::default()), ["no-output"]);
        assert!(names(&output(50, false, true)).is_empty());
        assert_eq!(names(&output(50, false, false)), ["none-chosen"]);
        assert_eq!(names(&output(0, false, true)), ["quiet"]);
        let found = sound(&output(0, true, true), true);
        let act = Act::Sound(SoundAct::Silent(Source::Output("a".into()), false));
        assert_eq!((found[0].name, &found[0].mend), ("muted", &Some(Mend::Does(act))));
    }

    #[test]
    fn a_program_can_be_silent_alone() {
        let mut is = output(50, false, true);
        let level = |loud, is_silent| Level { loud, is_silent };
        let player = |number, level| Player {
            number,
            program: String::new(),
            name: "Films".into(),
            title: String::new(),
            level,
        };
        is.players = vec![player(1, level(100, false)), player(2, level(100, true)), player(3, level(0, false))];
        assert_eq!(names(&is), ["program-muted", "program-quiet"]);
    }
}
