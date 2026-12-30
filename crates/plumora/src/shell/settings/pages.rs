//! What stands on each page.

use super::*;
use crate::setting::{Label, Place};

/// For each sort of `drives::Sort`.
pub(super) const PLUGGED_IN: [Word; 5] =
    [Word::UsbSticks, Word::MemoryCards, Word::Discs, Word::CamerasCome, Word::PlayersCome];

/// Puts rows that stand together on a page, with what there is to say about them.
pub(super) type Add<'a> = &'a mut dyn FnMut(Vec<Row>, Option<Word>);

/// Monday, Saturday and Sunday: somewhere in the world weeks start on them.
pub(super) const WEEK_STARTS: [usize; 3] = [0, 5, 6];

/// What the lid and the power button can do: in the words of `undora` and logind, and in ours.
pub(super) type Button = (&'static str, [(&'static str, Word); 3]);

pub(super) const BUTTONS: [Button; 2] = [
    ("lid", [("suspend", Word::Sleep), ("lock", Word::Lock), ("ignore", Word::Nothing)]),
    ("power", [("poweroff", Word::ShutDown), ("suspend", Word::Sleep), ("ignore", Word::Nothing)]),
];

/// After how many minutes the next picture can come.
pub(super) const CHANGES_OF_PICTURE: [(u32, &str); 5] =
    [(0, ""), (10, "10 min"), (60, "1 h"), (360, "6 h"), (1440, "24 h")];

pub(super) const PAPERS_FOLDER: &str = "/usr/share/backgrounds/plumora/more";

impl Shell {
    /// What most people come for, and after a click the rest: a long list of choices makes tired.
    pub(super) fn cards(&self) -> Vec<Card> {
        let (mut first, mut rest) = (Vec::new(), Vec::new());
        for card in self.all_cards() {
            let (extra, usual): (Vec<Row>, Vec<Row>) =
                card.rows.into_iter().partition(|row| self.is_extra(row));
            // What there is to say about all of them stands with the first ones.
            let note = if usual.is_empty() { None } else { card.note };
            let rest_note = if usual.is_empty() { card.note } else { None };
            if !usual.is_empty() {
                first.push(Card { rows: usual, note });
            }
            if !extra.is_empty() {
                rest.push(Card { rows: extra, note: rest_note });
            }
        }
        // A click for one or two rows is not worth it.
        if rest.iter().map(|card| card.rows.len()).sum::<usize>() < 3 {
            return self.all_cards();
        }
        if !rest.is_empty() {
            first.push(Card { rows: vec![Row::More], note: None });
            if self.shows_all() {
                first.append(&mut rest);
            }
        }
        first
    }

    pub(super) fn shows_all(&self) -> bool {
        if self.settings.list.is_some() { self.settings.has_parts } else { self.settings.is_open }
    }

    fn is_extra(&self, row: &Row) -> bool {
        let act = match row {
            Row::Switch(_, _, act) | Row::Pick(_, _, act) | Row::Slide(_, _, _, act) => *act,
            Row::List(_, _, act) | Row::Ask(_, _, act) => *act,
            Row::Fact(..) | Row::Keys(_) => return self.settings.page == Page::Windows,
            _ => return false,
        };
        let page = self.settings.page;
        match act {
            Act::FormPart(_) => true,
            act if Self::is_rare(act) => true,
            Act::Reset | Act::SaveLook | Act::TakeLook => page == Page::Look,
            Act::Turn => page == Page::Display,
            _ => about_of(act).is_some_and(|about| about.places.contains(&Place::More(page))),
        }
    }

    fn all_cards(&self) -> Vec<Card> {
        if let Some(act @ (Act::DateForm | Act::BarForm)) = self.settings.list {
            return self.form_cards(act);
        }
        if self.settings.list == Some(Act::TraySigns) {
            let signs = self.signs_to_choose().into_iter();
            let rows: Vec<Row> = signs.map(|(index, name, wanted)| Row::Sign(index, name, wanted)).collect();
            let note = if rows.is_empty() { Word::NoSigns } else { Word::TrayNote };
            return vec![Card { rows, note: Some(note) }];
        }
        if let Some(act) = self.settings.list.filter(|act| is_form(*act)) {
            return self.cards_of_keys(act);
        }
        if self.settings.list == Some(Act::Sender) {
            return self.sender_cards();
        }
        let mut cards = Vec::new();
        let mut card = |mut rows: Vec<Row>, note: Option<Word>| {
            let count = rows.len();
            rows.retain(|row| self.has_row(row));
            // Nothing is left to say about rows that are not there.
            if !rows.is_empty() || count == 0 {
                cards.push(Card { rows, note });
            }
        };
        match self.settings.page {
            Page::Look => self.look_page(&mut card),
            Page::Desk => self.desk_page(&mut card),
            Page::Bar => self.bar_page(&mut card),
            Page::BarParts => self.bar_parts_page(&mut card),
            Page::Keys => self.keys_page(&mut card),
            Page::Notifications => self.notifications_page(&mut card),
            Page::Windows => self.windows_page(&mut card),
            Page::Titles => self.titles_page(&mut card),
            Page::Spaces => self.spaces_page(&mut card),
            Page::Gestures => self.gestures_page(&mut card),
            Page::Accessibility => self.accessibility_page(&mut card),
            Page::Language => {}
            Page::Display => self.display_page(&mut card),
            Page::Sound => self.sound_cards(&mut card),
            Page::Mouse => self.mouse_page(&mut card),
            Page::Touchpad => self.touchpad_page(&mut card),
            Page::Pen => self.pen_page(&mut card),
            Page::Keyboard => self.keyboard_page(&mut card),
            Page::Connections => self.connections_page(&mut card),
            Page::Phones => self.phones_page(&mut card),
            Page::Remote => self.remote_page(&mut card),
            Page::Thunderbolt => self.thunder_page(&mut card),
            Page::Power => self.power_page(&mut card),
            Page::Apps => self.apps_page(&mut card),
            Page::Startup => self.startup_page(&mut card),
            Page::OpensWith => card(self.rows_of_doers(OF_THE_DESKTOP..KINDS.len()), None),
            Page::Storage => self.storage_page(&mut card),
            Page::Resources => self.resources_page(&mut card),
            Page::Time => self.time_page(&mut card),
            Page::Calendar => self.calendar_page(&mut card),
            Page::Account => self.account_page(&mut card),
            Page::Privacy => self.privacy_page(&mut card),
            Page::Ai => self.ai_page(&mut card),
            Page::Care => self.care_page(&mut card),
            Page::About => self.about_page(&mut card),
            // They draw themselves.
            Page::Extensions | Page::Things => {}
            Page::Lock => self.lock_page(&mut card),
        }
        cards
    }

    fn has_row(&self, row: &Row) -> bool {
        match row {
            Row::Switch(word, ..) | Row::Pick(word, ..) => self.is_there(*word),
            Row::Door(word) => self.is_there(*word),
            Row::Below(page) => self.has_page(*page),
            _ => true,
        }
    }

    fn look_page(&self, card: Add) {
        card(vec![Row::Looks], None);
        let mut rows = vec![Row::Colors(Word::Accent, ACCENTS, self.style.accent, Act::Accent)];
        rows.extend(self.row(Act::AccentOfPicture));
        rows.extend(self.font_row(Act::Font));
        card(rows, None);
        let mut rows: Vec<Row> =
            [Act::IconTheme, Act::ProgramTheme].into_iter().filter_map(|act| self.theme_row(act)).collect();
        rows.push(Row::Ask(Word::AddTheme, String::new(), Act::AddTheme));
        card(rows, Some(Word::AddThemeNote));
        card(self.rows([Act::Corners, Act::Solid, Act::Frosted]), Some(Word::FrostedNote));
        let fonts = [Act::TitleFont, Act::DocumentFont, Act::CodeFont];
        card(fonts.into_iter().filter_map(|act| self.font_row(act)).collect(), Some(Word::FontNote));
        let mut rows = self.rows([Act::Smoothing, Act::Hinting]);
        if style::SMOOTHINGS[self.style.smoothing].0 == "rgba" {
            rows.extend(self.row(Act::Subpixels));
        }
        card(rows, None);
        let mut rows = self.rows([Act::Animations]);
        if !self.still {
            rows.extend(self.rows([Act::Movement, Act::MovementSpeed]));
        }
        card(rows, None);
        card(self.rows([Act::DarkEvening]), Some(Word::EveningNote));
        let ask = |word: Word, act: Act| Row::Ask(word, String::new(), act);
        card(vec![ask(Word::SaveLook, Act::SaveLook), ask(Word::TakeLook, Act::TakeLook)], None);
        card(vec![ask(Word::Reset, Act::Reset)], Some(Word::ResetNote));
    }

    /// The screens that can have a wallpaper of their own, if there is more than one.
    pub(super) fn screen_names(&self) -> Vec<String> {
        let mut names: Vec<_> = self.outputs.iter().map(|output| output.name.clone()).collect();
        names.retain(|name| !name.is_empty());
        names.sort_unstable();
        if names.len() > 1 { names } else { Vec::new() }
    }

    /// The one whose wallpaper is chosen now, or nothing for all.
    pub(super) fn paper_of(&self) -> Option<&str> {
        let wanted = &self.settings.paper_of;
        self.screen_names().contains(wanted).then_some(wanted)
    }

    /// The ways in which a picture can fit. To go across all screens there have to be two.
    pub(super) fn fits(&self) -> Vec<&'static Label> {
        let is_there = |name: &str| name != "across" || self.screen_names().len() > 1;
        style::FITS.iter().filter(|(name, _)| is_there(name)).map(|(_, label)| label).collect()
    }

    /// The wallpaper of one screen.
    fn one_paper(&self, screen: &str) -> Vec<Row> {
        let now = match self.style.pictures.of(screen) {
            None => 0,
            Some(path) if path.as_os_str().is_empty() || path.starts_with(PAPERS_FOLDER) => 1,
            Some(_) => 2,
        };
        let pictures = self.words(&[Word::LikeOthers, Word::Ours, Word::OwnPicture], now);
        vec![Row::Pick(Word::Wallpaper, pictures, Act::Picture), Row::Papers]
    }

    /// Only where there is a choice.
    fn row_of_screens(&self) -> Option<Row> {
        let screens = &self.desk.screens;
        let now = screens.iter().position(|name| *name == self.style.icon_screen);
        let names = std::iter::once(self.name(Word::Automatic)).chain(screens.iter().cloned());
        let is_now = |index: usize| index == now.map_or(0, |now| now + 1);
        let names = names.enumerate().map(|(index, name)| (name, is_now(index))).collect();
        (screens.len() > 1).then_some(Row::Pick(Word::IconScreen, names, Act::IconScreen))
    }

    fn desk_page(&self, card: Add) {
        let style = &self.style;
        let now = match &style.picture {
            Some(picture) => usize::from(!picture.starts_with(PAPERS_FOLDER)),
            None => style.ground.map_or(0, |_| 2),
        };
        let screens = self.screen_names();
        let mut rows = Vec::new();
        if !screens.is_empty() {
            let own = self.paper_of();
            let all = std::iter::once((self.name(Word::AllScreens), own.is_none()));
            let each = screens.iter().map(|name| (name.clone(), own == Some(name)));
            rows.push(Row::Pick(Word::OnScreen, all.chain(each).collect(), Act::OnScreen));
        }
        if let Some(screen) = self.paper_of() {
            rows.extend(self.one_paper(screen));
        } else {
            let pictures = self.words(&[Word::Ours, Word::OwnPicture, Word::PlainColor], now);
            rows.extend([Row::Pick(Word::Wallpaper, pictures, Act::Picture), Row::Papers]);
        }
        if now == 1 || !style.pictures.is_empty() {
            let fit = self.name_of_label(&style::FITS[style.fit].1);
            rows.push(Row::List(self.name(Word::PictureFit), fit, Act::Fit));
        }
        // What does not fill the screen has a border.
        if now == 2 || (now == 1 && ["yes", "middle"].contains(&style::FITS[style.fit].0)) {
            let ground = style.ground.unwrap_or(GROUNDS[0]);
            rows.push(Row::Colors(Word::GroundColor, GROUNDS, ground, Act::Ground));
        }
        if now == 2 {
            rows.extend(self.row(Act::Gradient));
            if style.gradient > 0 {
                rows.push(Row::Colors(Word::SecondColor, GROUNDS, style.ground_end, Act::GroundEnd));
            }
        }
        rows.extend(self.row(Act::Dim));
        card(rows, None);
        if style.picture.is_some() {
            let times = CHANGES_OF_PICTURE.map(|(time, name)| {
                let name = if time == 0 { self.name(Word::Never) } else { name.to_string() };
                (name, time == style.change)
            });
            let mut rows = vec![Row::Pick(Word::ChangeAfter, times.to_vec(), Act::Change)];
            rows.extend(self.row(Act::Shuffle));
            card(rows, Some(Word::ChangeNote));
        }
        let evening = style.picture_evening.as_ref().and_then(|path| path.file_name());
        let name = evening.map_or(self.name(Word::OwnPicture), |name| name.to_string_lossy().into_owned());
        let pictures = vec![(self.name(Word::Off), evening.is_none()), (name, evening.is_some())];
        card(vec![Row::Pick(Word::EveningPicture, pictures, Act::EveningPicture)], Some(Word::EveningNote));
        let mut rows = self.rows([Act::Icons, Act::OldIcons]);
        if self.has_icons() {
            rows.extend(self.rows([Act::IconOrder, Act::IconsSorted]));
            rows.extend(self.row_of_screens());
        }
        card(rows, None);
        if self.has_icons() {
            let places =
                [Act::IconHome, Act::IconTrash, Act::IconDrives, Act::IconComputer, Act::IconNetwork];
            card(self.rows(places), Some(Word::OnDesk));
        }
        let mut rows = self.rows([Act::DeskClock]);
        if style.clock {
            rows.extend(self.row(Act::Outline));
        }
        card(rows, None);
    }

    fn bar_page(&self, card: Add) {
        card(vec![Row::BarPreview], None);
        let mut rows = self.rows([Act::BarPlace, Act::BarSize, Act::BarApps, Act::Solid]);
        rows.push(Row::Below(Page::BarParts));
        card(rows, None);
        card(self.rows([Act::BarHides]), Some(Word::BarHidesNote));
        let mut rows = self.rows([
            Act::BarNames,
            Act::BarHere,
            Act::MessageCounts,
            Act::BarPercent,
            Act::Seconds,
            Act::BarDate,
        ]);
        if self.style.bar_date {
            let form = Now::read().date(&self.style.bar_form, &self.language);
            rows.push(Row::List(self.name(Word::BarForm), form, Act::BarForm));
        }
        card(rows, None);
        let mut rows = self.rows([Act::Tray]);
        if self.style.tray {
            let count = self.signs_to_choose().len().to_string();
            rows.push(Row::List(self.name(Word::TraySigns), count, Act::TraySigns));
        }
        card(rows, Some(Word::TrayNote));
        let size = [Act::MenuWidth, Act::MenuHeight, Act::MenuColumns, Act::MenuIcons];
        card(self.rows(size), None);
        let parts = [Act::MenuOften, Act::MenuFavorites, Act::MenuGroups, Act::MenuPlaces, Act::MenuRecent];
        card(self.rows(parts), None);
    }

    fn notifications_page(&self, card: Add) {
        card(self.rows([Act::Quiet]), Some(Word::QuietNote));
        let mut rows = self.rows([Act::QuietTimed]);
        rows.extend(self.quiet_times());
        rows.extend(self.rows([Act::QuietShared, Act::QuietFull]));
        card(rows, None);
        card(self.rows([Act::MessageTime, Act::MessageCorner, Act::MessageCounts]), None);
        card(self.rows([Act::OldMessages]), None);
        card(self.senders(), Some(Word::SendersNote));
    }

    fn accessibility_page(&self, card: Add) {
        let is_there = crate::reader::is_installed();
        let note = if is_there { Word::ReaderNote } else { Word::ReaderMissing };
        card(self.rows([Act::ScreenReader]), Some(note));
        card(self.rows([Act::TextSize]), Some(Word::TextNote));
        card(self.rows([Act::PointerSize, Act::FindPointer, Act::Contrast, Act::Animations]), None);
        let hands = &self.settings.hands;
        // How something is done stands there only while it is done.
        let with = |switch: Act, on: bool, more: &[Act]| -> Vec<Row> {
            let more = if on { more } else { &[] };
            std::iter::once(&switch).chain(more).filter_map(|act| self.row(*act)).collect()
        };
        let more = [Act::MagnifierKind, Act::MagnifierSize, Act::MagnifierFocus];
        let mut rows = with(Act::Magnifier, hands.magnifier, &more);
        rows.push(Row::Keys(&sheet::CLOSER));
        card(rows, None);
        if self.can_type {
            card(vec![Row::Switch(Word::ScreenKeys, self.board.is_some(), Act::Board)], None);
        }
        card(self.rows([Act::Sticky, Act::StickyAsk]), Some(Word::StickyNote));
        let mut rows = with(Act::SlowKeys, hands.slow, &[Act::SlowTime]);
        rows.extend(with(Act::BounceKeys, hands.bounce, &[Act::BounceTime]));
        rows.extend(self.rows([Act::LockSign, Act::KeySounds]));
        card(rows, None);
        let more = [Act::MouseKeysSpeed, Act::MouseKeysRamp];
        let note = hands.mouse_keys.then_some(Word::MouseKeysNote);
        card(with(Act::MouseKeys, hands.mouse_keys, &more), note);
        let mut rows = with(Act::HoverClick, hands.hover, &[Act::HoverTime]);
        rows.extend(with(Act::HoldClick, hands.hold, &[Act::HoldTime]));
        card(rows, None);
        card(self.rows([Act::Flash]), None);
    }

    fn display_page(&self, card: Add) {
        let own = &self.settings;
        if let Some((_, since)) = &own.before {
            let left = TRIAL.saturating_sub(since.elapsed()).as_secs() + 1;
            card(vec![Row::Keep(left)], None);
        }
        if own.screens.len() > 1 {
            card(vec![Row::Screens], Some(Word::ScreensNote));
        }
        if let Some(screen) = own.screens.get(own.screen) {
            let mut rows = Vec::new();
            if own.screens.len() > 1 {
                rows.push(Row::Switch(Word::UseScreen, screen.on, Act::UseScreen));
            }
            if screen.on {
                let mode = screen.mode.map(|mode| mode.name()).unwrap_or_default();
                if !screen.modes.is_empty() {
                    rows.push(Row::List(self.say(Word::Resolution).to_string(), mode, Act::Mode));
                }
                let scale = own.scale.unwrap_or(screen.scale);
                rows.push(self.slider(Word::Scale, scale, percent(scale), Act::Scale));
                let turns = (0..4).map(|turn| (format!("{}°", turn * 90), turn == screen.turn));
                rows.push(Row::Pick(Word::Turned, turns.collect(), Act::Turn));
                if own.screens.iter().filter(|screen| screen.on).count() > 1 {
                    let ways = [Word::ToLeft, Word::ToRight];
                    let ways = ways.map(|word| (self.say(word).to_string(), false)).to_vec();
                    rows.push(Row::Pick(Word::Place, ways, Act::Order));
                }
            }
            card(rows, None);
            if screen.on {
                let now = self.profile_of_screen();
                let now = now.map_or_else(|| self.name(Word::Nothing), |file| system::name_of_profile(file));
                let row = Row::List(self.name(Word::ColorProfile), now, Act::ColorProfile);
                card(vec![row], Some(Word::ColorProfileNote));
            }
        }
        let mut rows = Vec::new();
        if own.screens.iter().filter(|screen| screen.on).count() > 1 {
            rows.push(Row::Switch(Word::Mirror, own.mirrors, Act::Mirror));
        }
        rows.extend(self.row(Act::VariableRate));
        rows.extend(self.row(Act::Hdr));
        rows.extend(self.touch_row());
        rows.extend(self.row(Act::TurnsItself));
        if let Some(brightness) = self.brightness {
            rows.push(Row::Slide(
                Word::Brightness,
                brightness,
                percent((brightness * 100.0).round() as u32),
                Act::Brightness,
            ));
        }
        card(rows, None);
        card(self.rows([Act::LightOfRoom]), Some(Word::LightOfRoomNote));
        let warmth = self.style.warmth;
        let mut rows = self.rows([Act::Night, Act::WarmEvening]);
        // To the right it becomes warmer, which are fewer kelvin.
        let place = (5500 - warmth.min(5500)) as f32 / 3000.0;
        rows.insert(1, Row::Slide(Word::Warmth, place, format!("{warmth} K"), Act::Warmth));
        card(rows, Some(Word::EveningNote));
    }

    fn mouse_page(&self, card: Add) {
        let speed = self.settings.hands.speed;
        let mut rows: Vec<Row> = self.theme_row(Act::PointerTheme).into_iter().collect();
        // Those of others have colors of their own.
        if self.style.pointer_theme.is_empty() {
            rows.push(Row::Colors(Word::PointerColor, POINTERS, self.style.pointer, Act::PointerColor));
        }
        rows.extend(self.row(Act::PointerSize));
        card(rows, None);
        let text = format!("{:+.0}", speed * 100.0);
        let mut rows = vec![Row::Slide(Word::PointerSpeed, (speed + 1.0) / 2.0, text, Act::Speed)];
        rows.extend(self.rows([Act::Faster, Act::Double, Act::DragFrom, Act::Left, Act::Middle]));
        card(rows, None);
        card(self.rows([Act::Wheel, Act::HeldScroll, Act::Natural]), Some(Word::NaturalNote));
        card(vec![Row::Below(Page::Touchpad), Row::Below(Page::Pen)], None);
    }

    fn keyboard_page(&self, card: Add) {
        let own = &self.settings;
        let hands = &own.hands;
        let layouts = self.say(Word::Layouts).to_string();
        let names = hands.layouts.join(", ").to_uppercase();
        // It names the usual key.
        let note = (hands.change == 0).then_some(Word::LayoutNote);
        card(vec![Row::List(layouts, names, Act::Layout)], note);
        card(vec![Row::Below(Page::Keys)], None);
        card(self.rows([Act::ChangeKeys, Act::Caps, Act::Numbers]), None);
        card(self.rows([Act::Rate, Act::Delay]), None);
    }

    fn connections_page(&self, card: Add) {
        card(vec![Row::Networks(self.networks_height())], None);
        card(
            vec![Row::Door(Word::NetworkDetails), Row::Door(Word::Bluetooth), Row::Door(Word::Printers)],
            None,
        );
        card(vec![Row::Below(Page::Phones), Row::Below(Page::Remote), Row::Below(Page::Thunderbolt)], None);
    }

    fn phones_page(&self, card: Add) {
        let own = &self.settings;
        let mut rows = vec![Row::Switch(Word::ConnectDevices, own.phones == Some(true), Act::Phones)];
        if own.phones == Some(true) {
            rows.push(Row::Door(Word::PairAndSend));
        }
        card(rows, Some(Word::PhonesNote));
    }

    fn remote_page(&self, card: Add) {
        if !self.afar.is_there {
            return card(vec![Row::Fact(self.name(Word::NeedsWayvnc), String::new())], None);
        }
        card(vec![Row::Switch(Word::Remote, self.afar.is_on, Act::Remote)], Some(Word::RemoteNote));
        if let Some(door) = &self.afar.door {
            let fact = |word: Word, text: &str| Row::Fact(self.name(word), text.to_string());
            let mut rows = vec![
                fact(Word::Address, &door.address),
                fact(Word::UserName, &door.name),
                fact(Word::Password, &door.password),
            ];
            rows.push(Row::Ask(Word::NewPassword, String::new(), Act::NewRemotePassword));
            card(rows, None);
        }
    }

    fn power_page(&self, card: Add) {
        let own = &self.settings;
        let there = Power::ALL.iter().filter(|(power, ..)| own.powers.contains(power));
        let names: Vec<_> =
            there.map(|(power, _, word)| (self.say(*word).to_string(), Some(*power) == self.power)).collect();
        let mut rows = Vec::new();
        if names.is_empty() {
            rows.push(Row::Fact(self.name(Word::Power), self.name(Word::Missing)));
        } else {
            rows.push(Row::Pick(Word::Power, names, Act::Power));
        }
        if let Some((level, _)) = self.battery {
            rows.push(Row::Level(Word::Battery, level as f32 / 100.0, format!("{level}%")));
        }
        if let Some(light) = self.energy.light {
            rows.push(Row::Slide(
                Word::KeyLight,
                light.part(),
                percent((light.part() * 100.0) as u32),
                Act::KeyLight,
            ));
        }
        card(rows, None);
        card(self.rows([Act::Awake]), None);
        card(self.devices().iter().cloned().map(Row::Device).collect(), None);

        let is_battery = self.battery.is_some() && own.idle_battery;
        let mut rows = Vec::new();
        if self.battery.is_some() {
            let sources = [Word::OnCable, Word::OnBattery].into_iter().enumerate();
            let sources = sources.map(|(index, word)| (self.name(word), (index == 1) == is_battery));
            rows.push(Row::Pick(Word::WhenIdle, sources.collect(), Act::IdleSource));
        }
        let words = [Word::DimAfter, Word::ScreenOff, Word::LockAfter, Word::SleepAfter];
        rows.extend(words.iter().enumerate().map(|(index, word)| {
            let value = own.idle[usize::from(is_battery)][index];
            Row::Slide(*word, idle_place(value), self.minutes_or_never(value), Act::Idle(index))
        }));
        card(rows, None);
        if self.battery.is_some() {
            let ways = self.critical_ways().into_iter();
            let ways = ways.map(|way| (self.name(ENDS[way].1), way == own.critical));
            card(vec![Row::Pick(Word::WhenCritical, ways.collect(), Act::Critical)], None);
        }
        let button = |place: usize| {
            let ways = BUTTONS[place].1.iter();
            ways.map(|(way, word)| (self.name(*word), own.buttons[place] == *way)).collect()
        };
        let mut rows = vec![Row::Pick(Word::PowerButton, button(1), Act::PowerButton)];
        if own.has_lid {
            rows.insert(0, Row::Pick(Word::LidClosed, button(0), Act::Lid));
        }
        card(rows, None);
        card(self.rows([Act::LeaveTime]), Some(Word::LeaveNote));
    }

    fn apps_page(&self, card: Add) {
        card(self.rows_of_doers(0..OF_THE_DESKTOP), None);
        card(vec![Row::Below(Page::OpensWith)], None);
        let mut rows = vec![Row::Below(Page::Startup)];
        rows.extend(self.row(Act::Reopen));
        card(rows, None);
    }

    /// Who does what. What nobody can do on this computer says so.
    fn rows_of_doers(&self, kinds: std::ops::Range<usize>) -> Vec<Row> {
        let doers = self.settings.openers.iter().enumerate();
        let doers = doers.filter(|(index, _)| kinds.contains(index));
        let row = |(index, doers): (usize, &Doers)| {
            let name = doers.now.as_ref().map_or(self.name(Word::Missing), |id| self.app_name(id));
            Row::List(self.name(KINDS[index].word), name, Act::Opener(index))
        };
        doers.map(row).collect()
    }

    fn storage_page(&self, card: Add) {
        let own = &self.settings;
        if let Some((used, all)) = own.disk {
            let text = format!("{} / {}", gigabytes(all.saturating_sub(used)), gigabytes(all));
            card(vec![Row::Level(Word::Disk, part((used, all)), text)], None);
        }
        if !self.drives_here().is_empty() {
            card(vec![Row::Heading(Word::PluggedIn)], None);
            card((0..self.drives_here().len()).map(Row::Drive).collect(), None);
        }
        let way = |(sort, way): (usize, &Plugged)| {
            let now = match way {
                Plugged::Ask => self.name(Word::AskFirst),
                Plugged::Open => self.name(Word::OpenFolder),
                Plugged::Nothing => self.name(Word::DoNothing),
                Plugged::Program(id) => self.app_name(id),
            };
            Row::List(self.name(PLUGGED_IN[sort]), now, Act::PluggedIn(sort))
        };
        card(own.plugged_in.iter().enumerate().map(way).collect(), None);
        card(
            [Row::Door(Word::Files), Row::Door(Word::Trash)]
                .into_iter()
                .chain(self.row(Act::OldTrash))
                .collect(),
            None,
        );
        card(vec![Row::Below(Page::Resources), Row::Door(Word::Tools)], None);
    }

    fn resources_page(&self, card: Add) {
        let own = &self.settings;
        card(self.rows([Act::Smart]), Some(Word::SmartNote));
        if let Some((used, all)) = own.memory {
            let text = format!("{} / {}", gigabytes(used), gigabytes(all));
            card(vec![Row::Level(Word::Memory, part((used, all)), text)], None);
        }
        let rows = own.largest.iter();
        let rows = rows.map(|(name, memory)| Row::Fact(name.clone(), format!("{} MB", memory >> 20)));
        card(rows.chain([Row::Door(Word::TaskManager)]).collect(), None);
    }

    fn time_page(&self, card: Add) {
        let own = &self.settings;
        let now = Now::read();
        let style = &self.style;
        let written = |form: &str| now.date(form, &self.language);
        let time = format!("{} · {}", now.time(style.half_days), written(dates::FULL));
        card(vec![Row::Fact(self.name(Word::DateTime), time)], None);
        let zone = own.zone.replace('_', " ");
        card(
            vec![
                Row::Switch(Word::AutoTime, own.auto_time, Act::AutoTime),
                Row::List(self.name(Word::TimeZone), zone, Act::Zone),
            ],
            None,
        );
        let mut rows = vec![
            Row::List(self.name(Word::DateForm), written(&style.date), Act::DateForm),
            Row::List(self.name(Word::BarForm), written(&style.bar_form), Act::BarForm),
        ];
        rows.extend(self.rows([Act::HalfDays, Act::Seconds]));
        card(rows, None);
        let day = |day: usize| (self.language.long_day(day).to_string(), day == self.language.first_day);
        let mut rows = vec![Row::Pick(Word::WeekStart, WEEK_STARTS.map(day).to_vec(), Act::WeekStart)];
        rows.extend(self.row(Act::WeekNumbers));
        rows.push(Row::Below(Page::Calendar));
        if self.language.has_two_years() {
            let year = |since_christ: bool| {
                let mut language = self.language.clone();
                language.since_christ = since_christ;
                (now.date("yyyy", &language), since_christ == style.since_christ)
            };
            let years = [false, true].map(year).to_vec();
            rows.push(Row::Pick(Word::YearCount, years, Act::YearCount));
        }
        card(rows, None);
    }

    fn account_page(&self, card: Add) {
        let own = &self.settings;
        let name = std::env::var("USER").unwrap_or_default();
        card(
            vec![
                Row::Fact(self.name(Word::Account), name),
                Row::Door(Word::MyPicture),
                Row::Door(Word::ChangePassword),
            ],
            None,
        );
        card(vec![Row::Switch(Word::AutoLogin, own.auto_login, Act::AutoLogin)], Some(Word::AutoLoginNote));
        card(vec![Row::Door(Word::People)], None);
        card(vec![Row::Switch(Word::Guest, own.guest, Act::Guest)], Some(Word::NoPassword));
    }

    fn privacy_page(&self, card: Add) {
        let own = &self.settings;
        card(vec![Row::Switch(Word::Firewall, own.firewall, Act::Firewall)], Some(Word::FirewallNote));
        let mut rows = vec![Row::Switch(Word::RecentFiles, own.recent, Act::Recent)];
        rows.extend(self.row(Act::Clipboard));
        card(rows, Some(Word::ClipboardNote));
        card(vec![Row::Below(Page::Lock), Row::Door(Word::Security)], None);
    }

    fn lock_page(&self, card: Add) {
        let style = &self.style;
        let mut rows = self.rows([Act::Saver]);
        if style.lock_saver == 2 {
            let folder = style.lock_folder.as_deref().and_then(Path::file_name);
            let folder = folder.map(|name| name.to_string_lossy().into_owned());
            rows.push(Row::Ask(Word::SaverFolder, folder.unwrap_or_default(), Act::SaverFolder));
        }
        if style.lock_saver > 0 {
            rows.extend(self.row(Act::Grace));
        }
        card(rows, Some(Word::SaverNote));
        let mut rows = self.rows([Act::LockClock]);
        if style.lock_clock > 0 {
            rows.extend(self.rows([Act::ClockSize, Act::LockSeconds]));
        }
        rows.extend(self.row(Act::LockDate));
        card(rows, None);
        card(
            vec![Row::Ask(Word::LockNote, style.lock_note.clone(), Act::LockNote)],
            Some(Word::LockNoteNote),
        );
        card(self.rows([Act::LockBlurred, Act::LockMusic, Act::LockMissed, Act::LockWays]), None);
        card(self.rows([Act::OldLock]), None);
    }

    fn ai_page(&self, card: Add) {
        let own = &self.settings;
        if let Some(task) = &own.ai_task {
            let sign = |index: usize| match index.cmp(&task.step) {
                std::cmp::Ordering::Less => "✓",
                std::cmp::Ordering::Equal => "…",
                std::cmp::Ordering::Greater => "",
            };
            let steps = task.steps.iter().enumerate();
            let mut rows = vec![Row::Ask(Word::StopAi, task.goal.clone(), Act::StopAi)];
            rows.extend(
                steps.map(|(index, step)| {
                    Row::Fact(format!("{}. {step}", index + 1), sign(index).to_string())
                }),
            );
            card(rows, None);
        }
        let connect = vec![Row::Switch(Word::AiConnect, own.ai, Act::AiConnect)];
        card(connect, Some(Word::AiConnectNote));
        let state = if own.copied { "✓" } else { "MCP" };
        let copy = Row::Ask(Word::CopyConnection, state.to_string(), Act::CopyConnection);
        card(vec![copy], Some(Word::CopyConnectionNote));
        if own.ai {
            let (level, until) = own.ai_level;
            let names = [Word::AskFirst, Word::Helper, Word::Automatic].into_iter().enumerate();
            let names = names.map(|(index, word)| (self.name(word), index == level)).collect();
            let abouts = [Word::AskFirstAbout, Word::HelperAbout, Word::AutomaticAbout];
            let mut rows = vec![Row::Pick(Word::AiLevel, names, Act::AiLevel)];
            if level > 0 {
                let end = Now::at(until as i64 + clock::offset()).time(self.style.half_days);
                rows.push(Row::Ask(Word::StopAi, self.say(Word::Until).replace("{}", &end), Act::StopAi));
            }
            card(rows, Some(abouts[level]));
        }
        if !own.ai_done.is_empty() {
            let done = own.ai_done.iter();
            card(done.map(|(what, time)| Row::Fact(what.clone(), time.clone())).collect(), None);
        }
    }

    fn care_page(&self, card: Add) {
        card(vec![Row::Door(Word::Updates), Row::Door(Word::Health), Row::Door(Word::Tools)], None);
    }

    fn about_page(&self, card: Add) {
        let own = &self.settings;
        card(vec![Row::Logo], None);
        let facts = own.facts.iter();
        let facts = facts.map(|(word, fact)| {
            Row::Fact(word.map_or("Linux".to_string(), |word| self.name(word)), fact.clone())
        });
        card(facts.collect(), None);
        card(self.graphics_rows(), None);
        card(vec![Row::Ask(Word::ComputerName, own.host.clone(), Act::HostName)], None);
        let state = if own.reported { self.name(Word::Copied) } else { String::new() };
        card(vec![Row::Ask(Word::CopyReport, state, Act::CopyReport)], Some(Word::ReportNote));
        card(vec![Row::Door(Word::MadeBy)], None);
    }

    /// A few words side by side, of which one is on.
    fn words(&self, words: &[Word], now: usize) -> Vec<(String, bool)> {
        words.iter().enumerate().map(|(index, word)| (self.name(*word), index == now)).collect()
    }

    pub(super) fn slider(&self, word: Word, value: u32, text: String, act: Act) -> Row {
        let (least, most) = self.span(act);
        Row::Slide(word, (value as f32 - least) / (most - least), text, act)
    }

    fn minutes_or_never(&self, value: u32) -> String {
        if value == 0 { self.say(Word::Never).to_string() } else { self.minutes(value) }
    }

    fn minutes(&self, minutes: u32) -> String {
        format!("{minutes} {}", self.say(Word::Minutes))
    }
}

fn percent(value: u32) -> String {
    format!("{value}%")
}

pub(in crate::shell) fn gigabytes(bytes: u64) -> String {
    format!("{:.1} GB", bytes as f64 / 1_073_741_824.0)
}

/// How much of all there is is in use.
fn part((used, all): (u64, u64)) -> f32 {
    used as f32 / all.max(1) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_rows(whole: bool) -> Vec<Row> {
        let mut shell = Shell { language: Language::new(0), whole, ..Default::default() };
        shell.settings.phones = Some(true);
        (shell.afar.is_there, shell.afar.door) = (true, Some(Default::default()));
        shell.settings.ai = true;
        shell.can_type = true;
        shell.style.picture = Some("/a.png".into());
        shell.style.fit = 1;
        let pages = SECTIONS.iter().flat_map(|(_, pages)| pages.iter());
        let mut rows = Vec::new();
        for (page, ..) in pages {
            shell.settings.page = *page;
            rows.extend(shell.all_cards().into_iter().flat_map(|card| card.rows));
        }
        rows
    }

    #[test]
    fn a_page_begins_with_what_most_people_come_for() {
        let mut shell = Shell { language: Language::new(0), whole: true, ..Default::default() };
        let count = |shell: &Shell| shell.cards().iter().map(|card| card.rows.len()).sum::<usize>();
        for (page, ..) in SECTIONS.iter().flat_map(|(_, pages)| pages.iter()) {
            shell.turn_to(*page);
            let few = count(&shell);
            let all: usize = shell.all_cards().iter().map(|card| card.rows.len()).sum();
            shell.settings.is_open = true;
            let has_more = shell.cards().iter().any(|card| matches!(card.rows[..], [Row::More]));
            // Nothing is lost, and nobody opens a rest of one or two.
            assert_eq!(count(&shell), all + usize::from(has_more), "{page:?}");
            assert!(few == all || few + 1 < all, "{page:?}: {few} of {all}");
            // The shortcuts are a list to read.
            assert!(few <= 13 || *page == Page::Keys, "{page:?} begins with {few} rows");
        }
        // The search opens the rest.
        shell.settings.search = "shadow".to_string();
        shell.turn_to(Page::Windows);
        assert!(shell.settings.is_open);
    }

    #[test]
    fn the_side_shows_the_page_that_is_open() {
        let mut shell = told::tests::desktop();
        shell.whole = true;
        shell.show_settings(Page::Look);
        let mut ctx = Context::default();
        for page in [Page::About, Page::Look, Page::Startup, Page::Care, Page::Display] {
            shell.turn_to(page);
            ctx.set_accessibility(true);
            let size = shell.size_in(View::Settings, 700.0);
            let size = vec2(size.0 as f32, size.1 as f32);
            let mut there = Vec::new();
            for step in 0..90 {
                let port = alovira::context::Viewport::new(size, 1.0);
                let draw = |ctx: &mut Context| Ui::root(ctx, |ui| _ = shell.show(View::Settings, ui, false));
                let output = ctx.run(port, step as f64 / 60.0, Vec::new(), draw);
                there = output.access.unwrap_or_default();
            }
            let is_now =
                |node: &&alovira::access::AccessNode| node.role == Role::Tab && node.selected == Some(true);
            let place = there.iter().find(is_now).unwrap_or_else(|| panic!("{page:?} is not marked")).rect;
            assert!(place.min.y > 48.0 && place.max.y < size.y, "{page:?} is at {place:?}");
        }
    }

    #[test]
    fn a_page_for_what_is_not_there_is_that_above_it() {
        let mut shell = Shell { language: Language::new(0), ..Default::default() };
        shell.devices.pointers = Some(Default::default());
        shell.show_settings(Page::Touchpad);
        assert!(shell.settings.is_at(Page::Mouse));
    }

    #[test]
    fn a_wallpaper_of_the_system_is_not_an_own_picture() {
        let mut shell = Shell { language: Language::new(0), ..Default::default() };
        shell.settings.page = Page::Desk;
        let mut chosen = |picture: Option<&str>| {
            shell.style.picture = picture.map(Into::into);
            let mut rows = shell.cards().into_iter().flat_map(|card| card.rows);
            rows.find_map(|row| match row {
                Row::Pick(Word::Wallpaper, choices, _) => choices.iter().position(|choice| choice.1),
                _ => None,
            })
        };
        assert_eq!(chosen(None), Some(0));
        assert_eq!(chosen(Some(&format!("{PAPERS_FOLDER}/{}.png", PAPERS[2]))), Some(0));
        assert_eq!(chosen(Some("/home/mali/cat.png")), Some(1));
    }

    #[test]
    fn every_program_has_a_page() {
        let doors: Vec<Word> = all_rows(true)
            .iter()
            .filter_map(|row| if let Row::Door(word) = row { Some(*word) } else { None })
            .collect();
        assert!(doors.iter().all(|word| page_of(*word).is_some()));
        // The languages have a page of their own.
        let missing: Vec<_> =
            index::PAGES.iter().map(|(_, word, _)| *word).filter(|word| !doors.contains(word)).collect();
        assert_eq!(missing, [Word::Language]);
    }

    #[test]
    fn the_desktop_alone_hides_what_needs_the_system() {
        let mut shell = Shell { language: Language::new(0), ..Default::default() };
        let names = |rows: &[Row]| -> Vec<Word> {
            let name = |row: &Row| match row {
                Row::Switch(word, ..) | Row::Pick(word, ..) => Some(*word),
                Row::Door(word) => Some(*word),
                _ => None,
            };
            rows.iter().filter_map(name).collect()
        };
        let (alone, whole) = (names(&all_rows(false)), names(&all_rows(true)));
        let mut hidden: Vec<Word> = whole.into_iter().filter(|word| !alone.contains(word)).collect();
        hidden.dedup();
        let wanted = [
            Word::PowerButton,
            Word::Tools,
            Word::AutoLogin,
            Word::People,
            Word::Guest,
            Word::Firewall,
            Word::Security,
            Word::AiConnect,
            Word::AiLevel,
            Word::OldIcons,
        ];
        assert_eq!(hidden.iter().filter(|word| !wanted.contains(word)).collect::<Vec<_>>(), [&Word::Health]);
        assert!(wanted.iter().all(|word| hidden.contains(word)));
        assert!(alone.contains(&Word::ChangePassword) && alone.contains(&Word::MyPicture));
        // The search finds none of them, and still everything else.
        for text in ["guest", "firewall", "ai programs", "lid", "power button", "without a password"] {
            shell.whole = true;
            let all = shell.pages_for(text).len();
            shell.whole = false;
            assert!(shell.pages_for(text).len() < all, "{text}");
        }
        assert!(shell.pages_for("").iter().all(|(page, ..)| *page != Page::Ai));
        assert_eq!(shell.pages_for("time zone").len(), 1);
        // A command cannot open the page either.
        shell.turn_to(Page::Ai);
        assert!(shell.settings.is_at(Page::Look));
    }

    #[test]
    fn a_setting_is_found_by_its_english_name_too() {
        for index in 0..crate::words::LANGUAGES.len() {
            let shell = Shell { language: Language::new(index), whole: true, ..Default::default() };
            let found = |text: &str| {
                let groups = shell.groups_for(&text.to_lowercase());
                groups.into_iter().flat_map(|(_, pages)| pages).map(|page| page.0).collect::<Vec<_>>()
            };
            assert_eq!(found("firewall"), [Page::Privacy], "{index}");
            assert_eq!(found(shell.say(Word::TimeZone)), [Page::Time], "{index}");
            assert!(found("no such thing").is_empty());
        }
    }

    /// Whoever adds a setting to a table and forgets its row hears of it here.
    #[test]
    fn every_setting_has_a_row_where_its_table_says() {
        let mut shell = Shell { language: Language::new(1), whole: true, ..Default::default() };
        assert!(shell.language.has_two_years(), "the count of the years needs a language with two");
        let act_of = |row: &Row| match row {
            Row::Switch(_, _, act) | Row::Pick(_, _, act) | Row::Slide(_, _, _, act) => Some(*act),
            Row::List(_, _, act) | Row::Colors(_, _, _, act) | Row::Ask(_, _, act) => Some(*act),
            Row::TitleBar => Some(Act::TitleButtons),
            Row::Bars => Some(Act::MoreBars),
            Row::BarParts(_) => Some(Act::BarParts),
            Row::SpaceName(index) => Some(Act::SpaceName(*index)),
            _ => None,
        };
        // Rows that need something: a border, a second color, colors in the letters, pictures before the lock, two
        // screens.
        (shell.style.fit, shell.style.gradient, shell.style.smoothing) = (1, 1, 2);
        shell.style.lock_saver = 2;
        for (number, name) in [(1, "DP-1"), (2, "DP-2")] {
            shell.output(number).name = name.to_string();
        }
        shell.style.hot_corner = true;
        // One more is only there with a second screen.
        shell.desk.screens = vec!["eDP-1".to_string(), "HDMI-A-1".to_string()];
        for (page, ..) in SECTIONS.iter().flat_map(|(_, pages)| pages.iter()) {
            shell.settings.page = *page;
            // Some rows are only there for a picture of one's own, others for a color.
            let mut acts = Vec::new();
            for (picture, ground) in [(Some("/a.png".into()), None), (None, Some(0))] {
                // How a help is done has a row only while it is on.
                let on = ground.is_some();
                let hands = &mut shell.settings.hands;
                (hands.slow, hands.bounce, hands.mouse_keys) = (on, on, on);
                (hands.hover, hands.hold, hands.magnifier) = (on, on, on);
                (shell.style.picture, shell.style.ground) = (picture, ground);
                acts.extend(shell.all_cards().iter().flat_map(|card| &card.rows).filter_map(act_of));
            }
            for about in abouts() {
                let is_wanted = about.places.iter().any(|place| place.page() == *page);
                assert_eq!(acts.contains(&about.act), is_wanted, "{} on {page:?}", about.name);
            }
        }
    }

    #[test]
    fn everything_can_be_found() {
        let shell = Shell { whole: true, ..Default::default() };
        let found = |text: &str| shell.pages_for(text).iter().map(|(page, ..)| *page).collect::<Vec<_>>();
        assert_eq!(found("time zone"), [Page::Time]);
        assert_eq!(found("mirror"), [Page::Display]);
        assert!(found("no such thing").is_empty());
        // Every switch and every choice, by its own name.
        for row in all_rows(true) {
            if let Row::Switch(word, ..)
            | Row::Pick(word, ..)
            | Row::Slide(word, ..)
            | Row::Colors(word, ..) = row
            {
                assert!(!shell.pages_for(&shell.say(word).to_lowercase()).is_empty(), "{word:?}");
            }
        }
    }

    #[test]
    fn every_page_can_be_heard_and_reached_with_the_keyboard() {
        let mode = system::Mode { size: (1366, 768), rate: 60_000 };
        let screen = |name: &str| Screen {
            name: name.to_string(),
            title: name.to_string(),
            on: true,
            modes: vec![mode],
            mode: Some(mode),
            scale: 100,
            ..Default::default()
        };
        let way = |name: &str| {
            let mut way = system::pipes::Way::default();
            (way.name, way.chosen, way.volumes) = (name.to_string(), true, vec![0.5; 2]);
            way.channels = ["FL", "FR"].map(str::to_string).to_vec();
            way
        };
        let mut shell = Shell { whole: true, ..told::tests::desktop() };
        shell.open = Some(View::Settings);
        let all: Vec<Page> = shell.pages_for("").iter().map(|(page, ..)| *page).collect();
        for page in all.iter().chain(BELOW.iter().map(|(page, _)| page)) {
            // Not by `turn_to`, which asks this computer about itself.
            (shell.settings.page, shell.settings.list) = (*page, None);
            (shell.settings.screens, shell.settings.is_open) = (vec![screen("One"), screen("Two")], true);
            let own = &mut shell.sound.now;
            (own.there, own.outputs, own.inputs) = (true, vec![way("Speakers")], vec![way("Microphone")]);
            shell.settings.openers = KINDS.iter().map(|_| Doers::default()).collect();
            (shell.settings.text_size, shell.settings.read) = (100, Some(*page));
            let parts = told::tests::go_through(&mut shell, View::Settings);
            if *page == Page::Accessibility {
                let (now, ends) = told::tests::slider(&parts, "Text size");
                assert_eq!((now, ends.place(ends.0), ends.place(ends.1)), (100.0, 0.0, 1.0));
            }
            // More than the list of the pages and the way out.
            let more = parts.iter().rposition(|part| part.node.name == "Close").unwrap();
            assert!(parts.len() > more + 1, "{page:?} says nothing");
        }
    }

    #[test]
    fn every_list_can_be_heard() {
        let mut shell = Shell { whole: true, ..told::tests::desktop() };
        shell.open = Some(View::Settings);
        for act in [Act::Font, Act::Layout, Act::Language, Act::Startup(0), Act::DateForm, Act::Opener(0)] {
            shell.settings.page = Page::Language;
            shell.settings.fonts = ["Noto Sans", "Noto Serif"]
                .map(|name| crate::letters::Family { name: name.to_string(), fits: true, is_even: false })
                .to_vec();
            (shell.settings.list, shell.settings.has_parts) = (Some(act), true);
            shell.settings.read = Some(Page::Language);
            told::tests::go_through(&mut shell, View::Settings);
        }
        shell.settings.list = None;
        shell.settings.search = "text".to_string();
        let parts = told::tests::go_through(&mut shell, View::Settings);
        assert!(parts.iter().any(|part| part.is_news));
    }
}
