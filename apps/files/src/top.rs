//! The top of the window: the ways to other places, the path, the search, and the tabs.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use alovira::input::Key;
use alovira::{Cursor, Icon, Rect, Sense, TextStyle, Ui, Weight, rect, vec2};
use plumora_look::{Desktop, button, layout_line, told, told_choice};

use crate::does::Does;
use crate::does::Which;
use crate::entry::Place;
use crate::lay::Lay;
use crate::small::{sign, write};
use crate::state::{Files, Goal, Typing};

pub const HIGH: f32 = 60.0;
pub const TABS: f32 = 40.0;
const BUTTON: f32 = 36.0;
const GAP: f32 = 4.0;
const PAD: f32 = 12.0;
const TEXT: TextStyle = TextStyle::new(13.5).max_lines(1);

pub fn title_of(place: &Place, desktop: &Desktop) -> String {
    match place {
        Place::Folder(folder) => match folder.file_name() {
            Some(name) => plumora_files::title(name),
            None => desktop.words.say("This computer").to_string(),
        },
        Place::Trash => desktop.words.say("Trash").to_string(),
        Place::Found(_, text) => desktop.words.fill("“{text}”", &[("text", text)]),
    }
}

/// A place that somebody has typed: also from the home folder on, or from the one that is shown.
pub fn typed_place(text: &str, home: &Path, here: &Path) -> Option<PathBuf> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    if let Some(address) = text.strip_prefix("file://") {
        // The name of the computer can stand in front of it.
        return Some(plumora_base::unescaped(&address[address.find('/')?..]).into());
    }
    match text.strip_prefix('~') {
        Some(rest) if rest.is_empty() || rest.starts_with('/') => Some(home.join(rest.trim_start_matches('/'))),
        _ => Some(here.join(text)),
    }
}

impl Files {
    pub fn bar(&mut self, ui: &mut Ui, lay: Lay, (left, right): (f32, f32), desktop: &mut Desktop) {
        let mut does = None;
        let mut from = left + PAD;
        let square = |from: f32| Rect::from_center_size(lay.part(from, from + BUTTON).center(), vec2(BUTTON, BUTTON));
        let (back, on) =
            if lay.is_mirrored { (Icon::ArrowRight, Icon::ArrowLeft) } else { (Icon::ArrowLeft, Icon::ArrowRight) };
        let words = &desktop.words;
        let pane = self.seen();
        let ways = [
            (back, words.say("Back"), pane.can_go_back(), Does::Back),
            (on, words.say("Forward"), pane.can_go_on(), Does::On),
            (Icon::ArrowUp, words.say("Folder above"), pane.above().is_some(), Does::Up),
        ];
        for (icon, text, can, what) in ways {
            if sign(ui, square(from), icon, text, (false, can)).clicked {
                does = Some(what);
            }
            from += BUTTON + GAP;
        }
        let mut until = lay.wide() - right - PAD;
        let is_list = self.view.is_list;
        let view = if is_list { (Icon::Grid, words.say("As pictures")) } else { (Icon::List, words.say("As a list")) };
        until -= BUTTON;
        let more = square(until);
        let wants_more =
            sign(ui, more, Icon::More, words.say("More"), (self.menu.is_some() && self.has_more, true)).clicked;
        until -= BUTTON + GAP;
        if sign(ui, square(until), view.0, view.1, (false, true)).clicked {
            does = Some(Does::AsList(!is_list));
        }
        // Where there is no room for it, there is more for the path.
        if self.wide_of_aside().is_some() {
            until -= BUTTON + GAP;
            let (is_on, can) = (self.view.has_preview, self.other().is_none());
            let text = words.say("Preview beside the files");
            if sign(ui, square(until), Icon::Eye, text, (is_on && can, can)).clicked {
                does = Some(Does::Aside);
            }
        }
        until -= BUTTON + GAP;
        let searches = matches!(self.typing, Some(Typing::Search(..)));
        if sign(ui, square(until), Icon::Search, words.say("Find in this folder"), (searches, true)).clicked {
            does = Some(Does::Search);
        }
        let path = lay.part(from + GAP, until - 2.0 * GAP);
        let path = Rect::from_center_size(path.center(), vec2(path.width(), BUTTON));
        if let Some(what) = self.path(ui, lay.with(path), desktop) {
            does = Some(what);
        }
        if wants_more {
            self.open_menu(ui, more, Which::More, desktop);
        }
        if let Some(does) = does {
            let time = ui.ctx.time();
            ui.ctx.set_focus(None);
            self.does(does, time, desktop);
        }
    }

    fn path(&mut self, ui: &mut Ui, lay: Lay, desktop: &mut Desktop) -> Option<Does> {
        if let Some(typing) = self.typing.take() {
            return self.typed(ui, lay, typing, desktop);
        }
        plumora_look::ground(ui, lay.area);
        let id = ui.name("path");
        let response = ui.interact(id, lay.area, Sense::Click);
        if response.hovered {
            ui.ctx.set_cursor(Cursor::Text);
        }
        let place = self.seen().place.clone();
        let Place::Folder(folder) = &place else {
            let ink = ui.surface.text();
            write(ui, lay, (PAD, lay.wide() - 2.0 * PAD), &title_of(&place, desktop), &TEXT, ink);
            return None;
        };
        let wants_to_type = response.clicked;
        let mut does = None;
        // The home folder stands for everything above it.
        let home = self.shortcuts.first().map(|it| (it.place.clone(), it.title(&desktop.words)));
        let mut parts: Vec<(PathBuf, String)> = Vec::new();
        for above in folder.ancestors() {
            if let Some((home, name)) = home.as_ref().filter(|(home, _)| home == above) {
                parts.push((home.clone(), name.clone()));
                break;
            }
            let name = above.file_name().map_or_else(|| "/".to_string(), plumora_files::title);
            parts.push((above.to_path_buf(), name));
        }
        // The last ones count the most.
        let (mut room, mut shown) = (lay.wide() - 2.0 * 6.0 - 24.0, Vec::new());
        for (at, (place, name)) in parts.iter().enumerate() {
            let most = if at == 0 { room.max(40.0) } else { 160.0 };
            let style = if at == 0 { TEXT.weight(Weight::Semibold) } else { TEXT };
            let line = layout_line(ui, name, &style, most - 16.0);
            let wide = line.size.x + 16.0;
            if at > 0 && wide + 14.0 > room {
                break;
            }
            room -= wide + 14.0;
            shown.push((place, name, line, wide));
        }
        let mut from = 6.0;
        let count = shown.len();
        for (at, (place, name, line, wide)) in shown.into_iter().rev().enumerate() {
            let part = lay.part(from, from + wide).expand2(vec2(0.0, -4.0));
            let response = button(ui, ("part", place), part, false);
            told(ui, &response, part, name);
            let is_last = at + 1 == count;
            let ink = if is_last { ui.surface.text() } else { ui.surface.secondary() };
            ui.painter().text(lay.text(from + 8.0, line.size), &line, ink);
            self.goal(ui, part, Goal::Folder(place.clone()));
            if response.clicked {
                does = Some(if is_last { Does::Path } else { Does::Go(place.clone()) });
            }
            from += wide;
            if !is_last {
                let way = if lay.is_mirrored { Icon::ChevronLeft } else { Icon::ChevronRight };
                let ink = ui.surface.secondary().fade(0.7);
                ui.painter().icon(lay.part(from, from + 14.0).center(), 11.0, way, ink);
                from += 14.0;
            }
        }
        if wants_to_type && does.is_none() {
            does = Some(Does::Path);
        }
        does
    }

    fn typed(&mut self, ui: &mut Ui, lay: Lay, typing: Typing, desktop: &mut Desktop) -> Option<Does> {
        let (can, words) = (ui.is_enabled() && self.menu.is_none(), &desktop.words);
        match typing {
            Typing::Path(mut field) => {
                let hint = words.say("Type a folder");
                let (enter, escape) =
                    (can && ui.ctx.input.take_key(Key::Enter), can && ui.ctx.input.take_key(Key::Escape));
                field.show(ui, lay.area, hint, lay.is_mirrored);
                if enter {
                    ui.ctx.set_focus(None);
                    let here = self.seen().place.folder().unwrap_or(Path::new("/")).to_path_buf();
                    return typed_place(field.text(), &plumora_look::programs::home(), &here).map(Does::Go);
                }
                // A click somewhere else ends it as well.
                let is_out = ui.ctx.input.down && !lay.area.contains(ui.ctx.input.press_origin);
                if escape || is_out {
                    ui.ctx.set_focus(None);
                } else {
                    self.typing = Some(Typing::Path(field));
                }
                None
            }
            Typing::Search(mut field, mut is_typed) => {
                let hint = words.say("Find in this folder");
                let goes =
                    can && is_typed && [Key::Enter, Key::Down].map(|key| ui.ctx.input.take_key(key)).contains(&true);
                let is_over = can && is_typed && ui.ctx.input.take_key(Key::Escape);
                if goes {
                    is_typed = false;
                    ui.ctx.set_focus(None);
                    self.pane().choose_first();
                }
                if is_typed {
                    field.show(ui, lay.area, hint, lay.is_mirrored);
                } else {
                    let response = button(ui, "search again", lay.area, true);
                    told(ui, &response, lay.area, hint);
                    let ink = ui.surface.text();
                    write(ui, lay, (15.0, lay.wide() - 30.0), field.text(), &TEXT, ink);
                    is_typed = response.clicked;
                }
                let folder = self.seen().place.folder().map(Path::to_path_buf);
                let text = field.text().trim().to_string();
                if is_over {
                    ui.ctx.set_focus(None);
                    return folder.map(Does::Go);
                }
                let folder = folder?;
                self.typing = Some(Typing::Search(field, is_typed));
                let wanted = if text.is_empty() { Place::Folder(folder) } else { Place::Found(folder, text) };
                if self.seen().place != wanted {
                    self.pane().go(wanted);
                }
                None
            }
        }
    }

    pub fn tab_row(&mut self, ui: &mut Ui, lay: Lay, desktop: &mut Desktop) {
        let count = self.tabs.len();
        let wide = ((lay.wide() - PAD) / count as f32).min(200.0);
        let mut does = None;
        for at in 0..count {
            let from = at as f32 * wide;
            let part = lay.part(from, from + wide - 4.0);
            let place = rect(part.min.x, part.min.y + 2.0, part.width(), TABS - 8.0);
            let is_on = at == self.at;
            let side = &self.tabs[at].sides[self.tabs[at].at];
            let (title, number) = (title_of(&side.place, desktop), side.number);
            let goal = side.place.folder().map(|folder| Goal::Folder(folder.to_path_buf()));
            let response = button(ui, ("tab", number), place, is_on);
            told_choice(ui, &response, place, &title, is_on);
            let inner = lay.with(place);
            let ink = if is_on { ui.surface.text() } else { ui.surface.secondary() };
            write(ui, inner, (PAD, inner.wide() - 2.0 * PAD - 22.0), &title, &TEXT, ink);
            let close = Rect::from_center_size(inner.at_end(4.0, 28.0).center(), vec2(24.0, 24.0));
            let text = desktop.words.say("Close the tab");
            if ui.keyed(number, |ui| sign(ui, close, Icon::Close, text, (false, true)).clicked).inner {
                does = Some(at);
            } else if response.clicked || response.pressed {
                self.at = at;
                ui.ctx.set_focus(None);
            }
            if let Some(goal) = goal {
                self.goal(ui, place, goal);
            }
        }
        if let Some(at) = does {
            self.close_tab(at);
        }
    }
}

/// The name of a folder for the text of the path, as it can be typed again.
pub fn path_text(folder: &Path) -> String {
    let text = folder.as_os_str().to_string_lossy().into_owned();
    // With another name in it somebody would end in another place.
    if OsStr::new(&text) == folder.as_os_str() { text } else { plumora_base::address_of(folder) }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::{path_text, typed_place};

    #[test]
    fn a_typed_place_is_found() {
        let of = |text: &str| typed_place(text, Path::new("/home/a"), Path::new("/b"));
        let is = |path: &str| Some(PathBuf::from(path));
        assert_eq!(
            [of("~"), of("~/x y"), of("c"), of(" /etc ")],
            [is("/home/a"), is("/home/a/x y"), is("/b/c"), is("/etc")]
        );
        assert_eq!((of("file:///x%20y"), of(" ")), (is("/x y"), None));
        let odd: PathBuf = <std::ffi::OsStr as std::os::unix::ffi::OsStrExt>::from_bytes(b"/a\xff").into();
        assert_eq!(of(&path_text(&odd)), Some(odd));
    }
}
