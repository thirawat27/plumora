//! The pages. Each one names what somebody can look for on it, and a test draws them all.

mod about;
mod access;
pub mod alarms;
mod bar;
mod bluetooth;
mod busy;
mod cleaning;
mod colors;
mod display;
mod entries;
mod fingers;
mod folders;
pub mod hands;
mod hotspot;
mod invite;
pub mod keyboard;
pub mod language;
mod mouse;
pub mod moving;
pub mod network;
mod notices;
mod pens;
mod people;
pub mod personalize;
pub mod phones;
mod places;
mod power;
mod printers;
mod privacy;
mod problems;
mod programs;
pub mod rights;
mod scan;
mod servers;
mod sets;
mod shares;
mod shortcuts;
mod shots;
mod sound;
mod startup;
mod storage;
mod swipes;
pub mod thunder;
mod time;
mod tokens;
mod usage;
mod veiled;
pub mod why;
mod windows;

use alovira::Ui;
use plumora_look::words::to_say;
use plumora_look::{Picture, picture};

use crate::here::Here;

pub struct Page {
    /// For the command.
    pub name: &'static str,
    pub title: &'static str,
    pub group: &'static str,
    pub icon: Picture,
    /// The names of its rows, and other words for them.
    pub finds: &'static [&'static str],
    pub draw: fn(&mut Ui, &mut Here),
}

const PERSONAL: &str = to_say("Personal");
const DEVICES: &str = to_say("Devices");
const SYSTEM: &str = to_say("System");

/// Those of a group come one after the other.
pub static PAGES: [Page; 23] = [
    Page {
        name: "personalize",
        title: to_say("Personalize"),
        group: PERSONAL,
        icon: picture!("icons", "palette"),
        finds: personalize::FINDS,
        draw: personalize::draw,
    },
    Page {
        name: "bar",
        title: to_say("Bar"),
        group: PERSONAL,
        icon: picture!("icons", "bar"),
        finds: bar::FINDS,
        draw: bar::draw,
    },
    Page {
        name: "windows",
        title: to_say("Windows"),
        group: PERSONAL,
        icon: picture!("icons", "windows-arranged"),
        finds: windows::FINDS,
        draw: windows::draw,
    },
    Page {
        name: "access",
        title: to_say("Easier to use"),
        group: PERSONAL,
        icon: picture!("icons", "accessibility"),
        finds: access::FINDS,
        draw: access::draw,
    },
    Page {
        name: "display",
        title: to_say("Display"),
        group: DEVICES,
        icon: picture!("icons", "display"),
        finds: display::FINDS,
        draw: display::draw,
    },
    Page {
        name: "sound",
        title: to_say("Sound"),
        group: DEVICES,
        icon: picture!("icons", "sound"),
        finds: sound::FINDS,
        draw: sound::draw,
    },
    Page {
        name: "mouse",
        title: to_say("Mouse and touchpad"),
        group: DEVICES,
        icon: picture!("icons", "mouse"),
        finds: mouse::FINDS,
        draw: mouse::draw,
    },
    Page {
        name: "keyboard",
        title: to_say("Keyboard"),
        group: DEVICES,
        icon: picture!("icons", "keyboard"),
        finds: keyboard::FINDS,
        draw: keyboard::draw,
    },
    Page {
        name: "shortcuts",
        title: to_say("Shortcuts"),
        group: DEVICES,
        icon: picture!("icons", "shortcuts"),
        finds: shortcuts::FINDS,
        draw: shortcuts::draw,
    },
    Page {
        name: "network",
        title: to_say("Network"),
        group: DEVICES,
        icon: picture!("icons", "network"),
        finds: network::FINDS,
        draw: network::draw,
    },
    Page {
        name: "bluetooth",
        title: to_say("Bluetooth"),
        group: DEVICES,
        icon: picture!("icons", "bluetooth"),
        finds: bluetooth::FINDS,
        draw: bluetooth::draw,
    },
    Page {
        name: "printers",
        title: to_say("Printers"),
        group: DEVICES,
        icon: picture!("icons", "printer"),
        finds: printers::FINDS,
        draw: printers::draw,
    },
    Page {
        name: "power",
        title: to_say("Power"),
        group: DEVICES,
        icon: picture!("icons", "energy"),
        finds: power::FINDS,
        draw: power::draw,
    },
    Page {
        name: "programs",
        title: to_say("Usual programs"),
        group: SYSTEM,
        icon: picture!("icons", "program"),
        finds: programs::FINDS,
        draw: programs::draw,
    },
    Page {
        name: "startup",
        title: to_say("Programs at the login"),
        group: SYSTEM,
        icon: picture!("icons", "startup"),
        finds: startup::FINDS,
        draw: startup::draw,
    },
    Page {
        name: "notices",
        title: to_say("Notifications"),
        group: SYSTEM,
        icon: picture!("icons", "message"),
        finds: notices::FINDS,
        draw: notices::draw,
    },
    Page {
        name: "people",
        title: to_say("People"),
        group: SYSTEM,
        icon: picture!("icons", "users"),
        finds: people::FINDS,
        draw: people::draw,
    },
    Page {
        name: "privacy",
        title: to_say("Privacy and security"),
        group: SYSTEM,
        icon: picture!("icons", "security"),
        finds: privacy::FINDS,
        draw: privacy::draw,
    },
    Page {
        name: "time",
        title: to_say("Date and time"),
        group: SYSTEM,
        icon: picture!("icons", "clock"),
        finds: time::FINDS,
        draw: time::draw,
    },
    Page {
        name: "language",
        title: to_say("Language and region"),
        group: SYSTEM,
        icon: picture!("icons", "language"),
        finds: language::FINDS,
        draw: language::draw,
    },
    Page {
        name: "storage",
        title: to_say("Storage"),
        group: SYSTEM,
        icon: picture!("icons", "disk"),
        finds: storage::FINDS,
        draw: storage::draw,
    },
    Page {
        name: "problems",
        title: to_say("Problems"),
        group: SYSTEM,
        icon: picture!("icons", "warning"),
        finds: problems::FINDS,
        draw: problems::draw,
    },
    Page {
        name: "about",
        title: to_say("About"),
        group: SYSTEM,
        icon: picture!("icons", "computer"),
        finds: about::FINDS,
        draw: about::draw,
    },
];

pub fn called(name: &str) -> Option<usize> {
    PAGES.iter().position(|page| page.name == name)
}

pub fn names() -> String {
    PAGES.iter().map(|page| page.name).collect::<Vec<_>>().join(", ")
}

#[cfg(test)]
mod tests {
    use alovira::context::Viewport;
    use alovira::text::TextEngine;
    use alovira::{Context, Ui, vec2};
    use plumora_look::Desktop;
    use plumora_look::link::{
        Battery, BlueDevice, Bluetooth, Crash, Device, Ended, Flow, Guard, Hotspot, Kind, Level, Light, Net, NetId,
        Network, NoticeStand, Plan, Power, Question, Radio, Sender, Sound, Stand,
    };
    use plumora_look::words::{Language, Words};

    use super::PAGES;
    use crate::here::{Computer, Here};

    fn crash() -> Crash {
        let (name, file) = ("Mail".to_string(), "/usr/bin/mail".to_string());
        let how = Ended::Signal(11);
        let program = String::new();
        Crash {
            number: 1,
            program,
            name,
            file,
            process: 7,
            how,
            time: 0,
            long: 9,
            times: 2,
            is_part: false,
            record: None,
        }
    }

    fn full() -> Computer {
        let level = Level { loud: 70, is_silent: false };
        let device = Device { id: "one".into(), name: "Headphones".into(), level, is_chosen: true };
        let id = NetId { name: b"home".to_vec(), guard: Guard::Password };
        let net = Net { id: id.clone(), name: "home".into(), step: 2, stand: Stand::Off, is_known: false };
        let radio = Some(Radio { is_on: true, is_allowed: true });
        let hotspot = Some(Hotspot { name: Some("Mine".into()), stand: Stand::On });
        let battery = Battery { level: 60, flow: Flow::Drains, minutes: Some(95), is_ups: false };
        let (address, name) = ("00:11".to_string(), "Headphones".to_string());
        let blue =
            BlueDevice { id: address.clone(), name, kind: Kind::Headset, is_known: false, is_on: false, level: None };
        Computer {
            bluetooth: Some(Bluetooth {
                is_there: true,
                is_on: Some(true),
                devices: vec![blue],
                begins: Some(address),
                asks: Some(Question::Tell),
                ..Bluetooth::default()
            }),
            network: Some(Network { is_there: true, radio, nets: vec![net], hotspot, ..Network::default() }),
            sound: Some(Sound { outputs: vec![device.clone()], inputs: vec![device], ..Sound::default() }),
            power: Some(Power {
                battery: Some(battery),
                plan: Some(Plan::Fast),
                plans: vec![Plan::Saver, Plan::Fast],
                keys: Some(Light { now: 1, most: 2 }),
                ..Power::default()
            }),
            screen: Some(Light { now: 50, most: 100 }),
            asked: Some((id, "secret".into())),
            notices: Some(NoticeStand {
                senders: vec![Sender { program: "org.a.Mail".into(), name: "Mail".into() }],
                ..NoticeStand::default()
            }),
            place: Some("home".into()),
            hotspot: Some(["Mine".into(), "secret".into()]),
            veiled: Some(["Mine".into(), "secret".into()]),
            crashes: vec![crash()],
            opened_crash: Some(1),
            ..Computer::default()
        }
    }

    #[test]
    fn every_page_draws_with_and_without_a_daemon() {
        let mut desktop = Desktop::new(&[]);
        for locale in ["en_US.UTF-8", "ar_EG.UTF-8"] {
            desktop.words = Words::of(Language::from_locale(locale));
            for mut computer in [Computer::default(), full()] {
                for page in &PAGES {
                    let mut ctx = Context::new(TextEngine::from_fonts([]));
                    let is_mirrored = desktop.words.is_from_right();
                    let mut is_drawn = false;
                    for number in 0..3 {
                        ctx.run(Viewport::new(vec2(600.0, 500.0), 1.0), f64::from(number), [], |ctx| {
                            Ui::root(ctx, |ui| {
                                let (desktop, computer) = (&mut desktop, &mut computer);
                                let mut here = Here { desktop, computer, mark: None, is_mirrored, is_first: true };
                                (page.draw)(ui, &mut here);
                                is_drawn = ui.cursor().y > 20.0;
                            });
                        });
                    }
                    assert!(is_drawn, "{} is empty", page.name);
                }
            }
        }
    }
}
