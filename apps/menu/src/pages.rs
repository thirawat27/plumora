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

pub const PAGES: [Page; 23] = [
    Page { name: "personalize", title: to_say("Personalize"), icon: picture!("icons", "palette") },
    Page { name: "bar", title: to_say("Bar"), icon: picture!("icons", "bar") },
    Page { name: "windows", title: to_say("Windows"), icon: picture!("icons", "windows-arranged") },
    Page { name: "access", title: to_say("Easier to use"), icon: picture!("icons", "accessibility") },
    Page { name: "display", title: to_say("Display"), icon: picture!("icons", "display") },
    Page { name: "sound", title: to_say("Sound"), icon: picture!("icons", "sound") },
    Page { name: "mouse", title: to_say("Mouse and touchpad"), icon: picture!("icons", "mouse") },
    Page { name: "keyboard", title: to_say("Keyboard"), icon: picture!("icons", "keyboard") },
    Page { name: "shortcuts", title: to_say("Shortcuts"), icon: picture!("icons", "shortcuts") },
    Page { name: "network", title: to_say("Network"), icon: picture!("icons", "network") },
    Page { name: "bluetooth", title: to_say("Bluetooth"), icon: picture!("icons", "bluetooth") },
    Page { name: "printers", title: to_say("Printers"), icon: picture!("icons", "printer") },
    Page { name: "power", title: to_say("Power"), icon: picture!("icons", "energy") },
    Page { name: "programs", title: to_say("Usual programs"), icon: picture!("icons", "program") },
    Page { name: "startup", title: to_say("Programs at the login"), icon: picture!("icons", "startup") },
    Page { name: "notices", title: to_say("Notifications"), icon: picture!("icons", "message") },
    Page { name: "people", title: to_say("People"), icon: picture!("icons", "users") },
    Page { name: "privacy", title: to_say("Privacy and security"), icon: picture!("icons", "security") },
    Page { name: "time", title: to_say("Date and time"), icon: picture!("icons", "clock") },
    Page { name: "language", title: to_say("Language and region"), icon: picture!("icons", "language") },
    Page { name: "storage", title: to_say("Storage"), icon: picture!("icons", "disk") },
    Page { name: "problems", title: to_say("Problems"), icon: picture!("icons", "warning") },
    Page { name: "about", title: to_say("About"), icon: picture!("icons", "computer") },
];

/// Something on a page.
pub struct Thing {
    /// The settings that it changes, if they are among [`ALL`](plumora_look::settings::ALL), with spaces between them.
    pub setting: &'static str,
    pub page: &'static str,
    pub title: &'static str,
    /// Other words for it, if there are any.
    pub words: &'static str,
}

const fn thing(setting: &'static str, page: &'static str, title: &'static str, words: &'static str) -> Thing {
    Thing { setting, page, title, words }
}

pub const THINGS: [Thing; 178] = [
    thing("look.dark", "personalize", to_say("Dark mode"), to_say("night light theme colors black")),
    thing("look.blur", "personalize", to_say("Blur behind panels"), to_say("transparent glass see through")),
    thing(
        "look.simple",
        "personalize",
        to_say("Draw less, for slow computers"),
        to_say("fast performance old light lag effects"),
    ),
    thing("look.wallpaper", "personalize", to_say("Wallpaper"), to_say("background picture desktop image")),
    thing("look.icons", "personalize", to_say("Icons"), to_say("icon theme symbols")),
    thing("look.font", "personalize", to_say("Font"), to_say("letters typeface text")),
    thing("look.programs", "personalize", to_say("Programs look like the desktop"), to_say("gtk qt theme style apps")),
    thing("", "personalize", to_say("The look as a file"), to_say("theme save open share export import")),
    thing("desktop.icons", "personalize", to_say("Files on the desktop"), to_say("desktop icons folder show hide")),
    thing("desktop.clock", "personalize", to_say("Clock on the desktop"), to_say("time date widget wallpaper")),
    thing(
        "desktop.things",
        "personalize",
        to_say("Things on the desktop"),
        to_say("widgets calendar notes music processor memory events"),
    ),
    thing(
        "shelf.edge",
        "personalize",
        to_say("Shelf for files, pictures and texts"),
        to_say("drag and drop tray hold temporary collect"),
    ),
    thing("bar.all", "bar", to_say("Place and size of the bar"), to_say("taskbar dock panel edge hide position")),
    thing("bar.programs", "bar", to_say("Programs on the bar"), to_say("pinned taskbar dock apps")),
    thing("bar.titles", "bar", to_say("Titles of windows on the bar"), to_say("names labels taskbar")),
    thing("bar.everywhere", "bar", to_say("Windows of all workspaces on the bar"), to_say("virtual desktops taskbar")),
    thing("bar.joins", "bar", to_say("Windows of a program as one button"), to_say("group combine taskbar")),
    thing("bar.seconds", "time", to_say("Seconds of the clock"), to_say("time bar")),
    thing("bar.date", "time", to_say("Date on the bar"), to_say("day calendar clock")),
    thing("bar.event", "time", to_say("Next event on the bar"), to_say("calendar appointment clock")),
    thing("bar.percent", "power", to_say("Battery in percent"), to_say("charge number bar")),
    thing(
        "power.before_events",
        "power",
        to_say("Say when the battery will not last for an event"),
        to_say("charge calendar meeting warning empty plug"),
    ),
    thing("menu.favorites", "bar", to_say("Favorites of the start menu"), to_say("pinned apps launcher")),
    thing("alarms.all", "time", to_say("Alarms"), to_say("alarm clock wake up ring morning")),
    thing("alarms.later", "time", to_say("Alarms ring again after"), to_say("alarm snooze later minutes")),
    thing(
        "",
        "time",
        to_say("Calendars on the internet"),
        to_say("caldav nextcloud icloud fastmail account sync events"),
    ),
    thing("screen_time.count", "display", to_say("Screen time"), to_say("usage how long today programs health")),
    thing(
        "screen_time.break",
        "display",
        to_say("Remind of a break after"),
        to_say("screen time rest eyes health minutes"),
    ),
    thing("time.hours", "time", to_say("12 or 24 hours"), to_say("clock format am pm")),
    thing(
        "time.second_calendar",
        "time",
        to_say("Second calendar"),
        to_say("lunar moon chinese thai buddhist holy days islamic hijri"),
    ),
    thing("", "display", to_say("Brightness"), to_say("screen light darker brighter")),
    thing("", "sound", to_say("Volume"), to_say("loud quiet mute audio")),
    thing("", "sound", to_say("Speakers and headphones"), to_say("output audio device")),
    thing("sound.events", "sound", to_say("Sounds of the desktop"), to_say("message notification charger beep")),
    thing("", "sound", to_say("Microphone"), to_say("input audio recording mute")),
    thing("", "network", to_say("Wi-Fi"), to_say("wireless wlan internet connection password")),
    thing(
        "network.places",
        "network",
        to_say("What changes in your networks"),
        to_say("office home place wi-fi location profile mute printer automatic"),
    ),
    thing("", "network", to_say("Airplane mode"), to_say("flight radio off wireless bluetooth")),
    thing("", "network", to_say("VPN"), to_say("tunnel private network")),
    thing("", "power", to_say("Energy mode"), to_say("battery saver performance fast power plan")),
    thing("", "about", to_say("About this computer"), to_say("version system memory processor information")),
    thing(
        "",
        "about",
        to_say("What you have chosen as a file"),
        to_say("move new computer backup export import transfer migrate"),
    ),
    thing("look.accent", "personalize", to_say("Accent color"), ""),
    thing("look.contrast", "access", to_say("More contrast"), ""),
    thing("look.still", "access", to_say("Nothing moves by itself"), to_say("animations motion effects")),
    thing(
        "keyboard.one_by_one",
        "access",
        to_say("Press Shift, Ctrl and Alt one after the other"),
        to_say("sticky keys"),
    ),
    thing("keyboard.slow", "access", to_say("Keys count only when they are held"), ""),
    thing("keyboard.bounce", "access", to_say("Do not count a key twice"), ""),
    thing("keyboard.pointer", "access", to_say("Move the pointer with the numbers"), ""),
    thing("keyboard.five_shifts", "access", to_say("Five taps of Shift switch that on and off"), to_say("sticky keys")),
    thing("keyboard.pointer_speed", "access", to_say("How fast the numbers move it"), to_say("mouse keys numpad")),
    thing("mouse.rest_click", "access", to_say("Click when the pointer rests"), ""),
    thing(
        "access.reader",
        "access",
        to_say("Read the screen aloud"),
        to_say("screen reader orca speech blind voice narrator"),
    ),
    thing(
        "access.zoom_step access.zoom_lens access.zoom_smooth",
        "access",
        to_say("Magnifier"),
        to_say("zoom larger screen lens"),
    ),
    thing(
        "access.screen_keys",
        "access",
        to_say("Keyboard on the screen"),
        to_say("virtual keyboard osk touch type fingers"),
    ),
    thing("access.tablet", "access", to_say("Tablet mode"), to_say("touch fingers 2-in-1 convertible")),
    thing("windows.gap", "windows", to_say("Room around windows"), ""),
    thing("windows.corners", "windows", to_say("Round corners"), ""),
    thing("windows.shadows", "windows", to_say("Shadows"), ""),
    thing("windows.follow", "windows", to_say("Use the window below the pointer"), ""),
    thing("windows.raise", "windows", to_say("Bring it to the front too"), ""),
    thing("windows.place", "windows", to_say("New windows open"), to_say("placement position center")),
    thing("windows.remember", "windows", to_say("Open windows where they were the last time"), ""),
    thing("windows.tearing", "windows", to_say("Games show each picture at once"), ""),
    thing("windows.switcher", "windows", to_say("Alt+Tab shows"), ""),
    thing("windows.double_click", "windows", to_say("A double click"), to_say("title bar titlebar maximize shade")),
    thing("windows.middle_click", "windows", to_say("The middle button"), to_say("title bar titlebar")),
    thing("windows.right_click", "windows", to_say("The right button"), to_say("title bar titlebar")),
    thing(
        "windows.wheel_rolls",
        "windows",
        to_say("The wheel rolls the window up and down"),
        to_say("shade title bar"),
    ),
    thing("windows.buttons", "windows", to_say("Where the buttons are"), to_say("title bar left right close")),
    thing(
        "windows.hide_button windows.fill_button",
        "windows",
        to_say("Titles of windows"),
        to_say("title bar buttons minimize maximize"),
    ),
    thing("windows.spaces", "windows", to_say("Workspaces"), to_say("virtual desktops")),
    thing(
        "windows.own_spaces",
        "windows",
        to_say("Workspaces come and go by themselves"),
        to_say("virtual desktops dynamic automatic"),
    ),
    thing("windows.space_names", "windows", to_say("Names of the workspaces"), to_say("virtual desktops rename")),
    thing(
        "windows.top_left windows.top_right windows.bottom_left windows.bottom_right",
        "windows",
        to_say("Corners of the screen"),
        "",
    ),
    thing(
        "notices.quiet notices.quiet_hours notices.quiet_from notices.quiet_until notices.quiet_shown",
        "notices",
        to_say("Do not disturb"),
        to_say("silent focus messages quiet hours"),
    ),
    thing("notices.corner", "notices", to_say("Where they pop up"), to_say("messages popups banners")),
    thing("notices.seconds", "notices", to_say("How long they stay"), to_say("messages popups banners")),
    thing("notices.fullscreen", "notices", to_say("Also over a window that fills the screen"), ""),
    thing("notices.programs", "notices", to_say("Programs with notifications"), to_say("messages popups banners")),
    thing("screens.all", "display", to_say("Screens"), to_say("resolution refresh rate scale zoom rotate")),
    thing("", "display", to_say("HDR"), to_say("high dynamic range bright colors")),
    thing("", "display", to_say("Color profile"), to_say("icc calibration colors measured")),
    thing(
        "screens.night screens.night_from screens.night_until screens.night_warmth",
        "display",
        to_say("Warmer light for the night"),
        to_say("blue light filter"),
    ),
    thing("mouse.speed touchpad.speed", "mouse", to_say("Speed of the pointer"), ""),
    thing("mouse.scroll touchpad.scroll", "mouse", to_say("How far it scrolls"), ""),
    thing(
        "mouse.natural touchpad.natural",
        "mouse",
        to_say("Move the page and not the view"),
        to_say("scroll direction"),
    ),
    thing("mouse.left_handed touchpad.left_handed", "mouse", to_say("For the left hand"), ""),
    thing("mouse.even", "mouse", to_say("Always as fast as the hand"), ""),
    thing("mouse.angle", "mouse", to_say("Turned in the hand"), to_say("angle degrees trackball")),
    thing("mouse.middle", "mouse", to_say("Both buttons are the middle one"), ""),
    thing("mouse.paste", "mouse", to_say("The middle button writes what is marked"), ""),
    thing("pointer.size", "mouse", to_say("Size of the pointer"), ""),
    thing("pointer.theme", "mouse", to_say("Look of the pointer"), ""),
    thing("pointer.hide_typing", "mouse", to_say("Hide it while you type"), ""),
    thing("pointer.hide_after", "mouse", to_say("Hide it when nobody moves it"), to_say("cursor pointer idle")),
    thing(
        "mouse.scroll_button mouse.scroll_lock",
        "mouse",
        to_say("Hold a button and move to scroll"),
        to_say("trackball trackpoint wheel"),
    ),
    thing("touchpad.even", "mouse", to_say("Always as fast as the hand"), to_say("acceleration touchpad")),
    thing("touchpad.scroll_way", "mouse", to_say("Scroll with"), to_say("edge scrolling touchpad")),
    thing(
        "touchpad.click touchpad.tap_order",
        "mouse",
        to_say("The right button when you press it down"),
        to_say("click areas clickfinger touchpad middle"),
    ),
    thing("touchpad.drag_lock", "mouse", to_say("Lift the finger while you drag"), to_say("drag lock touchpad")),
    thing("touchpad.drag_fingers", "mouse", to_say("Drag without a tap"), to_say("three finger drag touchpad")),
    thing("touchpad.rest", "mouse", to_say("Switch the touchpad off"), to_say("disable touchpad external mouse")),
    thing(
        "touchpad.three_left touchpad.three_right touchpad.three_up touchpad.three_down",
        "mouse",
        to_say("Swipes with three fingers"),
        to_say("gestures touchpad"),
    ),
    thing(
        "touchpad.four_left touchpad.four_right touchpad.four_up touchpad.four_down",
        "mouse",
        to_say("Swipes with four fingers"),
        to_say("gestures touchpad"),
    ),
    thing("pen.all", "mouse", to_say("Pen"), to_say("stylus drawing tablet wacom")),
    thing("touchpad.tap", "mouse", to_say("Tap to click"), ""),
    thing("touchpad.drag", "mouse", to_say("Tap and drag"), ""),
    thing("touchpad.typing", "mouse", to_say("Rest while you type"), ""),
    thing("keyboard.layouts", "keyboard", to_say("Languages of the keyboard"), to_say("layout input typing")),
    thing("keyboard.by_window", "keyboard", to_say("Each window keeps its own language"), ""),
    thing("keyboard.caps", "keyboard", to_say("Caps Lock is"), ""),
    thing("keyboard.repeat", "keyboard", to_say("How fast a held key repeats"), ""),
    thing("keyboard.delay", "keyboard", to_say("Wait before it repeats"), ""),
    thing("keyboard.numbers", "keyboard", to_say("Numbers at the right side are on after the login"), ""),
    thing(
        "",
        "shortcuts",
        to_say("Hands that know another desktop"),
        to_say("windows macos gnome i3 sway layout switch from"),
    ),
    thing("keyboard.keys", "shortcuts", to_say("Keys for a program"), to_say("hotkeys")),
    thing("shot.folder", "shortcuts", to_say("Folder for pictures of the screen"), to_say("screenshot save print")),
    thing("shot.pointer", "shortcuts", to_say("The pointer is in pictures of the screen"), to_say("screenshot cursor")),
    thing("shot.copy", "shortcuts", to_say("Saved ones can be pasted, too"), to_say("screenshot clipboard copy")),
    thing("video.folder", "shortcuts", to_say("Folder for videos of the screen"), to_say("recording record film save")),
    thing(
        "video.sound",
        "shortcuts",
        to_say("Videos have what the computer plays in them"),
        to_say("recording record audio"),
    ),
    thing(
        "video.microphone",
        "shortcuts",
        to_say("Videos have the microphone in them"),
        to_say("recording record voice"),
    ),
    thing(
        "video.pointer",
        "shortcuts",
        to_say("The pointer is in videos of the screen"),
        to_say("recording record cursor"),
    ),
    thing("video.rate", "shortcuts", to_say("Frames in a second"), to_say("recording record fps frames smooth")),
    thing("video.quality", "shortcuts", to_say("Quality of videos"), to_say("recording record bitrate sharp")),
    thing("video.size", "shortcuts", to_say("Size of videos"), to_say("recording record resolution 1080p 720p")),
    thing(
        "video.files",
        "shortcuts",
        to_say("Kind of the files with videos"),
        to_say("recording record mp4 webm format"),
    ),
    thing(
        "video.after",
        "shortcuts",
        to_say("Time to get ready for a video"),
        to_say("recording record countdown timer"),
    ),
    thing("language.desktop", "language", to_say("Language"), ""),
    thing("language.formats", "language", to_say("Dates, numbers and money as in"), ""),
    thing("", "time", to_say("Time zone"), ""),
    thing("", "startup", to_say("Programs at the login"), to_say("autostart")),
    thing("", "programs", to_say("Usual programs"), to_say("default apps")),
    thing("programs.sets", "programs", to_say("Sets of programs"), to_say("group of apps open together session")),
    thing("", "programs", to_say("Sets of work"), to_say("switch activity save session workspace")),
    thing("", "programs", to_say("Kinds of files"), to_say("open with file types")),
    thing(
        "files.list files.order files.turned files.hidden files.preview",
        "programs",
        to_say("How folders look"),
        to_say("files folders hidden list sort order preview"),
    ),
    thing("", "programs", to_say("Programs in the start menu"), to_say("hide rename edit command launcher")),
    thing("", "network", to_say("Hidden network"), to_say("wifi wireless ssid name join")),
    thing("", "network", to_say("Join with a code"), to_say("wifi wireless qr scan camera picture zbar")),
    thing("", "network", to_say("Hotspot"), to_say("share internet tethering")),
    thing("", "printers", to_say("Add a printer"), to_say("print paper")),
    thing(
        "",
        "printers",
        to_say("Add a printer that Windows shares"),
        to_say("print paper windows samba smb network shared"),
    ),
    thing("", "people", to_say("User account"), to_say("name password login")),
    thing("", "people", to_say("Fingerprints"), to_say("finger touch reader login")),
    thing("", "people", to_say("Security keys"), to_say("usb fido passkey yubikey token unlock")),
    thing("", "people", to_say("Picture of the account"), to_say("photo face avatar")),
    thing("", "people", to_say("Add a person"), to_say("new user account")),
    thing("", "privacy", to_say("Firewall"), to_say("security network protection")),
    thing("", "privacy", to_say("In use now"), to_say("camera microphone webcam spy")),
    thing(
        "",
        "privacy",
        to_say("What programs may do"),
        to_say("permission rights camera microphone location flatpak"),
    ),
    thing("", "privacy", to_say("Programs in the background"), to_say("flatpak running without window")),
    thing("", "privacy", to_say("Thunderbolt and USB4"), to_say("dock cable security devices")),
    thing("", "bluetooth", to_say("Phones and other computers"), to_say("android iphone kde connect mobile ring")),
    thing("", "privacy", to_say("What the computer remembers"), to_say("history recent files clear")),
    thing("clipboard.most", "privacy", to_say("What you have copied"), to_say("clipboard history paste")),
    thing("lock.after", "privacy", to_say("Lock the screens after"), to_say("lock screen password away minutes")),
    thing("lock.grace", "privacy", to_say("Without a password for"), to_say("lock screen seconds")),
    thing(
        "lock.sleep",
        "privacy",
        to_say("Lock the screens before the computer sleeps"),
        to_say("lock screen password"),
    ),
    thing("lock.notices", "privacy", to_say("New notifications on locked screens"), to_say("lock screen messages")),
    thing("power.awake", "power", to_say("Stay awake"), to_say("caffeine presentation film idle sleep")),
    thing("power.screens_off", "power", to_say("Screens off after"), to_say("display blank energy minutes")),
    thing("power.sleep_plugged_in", "power", to_say("Sleep after"), to_say("suspend idle energy minutes")),
    thing("power.sleep_on_battery", "power", to_say("Sleep on battery after"), to_say("suspend idle energy minutes")),
    thing(
        "power.sleep_deep",
        "power",
        to_say("Hibernate when the battery is nearly empty"),
        to_say("suspend disk low charge"),
    ),
    thing("power.lid", "power", to_say("Sleep when the lid is closed"), to_say("laptop suspend close")),
    thing("power.button", "power", to_say("Power button"), to_say("shut down key off")),
    thing(
        "clean.trash",
        "storage",
        to_say("Empty the trash of what is older than"),
        to_say("clean up delete old bin days"),
    ),
    thing(
        "clean.downloads",
        "storage",
        to_say("Put downloads into the trash after"),
        to_say("clean up delete old bin days"),
    ),
    thing(
        "clean.kept",
        "storage",
        to_say("Forget what programs keep to be faster after"),
        to_say("clean up cache temporary days"),
    ),
    thing("", "problems", to_say("The computer is slow"), to_say("slow lag hangs hot fan disk full help wrong")),
    thing("", "problems", to_say("There is no internet"), to_say("no internet offline wi-fi network help wrong")),
    thing("", "problems", to_say("There is no sound"), to_say("no sound silent mute speakers headphones help wrong")),
    thing("", "problems", to_say("The battery empties fast"), to_say("battery drains charge short help wrong")),
    thing("", "storage", to_say("What needs the most now"), to_say("slow busy memory processor programs")),
    thing("", "storage", to_say("Disks"), to_say("free space full")),
    thing(
        "crashes.tell",
        "problems",
        to_say("Tell when a program ends by itself"),
        to_say("crash crashes error broken closed report"),
    ),
];

pub fn called(name: &str) -> Option<&'static Page> {
    static ALL: [Page; 23] = PAGES;
    ALL.iter().find(|page| page.name == name)
}

#[cfg(test)]
mod tests {
    use plumora_look::settings::ALL;

    use super::{PAGES, THINGS, called};

    #[test]
    fn every_setting_is_found_on_a_page() {
        let names = || THINGS.iter().flat_map(|thing| thing.setting.split_whitespace());
        for setting in ALL {
            assert!(names().any(|name| name == setting.name()), "{}", setting.name());
        }
        for thing in &THINGS {
            assert!(called(thing.page).is_some(), "{}", thing.title);
        }
        for name in names() {
            assert!(ALL.iter().any(|it| it.name() == name), "{name}");
        }
        assert!(called("nothing").is_none());
    }

    #[test]
    fn the_settings_have_the_same_pages() {
        let text = include_str!("../../settings/src/pages.rs");
        let table = text.split_once("PAGES: [Page;").and_then(|(_, rest)| rest.split_once("\n];")).unwrap().0;
        let after = |mark| table.split(mark).skip(1).filter_map(|rest| rest.split('"').next()).collect::<Vec<_>>();
        let (names, titles): (Vec<_>, Vec<_>) = PAGES.iter().map(|page| (page.name, page.title)).unzip();
        assert_eq!((after("name: \""), after("title: to_say(\"")), (names, titles));
    }
}
