//! What the menus have.

use plumora_deeds::{Archive, Tools};
use plumora_look::settings::FileOrder as Order;
use plumora_look::words::{Words, to_say};
use plumora_look::{Before, Choice, Item};

use crate::does::{Does, Which};
use crate::pane::View;

/// What there is to know for them.
pub struct Facts<'a> {
    pub words: &'a Words,
    pub view: View,
    pub count: usize,
    pub is_folder: bool,
    /// Only one is chosen, and it can be unpacked here.
    pub is_archive: bool,
    pub is_trash: bool,
    pub is_found: bool,
    /// There is a desktop folder, and it is not this one.
    pub has_desktop: bool,
    pub has_two_sides: bool,
    pub can_paste: bool,
    pub can_undo: bool,
    pub can_redo: bool,
    pub tools: &'a Tools,
    /// The names of the own ones.
    pub commands: &'a [String],
}

pub const ORDERS: [(Order, &str); 4] = [
    (Order::Name, to_say("Name")),
    (Order::Time, to_say("Last change")),
    (Order::Size, to_say("Size")),
    (Order::Kind, to_say("Kind")),
];

const ARCHIVES: [(Archive, &str); 5] = [
    (Archive::Zip, to_say("ZIP, for every computer")),
    (Archive::TarGz, "tar.gz"),
    (Archive::TarXz, to_say("tar.xz, small but slow")),
    (Archive::TarZst, to_say("tar.zst, small and fast")),
    (Archive::SevenZip, "7z"),
];

impl Facts<'_> {
    pub fn items(&self, which: Which) -> Vec<Item<Does>> {
        match which {
            Which::Main if self.is_trash => self.of_trash(),
            Which::Main if self.count > 0 => self.of_chosen(),
            Which::Main => self.of_ground(),
            Which::More => self.of_view(),
            Which::Sort => self.of_orders(),
            Which::Pack => {
                let can = ARCHIVES.iter().filter(|(kind, _)| self.tools.packs(*kind).is_some());
                let all = can.map(|(kind, text)| self.one(text, Does::Pack(*kind)));
                [self.back(to_say("Pack")), Item::Line].into_iter().chain(all).collect()
            }
            Which::Commands => {
                let all = self.commands.iter().enumerate();
                let all = all.map(|(at, name)| Item::choice(name.as_str(), Does::Command(at)));
                let edit = self.one(to_say("Change the commands"), Does::Commands);
                let head = [self.back(to_say("Own commands")), Item::Line];
                let line = (!self.commands.is_empty()).then_some(Item::Line);
                head.into_iter().chain(all).chain(line).chain([edit]).collect()
            }
        }
    }

    fn one(&self, text: &str, does: Does) -> Item<Does> {
        Item::choice(self.words.say(text), does)
    }

    fn more(&self, text: &str, which: Which) -> Item<Does> {
        Item::Choice(Choice { opens: true, ..plain(self.words.say(text), Does::Menu(which)) })
    }

    fn back(&self, text: &str) -> Item<Does> {
        Item::Choice(Choice { before: Some(Before::Back), ..plain(self.words.say(text), Does::Menu(Which::Main)) })
    }

    fn mark(&self, text: &str, before: Before, does: Does) -> Item<Does> {
        Item::Choice(Choice { before: Some(before), ..plain(self.words.say(text), does) })
    }

    fn of_trash(&self) -> Vec<Item<Does>> {
        let has = self.count > 0;
        vec![
            only_if(self.one(to_say("Put back"), Does::Restore), has),
            only_if(self.one(to_say("Delete for good"), Does::Erase), has),
            Item::Line,
            self.one(to_say("Empty the trash"), Does::EmptyTrash),
            self.one(to_say("Choose everything"), Does::All),
            Item::Line,
            self.more(to_say("Sort by"), Which::Sort),
            only_if(self.one(to_say("Properties"), Does::About), self.count == 1),
        ]
    }

    fn of_chosen(&self) -> Vec<Item<Does>> {
        let is_one = self.count == 1;
        let mut all = vec![self.one(to_say("Open"), Does::Open)];
        if is_one && self.is_folder {
            all.push(self.one(to_say("Open in a new tab"), Does::OpenInTab));
            all.push(self.one(to_say("Open beside this"), Does::OpenBeside));
        } else if !self.is_folder {
            all.push(self.one(to_say("Open with …"), Does::OpenWith));
        }
        if self.is_found && is_one {
            all.push(self.one(to_say("Open the folder it is in"), Does::ShowThere));
        }
        all.push(Item::Line);
        all.extend([self.one(to_say("Cut"), Does::Cut), self.one(to_say("Copy"), Does::Copy)]);
        all.push(self.one(to_say("Copy where it is"), Does::CopyPath));
        if self.has_two_sides {
            all.push(self.one(to_say("Copy to the other side"), Does::ToOther { moves: false }));
            all.push(self.one(to_say("Move to the other side"), Does::ToOther { moves: true }));
        }
        all.push(Item::Line);
        all.push(self.one(if is_one { to_say("Rename") } else { to_say("Rename all …") }, Does::Rename));
        if self.is_archive {
            all.push(self.one(to_say("Unpack here"), Does::Unpack));
        }
        if !self.is_found && ARCHIVES.iter().any(|(kind, _)| self.tools.packs(*kind).is_some()) {
            all.push(self.more(to_say("Pack"), Which::Pack));
        }
        if !self.is_folder {
            all.push(self.one(to_say("Send to a phone"), Does::Send));
        }
        if self.has_desktop {
            all.push(self.one(to_say("Put on the desktop"), Does::OnDesktop));
        }
        all.push(self.more(to_say("Own commands"), Which::Commands));
        all.extend([Item::Line, self.one(to_say("Move to the trash"), Does::Trash), Item::Line]);
        all.push(self.one(to_say("Properties"), Does::About));
        all
    }

    fn of_ground(&self) -> Vec<Item<Does>> {
        vec![
            self.one(to_say("New folder"), Does::NewFolder),
            self.one(to_say("New text file"), Does::NewFile),
            only_if(self.one(to_say("Paste"), Does::Paste), self.can_paste),
            Item::Line,
            only_if(self.one(to_say("Undo"), Does::Undo), self.can_undo),
            only_if(self.one(to_say("Redo"), Does::Redo), self.can_redo),
            Item::Line,
            self.one(to_say("Choose everything"), Does::All),
            self.more(to_say("Sort by"), Which::Sort),
            self.more(to_say("Own commands"), Which::Commands),
            self.one(to_say("Open a terminal here"), Does::Terminal),
            Item::Line,
            self.one(to_say("Properties"), Does::About),
        ]
    }

    fn of_view(&self) -> Vec<Item<Does>> {
        let check = |text, is, does| self.mark(text, Before::Check(is), does);
        vec![
            self.one(to_say("New window"), Does::Window),
            self.one(to_say("New tab"), Does::NewTab),
            Item::Line,
            check(to_say("Two sides"), self.has_two_sides, Does::TwoSides),
            check(to_say("Hidden files"), self.view.shows_hidden, Does::Hidden),
            check(to_say("Preview beside the files"), self.view.has_preview, Does::Aside),
            Item::Line,
            only_if(self.one(to_say("Undo"), Does::Undo), self.can_undo),
            only_if(self.one(to_say("Redo"), Does::Redo), self.can_redo),
            Item::Line,
            self.one(to_say("Connect to another computer"), Does::Connect),
            self.one(to_say("Get files from a phone"), Does::Receive),
            self.one(to_say("Change the commands"), Does::Commands),
        ]
    }

    fn of_orders(&self) -> Vec<Item<Does>> {
        let orders = ORDERS
            .iter()
            .map(|(order, text)| self.mark(text, Before::Radio(*order == self.view.order), Does::Sort(*order)));
        let turned = self.mark(to_say("The other way round"), Before::Check(self.view.is_turned), Does::Turn);
        let head = [self.back(to_say("Sort by")), Item::Line];
        head.into_iter().chain(orders).chain([Item::Line, turned]).collect()
    }
}

fn plain(text: &str, does: Does) -> Choice<Does> {
    Choice { text: text.into(), before: None, is_off: false, opens: false, does }
}

pub fn only_if(item: Item<Does>, can: bool) -> Item<Does> {
    match item {
        Item::Choice(choice) => Item::Choice(Choice { is_off: !can, ..choice }),
        line @ Item::Line => line,
    }
}
