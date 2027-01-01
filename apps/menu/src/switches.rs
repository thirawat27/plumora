//! What a sentence turns on or off, such as `turn off wifi`.

use plumora_look::link::{Act, BluetoothAct, NetworkAct, SoundAct, Source};
use plumora_look::settings::{AWAKE, DARK, NIGHT, Night, QUIET, Settings};
use plumora_look::words::{Words, to_say};
use plumora_look::{Picture, picture};
use plumora_search::{Order, Thing};

use crate::entries::{Entry, Sign, What};
use crate::known::{Known, Stand};

/// Its name, its picture, and the page of the settings that has it.
const fn of(thing: Thing) -> (&'static str, Picture, &'static str) {
    match thing {
        Thing::Dark => (to_say("Dark mode"), picture!("icons", "palette"), "personalize"),
        Thing::Quiet => (to_say("Do not disturb"), picture!("icons", "silent"), "notices"),
        Thing::Wifi => (to_say("Wi-Fi"), picture!("icons", "network"), "network"),
        Thing::Bluetooth => (to_say("Bluetooth"), picture!("icons", "bluetooth"), "bluetooth"),
        Thing::Airplane => (to_say("Airplane mode"), picture!("icons", "network"), "network"),
        Thing::Night => (to_say("Night light"), picture!("icons", "lamp"), "display"),
        Thing::Awake => (to_say("Stay awake"), picture!("icons", "energy"), "power"),
        Thing::Sound => (to_say("Sound"), picture!("icons", "sound"), "sound"),
    }
}

/// What does it. If that is not possible here, the line says why, and leads to the settings.
pub fn entry(order: Order, known: &Known, settings: &Settings, words: &Words) -> Entry {
    let Order { thing, is_on } = order;
    let (name, picture, page) = of(thing);
    let (what, about) = match act(order, known, settings) {
        // Whoever asks for it again changes nothing.
        Ok((act, is_so)) => {
            (What::Act(Box::new(act)), if is_so { words.say("It is so already") } else { Default::default() })
        }
        Err(why) => (What::Page(page), words.say(why)),
    };
    let values = [("name", words.say(name))];
    let title = if is_on { words.fill("Turn on: {name}", &values) } else { words.fill("Turn off: {name}", &values) };
    Entry { what, sign: Sign::Picture(picture), title, about: about.to_string() }
}

/// What the daemon has to do for it, and whether it is so already.
fn act(Order { thing, is_on }: Order, known: &Known, settings: &Settings) -> Result<(Act, bool), &'static str> {
    let set = |name: &str, word: &str| Act::Set { name: name.into(), word: word.into() };
    let word = if is_on { "true" } else { "false" };
    let as_told = |stand: Stand, act: Act| stand.map(|is| (act, is == is_on));
    match thing {
        Thing::Dark => Ok((set(DARK.name, word), settings.get(&DARK) == is_on)),
        Thing::Awake => Ok((set(AWAKE.name, word), settings.get(&AWAKE) == is_on)),
        Thing::Quiet => {
            let is_chosen = settings.get(&QUIET);
            if !is_on && !is_chosen && known.is_quiet {
                return Err(to_say("Until its hour ends"));
            }
            Ok((set(QUIET.name, word), is_chosen == is_on))
        }
        Thing::Night => {
            let wanted = if is_on { Night::Always } else { Night::Never };
            Ok((set(NIGHT.name, if is_on { "always" } else { "never" }), settings.get(&NIGHT) == wanted))
        }
        Thing::Wifi => as_told(known.wifi, Act::Network(NetworkAct::Radio(is_on))),
        Thing::Bluetooth => as_told(known.bluetooth, Act::Bluetooth(BluetoothAct::Radio(is_on))),
        Thing::Airplane => as_told(known.airplane, Act::Airplane(Some(is_on))),
        Thing::Sound => {
            let output = known.output.as_ref();
            let (id, is_silent) =
                output.ok_or(to_say("The sound does not answer. It needs PipeWire or PulseAudio."))?;
            Ok((Act::Sound(SoundAct::Silent(Source::Output(id.clone()), !is_on)), *is_silent != is_on))
        }
    }
}

#[cfg(test)]
mod tests {
    use plumora_look::link::{Act, Bluetooth, NetworkAct, State};
    use plumora_look::settings::{NIGHT, Named, Settings};
    use plumora_look::words::{Language, Words};
    use plumora_search::order;

    use super::entry;
    use crate::entries::{Entry, What};
    use crate::known::Known;
    use crate::pages::called;

    fn of(text: &str, known: &Known, settings: &str) -> Entry {
        let words = Words::of(Language::from_locale("C"));
        entry(order(text).unwrap(), known, &Settings::read(settings), &words)
    }

    #[test]
    fn a_setting_is_turned_as_it_was_said() {
        let of = |text, settings| {
            let entry = of(text, &Known::default(), settings);
            let What::Act(act) = entry.what else { panic!("{text}") };
            let Act::Set { name, word } = *act else { panic!("{text}") };
            (entry.title, format!("{name} {word}"), entry.about.is_empty())
        };
        let dark = |is: &str, is_new| (format!("Turn {is}: Dark mode"), is_new);
        let (title, set, is_new) = of("เปิดโหมดมืด", "");
        assert_eq!(((title, is_new), set.as_str()), (dark("on", true), "look.dark true"));
        let (title, set, is_new) = of("light mode on", "");
        assert_eq!(((title, is_new), set.as_str()), (dark("off", false), "look.dark false"));
        let (_, set, is_new) = of("turn off night light", "[screens]\nnight = \"hours\"");
        assert_eq!((set.as_str(), is_new), ("screens.night never", true));
        for word in ["never", "always"] {
            assert!(NIGHT.typed(word).is_some());
        }
    }

    #[test]
    fn what_is_missing_gives_a_reason() {
        for text in ["turn off wifi", "ปิดบลูทูธ", "airplane mode on", "mute"] {
            let entry = of(text, &Known::default(), "");
            let What::Page(page) = entry.what else { panic!("{text}") };
            assert!(called(page).is_some() && !entry.about.is_empty(), "{text}");
        }
        let known = Known { is_quiet: true, ..Known::default() };
        assert_eq!(of("ปิดห้ามรบกวน", &known, "").what, What::Page("notices"));
        let mut known = Known { wifi: Ok(true), ..Known::default() };
        let wifi = of("turn off wifi", &known, "");
        assert_eq!(wifi.what, What::Act(Box::new(Act::Network(NetworkAct::Radio(false)))));
        known.hear(&State::Bluetooth(Bluetooth { is_there: true, is_on: Some(false), ..Bluetooth::default() }));
        assert_eq!(of("ปิดบลูทูธ", &known, "").about, "It is so already");
    }
}
