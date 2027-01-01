//! The first time that somebody is here: a few questions one after the other, and none that needs an answer. Everything is
//! as in the settings, and counts at once.

use alovira::{Button, Motion, TextStyle, Ui, Weight, rect, vec2};
use plumora_look::link::{Act, Leave, State, Topic};
use plumora_look::settings::{KEYS, LANGUAGE, PANEL};
use plumora_look::surface::OwnWindow;
use plumora_look::words::to_say;
use plumora_look::{Desktop, Program, layout, rolls};

use crate::here::{Computer, Here};
use crate::keys::{PLACES, SYSTEM, WINDOWS, keys_of, shown};
use crate::pages::{hands, keyboard, language, network, personalize};
use crate::rows::{BETWEEN, card, fact, press};

/// The name of its .desktop file.
const NAME: &str = "plumora-settings";
const AROUND: f32 = 32.0;
/// From the top to what somebody chooses, and the line with the buttons.
const TOP: f32 = 128.0;
const FOOT: f32 = 68.0;
const DOT: f32 = 7.0;
const BUTTON: f32 = 128.0;

struct Step {
    title: &'static str,
    note: &'static str,
    draw: fn(&mut Ui, &mut Here),
}

const STEPS: [Step; 6] = [
    Step {
        title: to_say("Welcome"),
        note: to_say("Choose your language. You can change everything here later in the settings."),
        draw: language::draw,
    },
    Step {
        title: to_say("Your keyboard"),
        note: to_say("Add the languages in which you write."),
        draw: |ui, here| card(ui, here, keyboard::layouts),
    },
    Step {
        title: to_say("Your network"),
        note: to_say("How this computer gets to the internet."),
        draw: network::draw,
    },
    Step {
        title: to_say("Your look"),
        note: to_say("Everything follows at once."),
        draw: |ui, here| {
            personalize::modes(ui, here);
            ui.space(BETWEEN - ui.spacing);
            card(ui, here, |ui, here| {
                personalize::accents(ui, here);
                personalize::wallpaper(ui, here);
            });
        },
    },
    Step {
        title: to_say("What you know already"),
        note: to_say("The bars and the keys can be as on a computer that you know."),
        draw: hands::choices,
    },
    Step { title: to_say("That is all"), note: to_say("A few things that are good to know."), draw: end },
];

/// What the keys do that somebody needs first.
const USEFUL: [(&str, &str); 5] = [
    ("launcher", to_say("Opens the start menu. Type to find anything")),
    ("ask overview", to_say("Shows all windows and workspaces")),
    ("layout next", to_say("Goes to the next language of the keyboard")),
    ("run plumora lock", to_say("Locks the screens")),
    (PANEL, to_say("Opens the control panel: sound, network, light")),
];

fn end(ui: &mut Ui, here: &mut Here) {
    card(ui, here, |ui, here| {
        let lines = here.desktop.settings.get(&KEYS);
        for (does, text) in USEFUL {
            let Some(keys) = SYSTEM.iter().chain(WINDOWS).chain(PLACES).find(|one| one.does == does) else { continue };
            // Somebody may have taken them away.
            if let Some(keys) = keys_of(&lines, keys) {
                let text = here.say(text);
                fact(ui, here, &text, &shown(keys));
            }
        }
    });
    if here.desktop.settings.get(&LANGUAGE) != here.computer.language_before.clone().unwrap_or_default() {
        let text = here.say("Your language counts from the next login on.");
        here.note(ui, &text);
        let name = here.say("Log out now");
        if press(ui, here, &name) {
            here.act(Act::Leave(Some(Leave::LogOut)));
        }
    }
}

pub struct Welcome {
    step: usize,
    computer: Computer,
    ends: bool,
}

impl Welcome {
    pub fn new() -> Self {
        Self { step: 0, computer: Computer::default(), ends: false }
    }
}

impl Program for Welcome {
    fn window(&self, desktop: &Desktop) -> Option<OwnWindow> {
        let title = desktop.words.say("Welcome").to_string();
        Some(OwnWindow { program: NAME, title, size: (720, 580), least: (560, 420) })
    }

    fn topics(&self) -> &[Topic] {
        &[Topic::Network]
    }

    fn hear(&mut self, state: State, _: &mut Desktop) {
        self.computer.hear(state);
    }

    fn rests(&self, _: &Desktop) -> Option<std::time::Instant> {
        self.ends.then(std::time::Instant::now)
    }

    fn draw_window(&mut self, ui: &mut Ui, desktop: &mut Desktop) {
        if self.computer.language_before.is_none() {
            self.computer.language_before = Some(desktop.settings.get(&LANGUAGE));
        }
        let whole = ui.area();
        let is_mirrored = desktop.words.is_from_right();
        let step = &STEPS[self.step];
        let mut here = Here { desktop, computer: &mut self.computer, mark: None, is_mirrored, is_first: true };
        let wide = whole.width() - 2.0 * AROUND;
        let part = |top: f32, high: f32| rect(whole.min.x + AROUND, whole.min.y + top, wide, high);
        let name = ui.name("title");
        ui.at(name, part(42.0, TOP - 42.0), |ui| {
            let style = TextStyle::new(28.0).weight(Weight::Bold).max_lines(1);
            line(ui, &here.say(step.title), &style, is_mirrored);
            line(ui, &here.say(step.note), &TextStyle::new(14.5), is_mirrored);
        });
        let name = ui.name(("step", self.step));
        let (area, scroll) = rolls(part(TOP, whole.height() - TOP - FOOT), 0.75 * AROUND);
        ui.at(name, area, |ui| {
            scroll.show(ui, |ui| {
                (step.draw)(ui, &mut here);
                ui.space(8.0);
            });
        });
        let name = ui.name("foot");
        ui.at(name, part(whole.height() - FOOT, FOOT), |ui| self.foot(ui, is_mirrored, desktop));
    }
}

fn line(ui: &mut Ui, text: &str, style: &TextStyle, is_mirrored: bool) {
    let wide = ui.available_width();
    let text = layout(ui, text, style, Some(wide));
    let place = ui.allocate(vec2(wide, text.size.y));
    let left = if is_mirrored { place.max.x - text.size.x } else { place.min.x };
    let ink = ui.surface.text();
    ui.painter().text(vec2(left, place.min.y), &text, ink);
}

impl Welcome {
    /// Where somebody is, and the ways on, back and out.
    fn foot(&mut self, ui: &mut Ui, is_mirrored: bool, desktop: &Desktop) {
        let place = ui.allocate(vec2(ui.available_width(), 40.0));
        for number in 0..STEPS.len() {
            let id = ui.name(("dot", number));
            let is_here = ui.ctx.animate(id, f32::from(u8::from(number == self.step)), Motion::SMOOTH);
            let count = STEPS.len() as f32;
            let at = if is_mirrored { count - 1.0 - number as f32 } else { number as f32 };
            let left = place.center().x + (at - 0.5 * count) * 2.0 * DOT + 0.5 * DOT;
            let dot = rect(left, place.center().y - 0.5 * DOT, DOT, DOT);
            let (quiet, accent) = (ui.surface.separator(), ui.ctx.theme.accent);
            ui.painter().fill(dot, 0.5 * DOT, quiet);
            ui.painter().fill(dot, 0.5 * DOT, accent.fade(is_here));
        }
        let is_last = self.step + 1 == STEPS.len();
        let button = |at_left: bool| {
            let left = if at_left { place.min.x } else { place.max.x - BUTTON };
            rect(left, place.min.y, BUTTON, place.height())
        };
        let on = desktop.words.say(if is_last { "Begin" } else { "Next" }).to_string();
        let back = desktop.words.say(if self.step == 0 { "Skip all" } else { "Back" }).to_string();
        let name = ui.name("back");
        if ui.at(name, button(!is_mirrored), |ui| ui.add(Button::new(back.as_str()).width(BUTTON))).inner.clicked {
            if self.step == 0 {
                self.ends = true;
            } else {
                self.step -= 1;
            }
        }
        let name = ui.name("on");
        let shown = |ui: &mut Ui| ui.add(Button::new(on.as_str()).width(BUTTON).prominent());
        if ui.at(name, button(is_mirrored), shown).inner.clicked {
            if is_last {
                self.ends = true;
            } else {
                self.step += 1;
            }
        }
    }
}
