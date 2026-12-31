//! The menu of a window, which its title or a key asks for.

use std::time::Instant;

use alovira::{Id, Rect, Ui, Vec2, rect, vec2};
use plumora_look::surface::{
    Area, Can, Depth, Edges, Keys, Layer, Look, MenuWanted, Part, Screen, ScreenId, Side, Window, Wish,
};
use plumora_look::words::{Words, to_say};
use plumora_look::{Answer, Before, Choice, Desktop, Item, Menu, space_name};

pub const NAME: &str = "plumora-window-menu";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Main,
    Parts,
    Spaces,
    Screens,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Does {
    Wish(Wish),
    Open(Page),
}

#[derive(Default)]
pub struct WindowMenu {
    open: Option<Open>,
    closed: Option<Instant>,
}

struct Open {
    wanted: MenuWanted,
    /// Made when there is something to draw on.
    menu: Option<Menu<Does>>,
}

impl WindowMenu {
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    pub fn closed(&self) -> Option<Instant> {
        self.closed
    }

    pub fn close(&mut self) {
        self.closed = self.open.take().map(|_| Instant::now()).or(self.closed);
    }

    /// The same key closes it.
    pub fn ask(&mut self, wanted: MenuWanted) {
        if self.open.as_ref().is_some_and(|open| open.wanted == wanted) {
            return self.close();
        }
        self.open = Some(Open { wanted, menu: None });
    }

    pub fn layers(&self) -> Vec<Layer> {
        self.open.iter().map(|open| layer(open.wanted.screen)).collect()
    }

    pub fn draw(&mut self, ui: &mut Ui, desktop: &mut Desktop) -> Look {
        let nothing = Look { input: Some(Vec::new()), blurred: Vec::new() };
        let Some(open) = &mut self.open else { return nothing };
        let (all, wanted) = (ui.area(), open.wanted);
        let Some(window) = desktop.windows.iter().find(|window| window.id == wanted.window).cloned() else {
            self.close();
            return nothing;
        };
        let here = desktop.spaces.iter().filter(|space| space.screen == wanted.screen);
        let spaces: Vec<String> = here.map(|space| space_name(space, &desktop.words)).collect();
        let list = |page| items(page, &window, &spaces, &desktop.screens, &desktop.words);
        let menu = open.menu.get_or_insert_with(|| {
            let around = rect(wanted.at.0 as f32, wanted.at.1 as f32, 0.0, 0.0);
            Menu::new(ui, (&layer(wanted.screen), Side::Below), around, list(Page::Main))
        });
        let is_mirrored = desktop.words.is_from_right();
        let (wide, high) = menu.popup().size;
        let at = vec2(wanted.at.0 as f32, wanted.at.1 as f32);
        let place = beside(all, at, vec2(wide as f32, high as f32), is_mirrored);
        let (look, answer) = ui.at(Id::new("menu of a window"), place, |ui| menu.draw(ui, is_mirrored)).inner;
        let input = &ui.ctx.input;
        let is_outside =
            (input.pressed || input.secondary_clicked) && input.pointer.is_some_and(|pointer| !place.contains(pointer));
        match answer {
            Answer::Open if is_outside => self.close(),
            Answer::Open => {}
            Answer::Closed => self.close(),
            Answer::Chosen(Does::Open(page)) => {
                menu.fill(ui, list(page));
                ui.ctx.request_repaint();
            }
            Answer::Chosen(Does::Wish(wish)) => {
                desktop.wish(wanted.window, wish);
                self.close();
            }
        }
        let whole = Area::new(0, 0, all.width().round() as i32, all.height().round() as i32);
        Look { input: Some(vec![whole]), blurred: look.blurred }
    }
}

fn layer(screen: ScreenId) -> Layer {
    Layer {
        name: NAME,
        screen,
        depth: Depth::Overlay,
        edges: Edges { top: true, bottom: true, left: true, right: true },
        size: (0, 0),
        // The place is counted from the corner of the screen, also where a bar is.
        keeps: -1,
        keys: Keys::Always,
    }
}

/// From this place on towards the end of a line, and so that all of it is on the screen.
fn beside(all: Rect, at: Vec2, size: Vec2, is_mirrored: bool) -> Rect {
    // Its shadow lies around it.
    const SHADOW: f32 = 8.0;
    let left = if is_mirrored { at.x - size.x + SHADOW } else { at.x - SHADOW };
    let left = left.min(all.max.x - size.x).max(all.min.x);
    let top = (at.y - SHADOW).min(all.max.y - size.y).max(all.min.y);
    rect(left.round(), top.round(), size.x, size.y)
}

/// `spaces` is what the workspaces of its screen are called.
fn items(page: Page, window: &Window, spaces: &[String], screens: &[Screen], words: &Words) -> Vec<Item<Does>> {
    let choice = |text: &str, wish| Item::choice(words.say(text), Does::Wish(wish));
    let check = |text: &str, is_on, wish: fn(bool) -> Wish| {
        let before = Some(Before::Check(is_on));
        Item::Choice(Choice {
            text: words.say(text).into(),
            before,
            is_off: false,
            opens: false,
            does: Does::Wish(wish(!is_on)),
        })
    };
    let opens = |text: &str, page| {
        let (text, does) = (words.say(text).into(), Does::Open(page));
        Item::Choice(Choice { text, before: None, is_off: false, opens: true, does })
    };
    let back = |page: &str| {
        let (text, does) = (words.say(page).into(), Does::Open(Page::Main));
        Item::Choice(Choice { text, before: Some(Before::Back), is_off: false, opens: false, does })
    };
    let others = || screens.iter().filter(|screen| screen.name != window.screen);
    let Can { resize, roll, loosen } = window.can;
    match page {
        Page::Main => {
            let mut items = Vec::new();
            if resize {
                let text = if window.filled { "As before" } else { "Maximize" };
                items.push(choice(text, Wish::Fill(!window.filled)));
            }
            items.push(choice("Minimize", Wish::Hide));
            items.push(choice("Move with the arrows", Wish::Move));
            if resize {
                items.push(choice("Change the size with the arrows", Wish::Resize));
            }
            items.push(Item::Line);
            if resize {
                items.push(check(to_say("The whole screen, without bars"), window.fullscreen, Wish::Fullscreen));
            }
            items.push(check("Keep on top", window.on_top, Wish::OnTop));
            items.push(check("Show on all workspaces", window.everywhere, Wish::Everywhere));
            if roll {
                items.push(check(to_say("Only the title"), window.rolled, Wish::Roll));
            }
            items.push(check("Put the window aside", window.aside, Wish::Aside));
            if loosen {
                items.push(check(to_say("Leave it where I put it"), window.loose, Wish::Loose));
            }
            items.push(Item::Line);
            // One that is arranged with the others has its place from them.
            if resize && (!loosen || window.loose) {
                items.push(opens(to_say("Part of the screen"), Page::Parts));
            }
            if spaces.len() > 1 {
                items.push(opens(to_say("To another workspace"), Page::Spaces));
            }
            if others().next().is_some() {
                items.push(opens(to_say("To another screen"), Page::Screens));
            }
            if !matches!(items.last(), Some(Item::Line)) {
                items.push(Item::Line);
            }
            items.push(choice("Close", Wish::Close));
            items
        }
        Page::Parts => {
            let all = [
                ("Left half", Part::Left),
                ("Right half", Part::Right),
                (to_say("Upper half"), Part::Top),
                (to_say("Lower half"), Part::Bottom),
                (to_say("Quarter at the top left"), Part::TopLeft),
                (to_say("Quarter at the top right"), Part::TopRight),
                (to_say("Quarter at the bottom left"), Part::BottomLeft),
                (to_say("Quarter at the bottom right"), Part::BottomRight),
            ];
            let parts = all.into_iter().map(|(text, part)| choice(text, Wish::Take(part)));
            [back("Part of the screen"), Item::Line].into_iter().chain(parts).collect()
        }
        Page::Spaces => {
            let one = |(number, text): (u32, &String)| {
                let is_here = window.space == number && !window.everywhere;
                Item::Choice(Choice {
                    text: text.clone(),
                    before: Some(Before::Radio(is_here)),
                    is_off: false,
                    opens: false,
                    does: Does::Wish(Wish::ToSpace(number)),
                })
            };
            [back("To another workspace"), Item::Line].into_iter().chain((1..).zip(spaces).map(one)).collect()
        }
        Page::Screens => {
            let one = |screen: &Screen| Item::choice(screen.name.clone(), Does::Wish(Wish::ToScreen(screen.id)));
            [back("To another screen"), Item::Line].into_iter().chain(others().map(one)).collect()
        }
    }
}

#[cfg(test)]
mod tests {
    use alovira::{rect, vec2};
    use plumora_look::surface::{Can, Screen, ScreenId, Window, Wish};
    use plumora_look::words::{Language, Words};
    use plumora_look::{Choice, Item};

    use super::{Does, Page, beside, items};

    fn texts(page: Page, window: &Window, spaces: u32, screens: &[Screen]) -> Vec<String> {
        let words = Words::of(Language::from_locale("C"));
        let text = |item: Item<Does>| match item {
            Item::Choice(Choice { text, .. }) => text,
            Item::Line => "-".into(),
        };
        let spaces: Vec<String> = (1..=spaces).map(|number| format!("Workspace {number}")).collect();
        items(page, window, &spaces, screens, &words).into_iter().map(text).collect()
    }

    fn screen(name: &str) -> Screen {
        Screen { id: ScreenId::default(), name: name.into(), size: None }
    }

    #[test]
    fn only_what_can_be_done_is_there() {
        let mut window = Window { screen: "DP-1".into(), space: 1, ..Window::default() };
        let least = texts(Page::Main, &window, 1, &[screen("DP-1")]);
        assert_eq!(
            least,
            [
                "Minimize",
                "Move with the arrows",
                "-",
                "Keep on top",
                "Show on all workspaces",
                "Put the window aside",
                "-",
                "Close",
            ]
        );
        window.can = Can { resize: true, roll: true, loosen: true };
        let all = texts(Page::Main, &window, 4, &[screen("DP-1"), screen("DP-2")]);
        for there in ["Maximize", "Only the title", "Leave it where I put it", "To another screen"] {
            assert!(all.iter().any(|text| text == there), "{there}");
        }
        assert!(!all.iter().any(|text| text == "Part of the screen"));
        window.loose = true;
        assert!(texts(Page::Main, &window, 4, &[]).iter().any(|text| text == "Part of the screen"));
        window.filled = true;
        assert_eq!(texts(Page::Main, &window, 4, &[])[0], "As before");
    }

    #[test]
    fn a_page_has_the_places_to_go_to() {
        let window = Window { screen: "DP-1".into(), space: 2, ..Window::default() };
        let texts = |page| texts(page, &window, 3, &[screen("DP-1"), screen("DP-2")]);
        assert_eq!(texts(Page::Spaces)[2..], ["Workspace 1", "Workspace 2", "Workspace 3"]);
        assert_eq!(texts(Page::Screens)[2..], ["DP-2"]);
        assert_eq!(texts(Page::Parts).len(), 10);
        let words = Words::of(Language::from_locale("C"));
        let second = items(Page::Spaces, &window, &["1", "Mail", "3"].map(String::from), &[], &words).swap_remove(3);
        assert!(matches!(&second, Item::Choice(Choice { does: Does::Wish(Wish::ToSpace(2)), .. })));
        assert!(matches!(second, Item::Choice(Choice { text, .. }) if text == "Mail"));
    }

    #[test]
    fn all_of_the_menu_is_on_the_screen() {
        let (all, size) = (rect(0.0, 0.0, 800.0, 600.0), vec2(200.0, 300.0));
        assert_eq!(beside(all, vec2(100.0, 50.0), size, false).min, vec2(92.0, 42.0));
        assert_eq!(beside(all, vec2(100.0, 50.0), size, true).min, vec2(0.0, 42.0));
        assert_eq!(beside(all, vec2(790.0, 590.0), size, false).min, vec2(600.0, 300.0));
        assert_eq!(beside(all, vec2(790.0, 590.0), size, true).min, vec2(598.0, 300.0));
    }
}
