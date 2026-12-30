//! Which pages there are, and what is on each of them, for the side and the search.

use super::*;
use crate::setting::About;

/// The settings that have a program of their own, each with its picture.
pub(super) const PAGES: [(&str, Word, &[&str]); 17] = [
    ("network", Word::NetworkDetails, &["nm-connection-editor"]),
    ("bluetooth", Word::Bluetooth, &["blueman-manager"]),
    ("sound", Word::Mixer, &["pavucontrol"]),
    ("printer", Word::Printers, &["system-config-printer"]),
    ("language", Word::Language, &["plumora", "languages"]),
    ("files", Word::Files, &["thunar-settings"]),
    ("update", Word::Updates, &["gnome-software", "--mode=updates"]),
    ("tools", Word::Tools, &["undora", "tools"]),
    ("monitor", Word::Health, &["undora", "doctor", "--window"]),
    ("security", Word::Security, &["undora", "security", "--window"]),
    ("password", Word::ChangePassword, &["undora", "password"]),
    ("logs", Word::TaskManager, &["xfce4-taskmanager"]),
    ("trash", Word::Trash, &["thunar", "trash:///"]),
    ("tablet", Word::PairAndSend, &["kdeconnect-app"]),
    ("users", Word::MadeBy, &["xdg-open", "https://github.com/thirawat27"]),
    ("users", Word::People, &["undora", "people", "--window"]),
    ("camera", Word::MyPicture, &["undora", "people", "face", "--window"]),
];

/// The one with this name: its picture, and the command that opens it.
pub(super) fn page_of(word: Word) -> Option<(&'static str, &'static [&'static str])> {
    PAGES.iter().find(|(_, known, _)| *known == word).map(|(drawing, _, command)| (*drawing, *command))
}

/// A page, its picture and its name.
type Entry = (Page, &'static str, Word);

/// A group: its name and its pages.
type Section = (Word, &'static [Entry]);

pub(super) const SECTIONS: [Section; 3] = [
    (
        Word::Personal,
        &[
            (Page::Look, "palette", Word::Personalize),
            (Page::Desk, "wallpaper", Word::DesktopPage),
            (Page::Things, "things", Word::ThingsPage),
            (Page::Bar, "bar", Word::BarPage),
            (Page::BarParts, "bar", Word::ArrangeBar),
            (Page::Windows, "windows-arranged", Word::WindowsPage),
            (Page::Titles, "title-bar", Word::TitleBars),
            (Page::Spaces, "workspaces", Word::SpacesPage),
            (Page::Gestures, "gestures", Word::GesturesPage),
            (Page::Notifications, "message", Word::Messages),
            (Page::Accessibility, "accessibility", Word::Accessibility),
            (Page::Language, "language", Word::Language),
        ],
    ),
    (
        Word::Devices,
        &[
            (Page::Display, "display", Word::Display),
            (Page::Sound, "sound", Word::Volume),
            (Page::Mouse, "mouse", Word::Mouse),
            (Page::Touchpad, "touchpad", Word::Touchpad),
            (Page::Pen, "pen", Word::Pen),
            (Page::Keyboard, "keyboard", Word::Keyboard),
            (Page::Keys, "shortcuts", Word::KeysPage),
            (Page::Connections, "network", Word::Connections),
            (Page::Phones, "phone", Word::Phones),
            (Page::Remote, "display", Word::Remote),
            (Page::Thunderbolt, "thunderbolt", Word::Thunderbolt),
            (Page::Power, "energy", Word::Power),
        ],
    ),
    (
        Word::System,
        &[
            (Page::Apps, "program", Word::Apps),
            (Page::OpensWith, "file-document", Word::OpensWith),
            (Page::Startup, "startup", Word::AtLogin),
            (Page::Extensions, "extensions", Word::Extensions),
            (Page::Storage, "disk", Word::Storage),
            (Page::Resources, "monitor", Word::Resources),
            (Page::Time, "clock", Word::DateTime),
            (Page::Calendar, "calendar", Word::Appointments),
            (Page::Account, "users", Word::Account),
            (Page::Privacy, "security", Word::Privacy),
            (Page::Lock, "lock", Word::LockPage),
            (Page::Ai, "ai", Word::AiPrograms),
            (Page::Care, "tools", Word::Care),
            (Page::About, "computer", Word::About),
        ],
    ),
];

/// How high the name of a group is at the side, a page, and what is free behind a group.
const GROUP: f32 = 26.0;
const PAGE: f32 = 36.0;
const BEHIND: f32 = 8.0;

/// Pages that are reached from another one, so that the list at the side stays short. The search
/// shows them all.
pub(super) const BELOW: [(Page, Page); 16] = [
    (Page::BarParts, Page::Bar),
    (Page::Things, Page::Desk),
    (Page::Titles, Page::Windows),
    (Page::Spaces, Page::Windows),
    (Page::Gestures, Page::Windows),
    (Page::Keys, Page::Keyboard),
    (Page::Touchpad, Page::Mouse),
    (Page::Pen, Page::Mouse),
    (Page::Thunderbolt, Page::Connections),
    (Page::Calendar, Page::Time),
    (Page::Phones, Page::Connections),
    (Page::Remote, Page::Connections),
    (Page::OpensWith, Page::Apps),
    (Page::Startup, Page::Apps),
    (Page::Resources, Page::Storage),
    (Page::Lock, Page::Privacy),
];

/// What only the whole system can do, by the names of the pages and rows. The desktop alone hides it.
const OF_THE_SYSTEM: [Word; 15] = [
    Word::AiPrograms,
    Word::AiConnect,
    Word::CopyConnection,
    Word::AiLevel,
    Word::StopAi,
    Word::AutoLogin,
    Word::Guest,
    Word::People,
    Word::Firewall,
    Word::Security,
    Word::LidClosed,
    Word::PowerButton,
    Word::Tools,
    Word::Health,
    Word::OldIcons,
];

/// What a page has beside the settings of the tables, for the search.
const BESIDE: [(Page, &[Word]); 26] = [
    (
        Page::BarParts,
        &[
            Word::PartDoing,
            Word::PartSigns,
            Word::PartLine,
            Word::PartSpace,
            Word::ShowDesktop,
            Word::OwnBarsHere,
            Word::RemoveBar,
            Word::UsualBar,
        ],
    ),
    (Page::Extensions, &[Word::FromFile, Word::Weather, Word::Breaks, Word::WorldTime]),
    (Page::Things, &[Word::Clock, Word::PhotoFrame, Word::Note, Word::Calendar, Word::Launcher]),
    (Page::Titles, &[Word::RollUp, Word::WindowMenu, Word::OnTop]),
    (
        Page::Gestures,
        &[
            Word::SwipeLeft,
            Word::SwipeRight,
            Word::SwipeUp,
            Word::SwipeDown,
            Word::PinchIn,
            Word::PinchOut,
            Word::HoldStill,
            Word::ShowDesktop,
        ],
    ),
    (
        Page::Notifications,
        &[Word::SenderAllowed, Word::SenderSound, Word::SenderPublic, Word::SenderBreaksIn],
    ),
    (Page::Windows, &[Word::Stage]),
    (Page::About, &[Word::ComputerName, Word::CopyReport, Word::GraphicsCards]),
    (
        Page::Look,
        &[Word::LightMode, Word::DarkMode, Word::Reset, Word::AddTheme, Word::SaveLook, Word::TakeLook],
    ),
    (Page::Calendar, &[Word::WebCalendars, Word::CalendarServer, Word::CalendarFiles, Word::NewAppointment]),
    (Page::Accessibility, &[Word::Scale, Word::ScreenKeys]),
    (
        Page::Display,
        &[Word::Scale, Word::Resolution, Word::Turned, Word::Brightness, Word::Mirror, Word::ColorProfile],
    ),
    (
        Page::Sound,
        &[
            Word::PlayOn,
            Word::Microphone,
            Word::ListenWith,
            Word::Mixer,
            Word::SoundBalance,
            Word::TestSpeakers,
            Word::SoundPort,
        ],
    ),
    (
        Page::Connections,
        &[Word::Network, Word::WiFi, Word::Vpn, Word::Hotspot, Word::Bluetooth, Word::Printers],
    ),
    (Page::Phones, &[Word::ConnectDevices, Word::PairAndSend]),
    (Page::Remote, &[Word::NewPassword]),
    (
        Page::Power,
        &[
            Word::Battery,
            Word::DimAfter,
            Word::ScreenOff,
            Word::LockAfter,
            Word::SleepAfter,
            Word::LidClosed,
            Word::PowerButton,
            Word::WhenIdle,
            Word::OnCable,
            Word::OnBattery,
            Word::WhenCritical,
            Word::KeyLight,
        ],
    ),
    (Page::Apps, &[Word::Browser, Word::Mail, Word::Files, Word::Terminal, Word::Calculator]),
    (Page::Startup, &[Word::OpenApp, Word::RunCommand]),
    (
        Page::OpensWith,
        &[
            Word::TextFiles,
            Word::Documents,
            Word::Tables,
            Word::Slides,
            Word::Pdf,
            Word::Pictures,
            Word::Music,
            Word::Video,
            Word::SourceCode,
        ],
    ),
    (
        Page::Storage,
        &[
            Word::Disk,
            Word::Trash,
            Word::PluggedIn,
            Word::UsbSticks,
            Word::MemoryCards,
            Word::Discs,
            Word::CamerasCome,
            Word::PlayersCome,
        ],
    ),
    (Page::Resources, &[Word::Memory, Word::TaskManager]),
    (Page::Time, &[Word::AutoTime, Word::TimeZone]),
    (Page::Account, &[Word::ChangePassword, Word::Guest, Word::People, Word::MyPicture, Word::AutoLogin]),
    (Page::Ai, &[Word::AiConnect, Word::CopyConnection, Word::AiLevel, Word::StopAi]),
    (Page::Privacy, &[Word::Firewall, Word::RecentFiles, Word::Lock, Word::Security]),
];

/// A page with its picture and its name.
pub(super) fn entry_of(page: Page) -> Option<&'static Entry> {
    SECTIONS.iter().flat_map(|(_, pages)| pages.iter()).find(|(known, ..)| *known == page)
}

impl Shell {
    /// All pages, or those in which something has the name that is searched. The key Enter opens the
    /// first one that was found.
    pub(super) fn side(&mut self, ui: &mut Ui, entered: bool) {
        let (color, quiet) = (ui.surface.text(), ui.surface.secondary());
        let wanted = self.settings.search.trim().to_lowercase();
        let shown = self.groups_for(&wanted);
        let count: usize = shown.iter().map(|(_, pages)| pages.len()).sum();
        let height = shown.len() as f32 * (GROUP + BEHIND) + count as f32 * PAGE;
        let area = ui.allocate(vec2(ui.available_width(), height.max(30.0)));
        // The bar for scrolling stands beside them.
        let area = rect(area.min.x, area.min.y, area.width() - 10.0, area.height());
        let mut top = area.min.y;
        let first = shown.first().map(|(_, pages)| pages[0].0);
        let mut chosen = first.filter(|_| entered && !wanted.is_empty());
        if !wanted.is_empty() {
            self.tell_pages(ui, &shown, count);
        }
        if shown.is_empty() {
            self.write(ui, area, self.say(Word::NothingFound), TextStyle::new(13.0), quiet);
        }
        for (group, pages) in shown {
            let place = self.turn(area, rect(area.min.x + 10.0, top, area.width() - 14.0, 24.0));
            let bold = TextStyle::new(12.0).weight(Weight::Bold).max_lines(1);
            self.write(ui, place, self.say(group), bold, quiet);
            top += GROUP;
            for (page, drawing, word) in pages {
                let place = self.turn(area, rect(area.min.x, top, area.width(), 34.0));
                let r = spot(ui, ("side", *word as usize), place, false);
                let above = BELOW.contains(&(self.settings.page, *page)) && wanted.is_empty();
                let is_now = self.settings.page == *page || above;
                is_a(ui, &r, Role::Tab, |node| node.selected(is_now));
                if is_now {
                    ui.painter().fill(place, 10.0, self.tint());
                }
                let sign = rect(place.min.x + 10.0, place.min.y + 5.0, 24.0, 24.0);
                show_drawing(ui, self.turn(place, sign), drawing);
                let text = rect(place.min.x + 44.0, place.min.y, place.width() - 50.0, 34.0);
                let style = TextStyle::new(13.5).max_lines(1);
                self.label(ui, self.turn(place, text), self.say(*word), style, color);
                if r.clicked {
                    chosen = Some(*page);
                }
                top += PAGE;
            }
            top += BEHIND;
        }
        if let Some(page) = chosen {
            self.turn_to(page);
        }
    }

    /// Rolls the side to the page that is open, once: whoever rolls it on looks for another one. Has to come
    /// before the roll.
    pub(super) fn reveal_page(&mut self, ui: &mut Ui, scroll: &Scroll, high: f32) {
        let page = self.settings.page;
        if !self.settings.search.trim().is_empty() {
            // What was found is another list, after which this one begins anew.
            self.settings.revealed = None;
            return;
        }
        if self.settings.revealed == Some(page) {
            return;
        }
        let (Some(top), whole) = self.top_of_page(page) else { return };
        let now = scroll.offset(ui).y;
        // Its neighbours are seen as well.
        let wanted = now.min(top - PAGE).max(top + 2.0 * PAGE - high).min(whole - high).max(0.0);
        // A side that is new does not know yet how long it is and stays at its beginning, so that this is
        // done until it is there.
        if (wanted - now).abs() < 0.5 {
            self.settings.revealed = Some(page);
        } else {
            scroll.scroll_to(ui, vec2(0.0, wanted));
        }
    }

    /// Where the row of a page is at the side, or that of the one above it, and how high all of them are.
    fn top_of_page(&self, page: Page) -> (Option<f32>, f32) {
        let page = BELOW.iter().find(|(below, _)| *below == page).map_or(page, |(_, above)| *above);
        let (mut found, mut top) = (None, 0.0);
        for (_, pages) in self.groups_for("") {
            top += GROUP;
            let index = pages.iter().position(|(known, ..)| *known == page);
            found = index.map(|index| top + PAGE * index as f32).or(found);
            top += PAGE * pages.len() as f32 + BEHIND;
        }
        (found, top)
    }

    /// How many pages were found, and which one the Enter key opens.
    fn tell_pages(&self, ui: &mut Ui, shown: &[(Word, Vec<&'static Entry>)], count: usize) {
        match shown.first() {
            Some((_, pages)) => {
                announce(ui, &format!("{}. {}: {count}", self.say(pages[0].2), self.say(Word::Results)));
            }
            None => announce(ui, self.say(Word::NothingFound)),
        }
    }

    /// The groups at the side, with the pages for what is searched.
    pub(super) fn groups_for(&self, wanted: &str) -> Vec<(Word, Vec<&'static Entry>)> {
        let is_below = |page: Page| BELOW.iter().any(|(below, _)| *below == page);
        // Many know the English name of a setting, whatever language they read.
        let names = |word: Word| [self.say(word), word.english()];
        let fits =
            |page: &Entry| self.is_page_for(page, wanted, names) && !(wanted.is_empty() && is_below(page.0));
        SECTIONS
            .iter()
            .map(|(group, pages)| (*group, pages.iter().filter(|page| fits(page)).collect::<Vec<_>>()))
            .filter(|(_, pages)| !pages.is_empty())
            .collect()
    }

    fn is_page_for<const N: usize>(
        &self,
        (page, _, word): &Entry,
        wanted: &str,
        names: impl Fn(Word) -> [&'static str; N],
    ) -> bool {
        let beside = BESIDE.iter().find(|(known, _)| known == page).map_or(&[][..], |(_, words)| words);
        let is_here = |about: &&About| about.places.iter().any(|place| place.page() == *page);
        let settings = abouts().filter(is_here).map(|about| &about.word);
        let mut words = std::iter::once(word).chain(beside).chain(settings);
        let fits = |word: Word| names(word).iter().any(|name| name.to_lowercase().contains(wanted));
        self.is_there(*word) && words.any(|word| self.is_there(*word) && fits(*word))
    }

    /// Whether this computer has what a page or a row with this name is for.
    pub(super) fn is_there(&self, word: Word) -> bool {
        (self.whole || !OF_THE_SYSTEM.contains(&word)) && self.has_gear(word)
    }

    pub(super) fn has_page(&self, page: Page) -> bool {
        let mut all = SECTIONS.iter().flat_map(|(_, pages)| pages.iter());
        all.any(|(known, _, word)| *known == page && self.is_there(*word))
    }

    /// The pages for the search of the start menu: the picture and the name of each.
    pub(in crate::shell) fn pages_for(&self, wanted: &str) -> Vec<Entry> {
        let all = SECTIONS.iter().flat_map(|(_, pages)| pages.iter());
        all.filter(|page| self.is_page_for(page, wanted, |word| [self.say(word)])).copied().collect()
    }
}
