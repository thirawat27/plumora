//! What the rows change.

use super::*;

/// The files that can be a wallpaper, for the window that asks for one.
const PICTURES: &str = "PNG, JPEG, WebP, GIF | *.png *.jpg *.jpeg *.webp *.gif *.PNG *.JPG *.JPEG";

/// How long the hand rests before the others hear of a change, and before a screen changes.
const REST: Duration = Duration::from_millis(250);
const LONG_REST: Duration = Duration::from_millis(700);

/// The most minutes on the slider for what happens when nobody is there, and the place on it from
/// which on that is never.
const LONGEST: f32 = 240.0;
const NEVER: f32 = 0.985;

impl Shell {
    /// First come those of the desktop, then all others of Debian, or those that this computer has.
    fn choose_language(&mut self, index: usize) {
        let ours = self.own_languages();
        let locale = match ours.get(index) {
            Some(index) => LANGUAGES[*index].0.to_string(),
            None => {
                let Some((locale, ..)) = self.settings.languages.get(index - ours.len()) else { return };
                if self.whole {
                    return run(&["undora", "language", "use", locale]);
                }
                locale.clone()
            }
        };
        self.worker.ask(
            "language",
            move || Language::from_locale(&locale),
            |shell, language| {
                shell.language = language;
                shell.follow_calendar();
                shell.tell_window_menu();
                shell.read_apps();
                remember_language(shell.language.locale());
                // Chinese, Japanese and Korean need more than a keyboard.
                run(&["undora", "input", shell.language.code()]);
            },
        );
    }

    /// Does what a row is for, with the place of what was chosen.
    pub(in crate::shell) fn act(&mut self, act: Act, index: usize) {
        if act == Act::Buttons {
            return self.change_side(index == 0);
        }
        if self.choose(act, index)
            || self.act_on_keys(act, index)
            || self.act_on_startup(act, index)
            || self.act_on_bars(act, index)
        {
            return;
        }
        match act {
            Act::AiConnect => {
                let way = if self.settings.ai { "off" } else { "on" };
                self.ask_right(&["pkexec", "undora", "as-admin", "ai", way]);
            }
            Act::CopyConnection => {
                let copy = || {
                    std::fs::read_to_string("/usr/share/undora/mcp.json").is_ok_and(|text| copy_text(&text))
                };
                self.worker.ask("connection", copy, |shell, done| shell.settings.copied = done);
            }
            Act::CopyReport => self.copy_report(),
            // Fewer rights need no password.
            Act::StopAi => run(&["undora", "ai", "stop"]),
            Act::AiLevel if index == 0 => run(&["undora", "ai", "stop"]),
            Act::AiLevel => {
                self.ask_right(&["pkexec", "undora", "as-admin", "ai", "level", ai::LEVELS[index]])
            }
            Act::Accent | Act::PointerColor | Act::Ground | Act::GroundEnd => {
                self.choose_offered_color(act, index)
            }
            // Of one screen: as on all, ours, or a picture.
            Act::Picture if self.paper_of().is_some() && index < 2 => {
                let screen = self.settings.paper_of.clone();
                self.style.pictures.set(&screen, (index == 1).then_some(Path::new("")));
                self.show_paper();
            }
            Act::Picture if self.paper_of().is_none() && index != 1 => {
                self.style.ground = (index == 2).then(|| self.style.ground.unwrap_or(GROUNDS[0]));
                self.choose_picture("", "");
            }
            Act::OnScreen => {
                let screen =
                    index.checked_sub(1).and_then(|index| self.screen_names().into_iter().nth(index));
                self.settings.paper_of = screen.unwrap_or_default();
            }
            Act::EveningPicture if index == 0 => {
                self.style.picture_evening = None;
                self.show_paper();
            }
            Act::EveningPicture => self.ask_for_file(
                Word::EveningPicture,
                "exec plumora setting picture-evening \"$file\"",
                &[PICTURES],
            ),
            Act::AddTheme => self.ask_for_file(
                Word::AddTheme,
                "exec plumora theme \"$file\"",
                &["tar, zip | *.tar *.tgz *.tbz2 *.txz *.tar.gz *.tar.xz *.tar.bz2 *.tar.zst *.zip"],
            ),
            Act::TakeLook => {
                self.ask_for_file(
                    Word::TakeLook,
                    "exec plumora look take \"$file\"",
                    &["plumora-look | *.plumora-look"],
                );
            }
            Act::SaveLook => self.ask_for_file(
                Word::SaveLook,
                "exec plumora look save \"$file\"",
                &["plumora-look | *.plumora-look", "--save", "--filename=my.plumora-look"],
            ),
            Act::Change => {
                self.style.change = CHANGES_OF_PICTURE[index].0;
                self.follow(Then::NextPicture);
            }
            Act::IconScreen => self.choose_icon_screen(index),
            Act::HostName => {
                // Its window would be behind this one.
                self.open = None;
                let words = "name=$(zenity --entry --title=\"$1\" --text=\"$1\" --entry-text=\"$2\") \
                             && exec hostnamectl set-hostname -- \"$name\"";
                run(&["sh", "-c", words, "sh", self.say(Word::ComputerName), &self.settings.host]);
            }
            Act::Picture => {
                // The name of a screen comes from the compositor, and goes on as a word of its own.
                let screen = self.paper_of().unwrap_or_default().to_string();
                let words = if screen.is_empty() {
                    "exec plumora wallpaper \"$file\""
                } else {
                    "exec plumora wallpaper \"$file\" \"$0\""
                };
                self.ask_for_file_as(&screen, Word::OwnPicture, words, &[PICTURES]);
            }
            Act::Font | Act::TitleFont | Act::DocumentFont | Act::CodeFont => self.choose_font(act, index),
            Act::IconTheme | Act::ProgramTheme | Act::PointerTheme => {
                if let Some(kind) = super::themes::kind_of(act) {
                    self.choose_theme(act, kind, index);
                }
            }
            Act::Language => self.choose_language(index),
            Act::FormPart(part) => self.set_form_part(part, index),
            Act::WeekStart => {
                self.style.week_start = WEEK_STARTS.get(index).copied();
                self.follow(Then::Calendar);
            }
            Act::YearCount => {
                self.style.since_christ = index == 1;
                self.follow(Then::Calendar);
            }
            Act::Lid | Act::PowerButton => {
                let (name, ways) = BUTTONS[usize::from(act == Act::PowerButton)];
                if let Some((way, _)) = ways.get(index) {
                    self.ask_right(&["pkexec", "undora", "as-admin", "button", name, way]);
                }
            }
            Act::AutoLogin => {
                let name = std::env::var("USER").unwrap_or_default();
                let on = ["pkexec", "undora", "as-admin", "auto-login", "on", &name];
                self.ask_right(if self.settings.auto_login {
                    &["pkexec", "undora", "as-admin", "auto-login", "off"]
                } else {
                    &on
                });
            }
            Act::Reset => {
                // Its window would be behind this one.
                self.open = None;
                let words = "zenity --question --width=330 --icon=undora-settings --title=\"$1\" --text=\"$2\" \
                             --ok-label=\"$1\" --cancel-label=\"$3\" && exec plumora usual";
                let texts = [Word::Reset, Word::ResetNote, Word::Close].map(|word| self.say(word));
                run(&["sh", "-c", words, "sh", texts[0], texts[1], texts[2]]);
            }
            Act::UseScreen => self.change_screen(|screen| screen.on = !screen.on),
            Act::Mode => self.change_screen(|screen| screen.mode = screen.modes.get(index).copied()),
            Act::NewOnesGoTo => self.choose_target(index),
            Act::ColorProfile => self.choose_profile(index.checked_sub(1)),
            Act::Turn => self.change_screen(|screen| screen.turn = index),
            Act::Order => self.move_screen(index),
            Act::Mirror => self.mirror(),
            Act::TouchScreen | Act::PenScreen => self.choose_screen(act, index),
            Act::Key(key) => {
                let app = index.checked_sub(1).and_then(|index| self.nameable_apps().nth(index));
                let id = app.map(|app| app.id.clone()).unwrap_or_default();
                self.change_hands(|hands| hands.keys[key] = id);
            }
            Act::Layout => {
                let Some((code, _)) = system::known_layouts().into_iter().nth(index) else { return };
                self.change_hands(|hands| toggle_layout(&mut hands.layouts, &code));
            }
            Act::Power => {
                let there = Power::ALL.iter().filter(|(power, ..)| self.settings.powers.contains(power));
                if let Some((power, ..)) = there.collect::<Vec<_>>().get(index) {
                    self.set_power(*power);
                }
            }
            Act::IdleSource => self.settings.idle_battery = index == 1,
            Act::Critical => {
                if let Some(place) = self.critical_ways().get(index).copied() {
                    self.set_critical(place);
                }
            }
            Act::Opener(kind) => self.choose_opener(kind, index),
            Act::PluggedIn(sort) => self.choose_plugged(sort, index),
            Act::Phones => self.connect_phones(self.settings.phones != Some(true)),
            Act::Remote => self.turn_afar(),
            Act::NewRemotePassword => self.open_door(true),
            Act::AutoTime => {
                let on = !self.settings.auto_time;
                self.ask_right(&["timedatectl", "set-ntp", if on { "true" } else { "false" }]);
            }
            Act::Zone => {
                if let Some(zone) = system::zones().into_iter().nth(index) {
                    self.ask_right(&["timedatectl", "set-timezone", &zone]);
                }
            }
            Act::Guest => {
                let way = if self.settings.guest { "off" } else { "on" };
                self.ask_right(&["pkexec", "undora", "as-admin", "guest", way]);
            }
            Act::Firewall => {
                let way = if self.settings.firewall { "off" } else { "on" };
                self.ask_right(&["pkexec", "undora", "as-admin", "firewall", way]);
            }
            Act::Recent => self.toggle_recent(),
            Act::Board => self.toggle_board(),
            Act::Corner(_) | Act::Gesture(_) | Act::TouchEdge(_) => self.take_reaction(act, index),
            Act::SenderPart(part) => self.change_sender(part),
            Act::LockNote => {
                // Its window would be behind this one.
                self.open = None;
                let words = "note=$(zenity --entry --width=420 --title=\"$1\" --text=\"$1\" --entry-text=\"$2\") \
                             && exec plumora setting lock-note \"$note\"";
                run(&["sh", "-c", words, "sh", self.say(Word::LockNote), &self.style.lock_note]);
            }
            Act::SaverFolder => {
                self.open = None;
                let title = format!("--title={}", self.say(Word::SaverFolder));
                let words = "folder=$(zenity --file-selection --directory \"$@\") \
                             && exec plumora setting lock-folder \"$folder\"";
                run(&["sh", "-c", words, "sh", &title]);
            }
            // The others are slid.
            _ => self.choose_sound(act, index),
        }
    }

    /// One of the offered colors, or the way to a color of their own.
    fn choose_offered_color(&mut self, act: Act, index: usize) {
        let (offered, now) = match act {
            Act::Accent => (&ACCENTS, &mut self.style.accent),
            Act::Ground => (&GROUNDS, self.style.ground.get_or_insert(GROUNDS[0])),
            Act::GroundEnd => (&GROUNDS, &mut self.style.ground_end),
            _ => (&POINTERS, &mut self.style.pointer),
        };
        match offered.get(index) {
            Some(color) => {
                *now = *color;
                self.style.accent_of_picture &= act != Act::Accent;
                self.later(act);
            }
            None => {
                self.settings.color = Color::hex(*now).to_hsv();
                self.settings.color_name = write_color(*now);
                self.settings.list = Some(act);
            }
        }
    }

    /// Puts the screen one place further to the front or to the back.
    fn move_screen(&mut self, index: usize) {
        let last = self.settings.screens.iter().filter(|screen| screen.on).count().saturating_sub(1);
        let now = self.settings.screen;
        let next = if index == 0 { now.saturating_sub(1) } else { (now + 1).min(last) };
        if next != now && now <= last {
            let before = self.settings.screens.clone();
            self.settings.screens.swap(now, next);
            self.settings.screen = next;
            self.show_new_screens(before);
        }
    }

    /// The program that opens a kind of files.
    fn choose_opener(&mut self, kind: usize, index: usize) {
        let Some(doers) = self.settings.openers.get_mut(kind) else { return };
        let Some(id) = doers.all.get(index).cloned() else { return };
        doers.now = Some(id.clone());
        // It writes a list for every type of file. Another choice in the meantime counts more.
        let lane = format!("opener {}", KINDS[kind].name);
        self.worker.ask(
            &lane,
            move || set_doer(kind, &id),
            move |shell, doers| {
                if let Some(known) = shell.settings.openers.get_mut(kind) {
                    *known = doers;
                }
            },
        );
    }

    /// What happens when something of this sort is plugged in.
    fn choose_plugged(&mut self, sort: usize, index: usize) {
        let way = match index {
            0 => Plugged::Ask,
            1 => Plugged::Open,
            2 => Plugged::Nothing,
            _ => match self.apps.get(index - 3) {
                Some(app) => Plugged::Program(app.id.clone()),
                None => return,
            },
        };
        self.settings.plugged_in[sort] = way;
        drives::keep_choices(&self.settings.plugged_in);
    }

    /// Whether programs remember the files that were open. Without that, those of before are forgotten too.
    fn toggle_recent(&mut self) {
        self.settings.recent = !self.settings.recent;
        let value = if self.settings.recent { "true" } else { "false" };
        run(&["gsettings", "set", PRIVACY, "remember-recent-files", value]);
        if !self.settings.recent {
            self.forget_files(None);
        }
    }

    /// The first one stands for the first screen, whichever that is.
    fn choose_icon_screen(&mut self, index: usize) {
        let name = index.checked_sub(1).and_then(|index| self.desk.screens.get(index));
        self.style.icon_screen = name.cloned().unwrap_or_default();
        self.style.keep();
    }

    /// The least and the most that a slider gives.
    pub(super) fn span(&self, act: Act) -> (f32, f32) {
        match act {
            Act::Scale => {
                let screen = self.settings.screens.get(self.settings.screen);
                (75.0, screen.map_or(100, most_scale) as f32)
            }
            _ => slider_of(act).unwrap_or((0.0, 1.0)),
        }
    }

    pub(super) fn slide(&mut self, act: Act, place: f32) {
        let (least, most) = self.span(act);
        let value = (least + place * (most - least)).round() as u32;
        let own = &mut self.settings;
        match act {
            Act::OfBar(_) => self.slide_bar(place),
            // A black screen would hide the way back.
            Act::Brightness => self.set_brightness(place.max(DARKEST)),
            Act::KeyLight => self.set_key_light(place),
            Act::Speed => {
                own.hands.speed = place * 2.0 - 1.0;
                self.later(act);
            }
            Act::PadSpeed => {
                own.hands.pad_speed = place * 2.0 - 1.0;
                self.later(act);
            }
            Act::Scale => {
                // In steps, in which most sizes stay whole.
                let value = (value + 2) / 5 * 5;
                if own.scale.replace(value) != Some(value) {
                    self.later(act);
                }
            }
            Act::StartsLater(index) => self.start_later(index, place),
            Act::Idle(index) => {
                let value = idle_minutes(place);
                if std::mem::replace(&mut own.idle[usize::from(own.idle_battery)][index], value) != value {
                    self.later(act);
                }
            }
            // In steps of a hundred. To the right it becomes warmer, which are fewer kelvin.
            Act::Warmth => self.slide_to(act, 5500 - (place * 30.0).round() as u32 * 100),
            // In quarters of an hour.
            Act::QuietFrom | Act::QuietTo => self.slide_to(act, ((value + 7) / 15 * 15).min(1425)),
            _ => self.slide_to(act, value),
        }
    }

    pub(in crate::shell) fn change_hands(&mut self, change: impl FnOnce(&mut Hands)) {
        change(&mut self.settings.hands);
        self.later(Act::Left);
    }

    /// A slider says something new many times in a second. The others hear it when the hand rests.
    pub(in crate::shell) fn later(&mut self, act: Act) {
        if !self.settings.waiting.contains(&act) {
            self.settings.waiting.push(act);
        }
        // A screen that changes takes the slider away from below the pointer.
        self.settings_due = Some(Instant::now() + if act == Act::Scale { LONG_REST } else { REST });
    }

    /// Hands over what was changed, once the hand rests or the window is closed.
    pub(in crate::shell) fn settle(&mut self, now: bool) -> Option<Duration> {
        let due = self.settings_due?;
        if !now && due > Instant::now() {
            return Some(due - Instant::now());
        }
        self.settings_due = None;
        let (mut hands, mut windows) = (false, false);
        for act in std::mem::take(&mut self.settings.waiting) {
            match act {
                Act::TextSize => {
                    self.letters = self.settings.text_size;
                    let factor = format!("{:.2}", self.settings.text_size as f32 / 100.0);
                    run(&["gsettings", "set", INTERFACE, "text-scaling-factor", &factor]);
                }
                Act::MessageTime => {
                    keep("message-time", &format!("{}\n", self.settings.message_time));
                    self.popups.read_settings();
                    crate::notices::tell_mako();
                }
                Act::Idle(_) => system::set_idle(self.settings.idle, self.is_on_battery()),
                Act::Scale => {
                    if let Some(scale) = self.settings.scale.take() {
                        self.change_screen(|screen| screen.scale = scale);
                    }
                }
                Act::Animations => windows = true,
                Act::StartsLater(index) => self.write_startup(index),
                Act::AllKeysBack => {
                    self.hand_over_shortcuts();
                    hands = true;
                }
                act => match about_of(act).map(|about| about.then) {
                    Some(Then::Hands) => hands = true,
                    Some(Then::Windows) => windows = true,
                    Some(then) => {
                        self.follow(then);
                        windows |= matches!(then, Then::Accent | Then::Themes | Then::Programs);
                    }
                    None => {}
                },
            }
        }
        if hands {
            let hands = self.settings.hands.clone();
            hands.set();
            self.follow_hands(&hands);
        }
        if windows {
            self.style.keep();
            self.style.tell_windows(self.dark);
        }
        None
    }

    /// Keeps what was changed about the wallpaper, and draws it again.
    pub(super) fn show_paper(&mut self) {
        self.follow(Then::Paper);
    }

    /// Lets the person choose a file, and then does something with it, in the words of a shell.
    fn ask_for_file(&mut self, title: Word, then: &str, options: &[&str]) {
        self.ask_for_file_as("sh", title, then, options);
    }

    fn ask_for_file_as(&mut self, name: &str, title: Word, then: &str, options: &[&str]) {
        // Its window would be behind this one.
        self.open = None;
        let words = format!("file=$(zenity --file-selection \"$@\") && {then}");
        let title = format!("--title={}", self.say(title));
        let filter = format!("--file-filter={}", options[0]);
        run(&[&["sh", "-c", &words, name, &title, &filter], &options[1..]].concat());
    }

    /// Something for which the system asks who one is. The question would be behind this window.
    fn ask_right(&mut self, words: &[&str]) {
        self.open = None;
        run(words);
    }

    fn connect_phones(&mut self, on: bool) {
        if self.settings.phones.is_none() {
            return;
        }
        self.settings.phones = Some(on);
        keep("phones", if on { "on\n" } else { "off\n" });
        run(if on { &["kdeconnectd"] } else { &["pkill", "-x", "kdeconnectd"] });
    }
}

/// Adds a keyboard or takes it away. One always stays, and the compositor knows at most four.
fn toggle_layout(layouts: &mut Vec<String>, code: &str) {
    match layouts.iter().position(|layout| layout.split('(').next() == Some(code)) {
        Some(_) if layouts.len() == 1 => {}
        Some(place) => _ = layouts.remove(place),
        None if layouts.len() < 4 => layouts.push(code.to_string()),
        None => {}
    }
}

/// Few minutes need more room on the slider than many. At its end it never happens.
fn idle_minutes(place: f32) -> u32 {
    if place > NEVER { 0 } else { ((place / NEVER).powi(2) * LONGEST).round().max(1.0) as u32 }
}

pub(super) fn idle_place(minutes: u32) -> f32 {
    if minutes == 0 { 1.0 } else { (minutes as f32 / LONGEST).sqrt().min(1.0) * NEVER }
}

/// Programs speak the new language after the next login.
fn remember_language(locale: &str) {
    keep("language", &format!("{locale}\n"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn programs_can_choose_what_the_slider_can() {
        let (least, most) = Shell::default().span(Act::TextSize);
        let setting =
            OTHERS.iter().map(|other| &other.setting).find(|it| it.about.act == Act::TextSize).unwrap();
        for size in [least, most] {
            assert!(setting.can_be(&size.to_string()), "{size}");
        }
    }

    #[test]
    fn a_slider_can_give_every_minute_again() {
        for minutes in (1..=240).chain([0]) {
            assert_eq!(idle_minutes(idle_place(minutes)), minutes);
        }
        assert_eq!(idle_minutes(0.0), 1);
    }

    #[test]
    fn one_keyboard_always_stays() {
        let mut layouts = vec!["us".to_string()];
        toggle_layout(&mut layouts, "us");
        assert_eq!(layouts, ["us"]);
        layouts.push("de(nodeadkeys)".to_string());
        toggle_layout(&mut layouts, "th");
        toggle_layout(&mut layouts, "de");
        assert_eq!(layouts, ["us", "th"]);
        for code in ["a", "b", "c"] {
            toggle_layout(&mut layouts, code);
        }
        assert_eq!(layouts, ["us", "th", "a", "b"]);
    }
}
