//! The pages of the settings, so that a search finds them, and what can be chosen on each.

use plumora_look::Picture;
use plumora_look::picture;
use plumora_look::words::to_say;

pub struct Page {
    /// For `plumora settings`.
    pub name: &'static str,
    pub title: &'static str,
    pub icon: Picture,
}

pub const PAGES: [Page; 8] = [
    Page { name: "personalize", title: to_say("Personalize"), icon: picture!("icons", "palette") },
    Page { name: "bar", title: to_say("Bar"), icon: picture!("icons", "bar") },
    Page { name: "display", title: to_say("Display"), icon: picture!("icons", "display") },
    Page { name: "sound", title: to_say("Sound"), icon: picture!("icons", "sound") },
    Page { name: "network", title: to_say("Network"), icon: picture!("icons", "network") },
    Page { name: "power", title: to_say("Power"), icon: picture!("icons", "energy") },
    Page { name: "time", title: to_say("Date and time"), icon: picture!("icons", "clock") },
    Page { name: "about", title: to_say("About"), icon: picture!("icons", "computer") },
];

/// Something on a page.
pub struct Thing {
    /// The setting that it changes, if it is one of [`ALL`](plumora_look::settings::ALL).
    pub setting: &'static str,
    pub page: &'static str,
    pub title: &'static str,
    /// Other words for it, with spaces between them.
    pub words: &'static str,
}

const fn thing(setting: &'static str, page: &'static str, title: &'static str, words: &'static str) -> Thing {
    Thing { setting, page, title, words }
}

pub const THINGS: [Thing; 22] = [
    thing("look.dark", "personalize", to_say("Dark mode"), to_say("night light theme colors black")),
    thing("look.blur", "personalize", to_say("Blur behind panels"), to_say("transparent glass see through")),
    thing("look.wallpaper", "personalize", to_say("Wallpaper"), to_say("background picture desktop image")),
    thing("look.icons", "personalize", to_say("Icons"), to_say("icon theme symbols")),
    thing("bar.all", "bar", to_say("Place and size of the bar"), to_say("taskbar dock panel edge hide position")),
    thing("bar.programs", "bar", to_say("Programs on the bar"), to_say("pinned taskbar dock apps")),
    thing("bar.titles", "bar", to_say("Titles of windows on the bar"), to_say("names labels taskbar")),
    thing("bar.everywhere", "bar", to_say("Windows of all workspaces on the bar"), to_say("virtual desktops taskbar")),
    thing("bar.joins", "bar", to_say("Windows of a program as one button"), to_say("group combine taskbar")),
    thing("bar.seconds", "time", to_say("Seconds of the clock"), to_say("time bar")),
    thing("bar.date", "time", to_say("Date on the bar"), to_say("day calendar clock")),
    thing("bar.percent", "power", to_say("Battery in percent"), to_say("charge number bar")),
    thing("menu.favorites", "bar", to_say("Favorites of the start menu"), to_say("pinned apps launcher")),
    thing("time.hours", "time", to_say("12 or 24 hours"), to_say("clock format am pm")),
    thing("", "display", to_say("Brightness"), to_say("screen light darker brighter")),
    thing("", "sound", to_say("Volume"), to_say("loud quiet mute audio")),
    thing("", "sound", to_say("Speakers and headphones"), to_say("output audio device")),
    thing("", "sound", to_say("Microphone"), to_say("input audio recording mute")),
    thing("", "network", to_say("Wi-Fi"), to_say("wireless wlan internet connection password")),
    thing("", "network", to_say("VPN"), to_say("tunnel private network")),
    thing("", "power", to_say("Energy mode"), to_say("battery saver performance fast power plan")),
    thing("", "about", to_say("About this computer"), to_say("version system memory processor information")),
];

pub fn called(name: &str) -> Option<&'static Page> {
    static ALL: [Page; 8] = PAGES;
    ALL.iter().find(|page| page.name == name)
}

#[cfg(test)]
mod tests {
    use plumora_look::settings::ALL;

    use super::{THINGS, called};

    #[test]
    fn every_setting_is_found_on_a_page() {
        for setting in ALL {
            assert!(THINGS.iter().any(|thing| thing.setting == setting.name()), "{}", setting.name());
        }
        for thing in &THINGS {
            assert!(called(thing.page).is_some(), "{}", thing.title);
            assert!(thing.setting.is_empty() || ALL.iter().any(|it| it.name() == thing.setting), "{}", thing.setting);
        }
        assert!(called("nothing").is_none());
    }
}
