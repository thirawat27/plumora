//! What the person wants by a key: words that another copy of this program sends.

use super::*;
use crate::bars::Part;

/// Hears words such as `menu`, which another copy of this program sends.
pub(super) fn wishes() -> std::io::Result<UnixDatagram> {
    let path = crate::socket().ok_or_else(|| std::io::Error::other("there is no session"))?;
    // One that a desktop before this one has left.
    _ = std::fs::remove_file(&path);
    let socket = UnixDatagram::bind(path)?;
    socket.set_nonblocking(true)?;
    Ok(socket)
}

impl Desktop {
    /// What the person wants by a key.
    pub(super) fn wish(&mut self, word: &[u8]) {
        let word = String::from_utf8_lossy(word);
        let mut parts: Vec<&str> = word.split('\0').collect();
        if let Some(name) = parts.last().and_then(|part| part.strip_prefix(crate::ON_SCREEN)) {
            let screen = self.screens.iter().find(|(.., known)| known == name).map(|(number, ..)| *number);
            if screen.is_some() && screen != self.used && screen != self.shell.stage {
                self.used = screen;
                self.measure();
            }
            parts.pop();
        }
        if self.shell.is_locked && crate::shows_something(&parts) {
            return;
        }
        match parts[..] {
            ["menu"] => {
                self.shell.use_bar_with(Part::Start);
                self.shell.toggle(View::Start);
            }
            ["panel"] => {
                self.shell.use_bar_with(Part::Clock);
                self.shell.toggle(View::Quick);
            }
            ["covered", screen, edge, on] => return self.cover_bar(screen, edge, on == "yes"),
            ["messages"] => self.shell.go_to_messages(),
            ["tiling"] => self.shell.next_tiling(),
            ["overview"] => self.shell.toggle(View::Overview),
            ["settings"] => self.shell.toggle(View::Settings),
            ["settings", page] => match shell::Page::named(page) {
                Some(page) => self.shell.show_settings(page),
                None => return,
            },
            ["switch", name] => self.shell.turn_switch(name),
            ["emoji"] => self.shell.toggle(View::Emoji),
            ["clipboard"] => self.shell.toggle(View::Clips),
            ["run"] => self.shell.toggle(View::Run),
            ["drives"] => self.shell.toggle_drives(),
            ["shortcuts"] => self.shell.toggle(View::Sheet),
            ["keyboard"] => self.shell.toggle_board(),
            ["tray"] => self.shell.toggle_tray(),
            ["turning"] => self.shell.toggle_turning(),
            ["bar"] => {
                self.shell.leave_popups();
                (self.shell.open, self.shell.is_in_bar) = (None, !self.shell.is_in_bar);
            }
            ["screen-reader"] => self.shell.toggle_reader(),
            ["rebirth"] => self.shell.rebirth(),
            ["usual"] => self.shell.usual_look(),
            ["read-again"] => self.shell.read_again(),
            ["languages"] => self.shell.show_languages(),
            ["level", kind, value, muted] => self.shell.show_level(kind, value, muted),
            ["idle", what] => self.shell.idle(what),
            ["locked", on] => return self.shell.tell_locked(on == "yes"),
            ["access", what, value] => self.shell.hear_access(what, value),
            ["fix-typing"] => {
                let layouts = self.keys.as_ref().map(Keys::layouts).unwrap_or_default();
                let words = ["undora", "fix-typing"].map(str::to_string);
                crate::apps::start(&words.into_iter().chain(layouts).collect::<Vec<_>>());
            }
            ["start", id, action] => {
                let actions = crate::apps::actions(id, &self.shell.language);
                if let Some((.., command)) = actions.into_iter().find(|(known, ..)| known == action) {
                    crate::apps::start(&command);
                }
            }
            ["open", id, file] => {
                if let Some(command) = crate::apps::opening(id, file) {
                    crate::apps::start(&command);
                }
            }
            ["start", id] => self.shell.start_by_name(id, false),
            ["arrange", way] => self.shell.arrange(way),
            ["dark", on] => self.shell.set_dark(on == "on"),
            ["timer", seconds] => match seconds.parse() {
                Ok(seconds @ 1..=86_400) => self.shell.start_timer(seconds, false),
                _ => return,
            },
            ["window", what, number] => {
                let Ok(number) = number.parse() else { return };
                if self.shell.windows.iter().any(|window| window.number == number) {
                    self.shell.wishes.push(match what {
                        "hide" => shell::Wish::Minimize(number),
                        "close" => shell::Wish::Close(number),
                        "maximize" => shell::Wish::Size(number, shell::Size::Maximized),
                        "fullscreen" => shell::Wish::Size(number, shell::Size::Full),
                        "restore" => shell::Wish::Size(number, shell::Size::Own),
                        _ => shell::Wish::Activate(number),
                    });
                }
            }
            ["fast", program] => self.shell.start_by_name(program, true),
            ["windows", place] => return self.tell_windows(place),
            // For the lock screen. It is told by the worker, because the messages may be in use.
            ["missed", place, since] => {
                let (place, since) = (std::path::PathBuf::from(place), since.parse());
                if let (true, Ok(since)) = (crate::lock::missed::is_place(&place), since) {
                    let tell = move || {
                        let text = crate::lock::missed::all(since);
                        _ = UnixDatagram::unbound().and_then(|own| own.send_to(text.as_bytes(), place));
                    };
                    self.shell.worker.tell("missed", tell);
                }
                return;
            }
            ["workspace", number] => {
                let first = self.shell.spaces.first().map_or(0, |space| space.screen);
                // Each screen can have workspaces of its own.
                let screen = if first == 0 { 0 } else { self.used.unwrap_or(first) };
                let Ok(number) = number.parse() else { return };
                self.shell.wishes.push(shell::Wish::Go(screen, number));
            }
            ["setting", name, value] => self.shell.change_setting(name, value),
            ["ai"] => self.shell.show_ai_settings(),
            ["ai", "changed"] => self.shell.ai_changed(),
            ["wallpaper", picture] => self.shell.choose_picture(picture, ""),
            ["wallpaper", picture, screen] => self.shell.choose_picture(picture, screen),
            ["theme", archive] => self.shell.add_theme(archive),
            ["look", "save", file] => self.shell.save_look(file),
            ["look", _, file] => self.shell.take_look(file),
            // Our labwc says which screen the others look at, if there is one.
            ["stage", name, picture] => {
                let screen =
                    self.screens.iter().find(|(.., known)| known == name).map(|(number, ..)| *number);
                self.shell.stage = screen;
                self.shell.frozen = screen.is_some() && picture == "frozen";
                let others = self.screens.iter().find(|(number, ..)| screen.is_some_and(|it| it != *number));
                shell::send_messages_to(others.map(|(.., name)| name.as_str()), self.shell.frozen);
            }
            ["page", file, place] => {
                if let Err(error) = self.shell.take_page(file, place) {
                    eprintln!("page: {error}");
                    return;
                }
            }
            ["leave", way] => self.shell.leave_by_word(way),
            ["extension", "install", path] => self.shell.install_extra(path.into()),
            ["extension", "damaged", id, name] => self.shell.tell_damaged(id, name),
            ["extension", "remove", id] => self.shell.remove_extra(id),
            ["extension", what @ ("on" | "off"), id] => self.shell.wish_extra(id, what == "on"),
            ["extension", "files", id, action, ref files @ ..] => {
                self.shell.do_with_files(id, action, files.iter().map(Into::into).collect());
            }
            ["extensions"] => self.shell.show_extensions(),
            ["things"] => self.shell.show_things_page(None),
            ["things", "add", kind] => self.shell.add_thing_by_name(kind, ""),
            ["things", "add", kind, what] => self.shell.add_thing_by_name(kind, what),
            ["things", "remove", id] => id.parse().map(|id| self.shell.remove_thing(id)).unwrap_or_default(),
            ["things", "photo", id, path] => {
                id.parse().map(|id| self.shell.set_photo(id, path)).unwrap_or_default();
            }
            ["card", picture, text] => self.shell.show_card(picture, text),
            _ => return,
        }
        self.refresh();
    }

    /// Answers a program of the same person: only that one can listen in this folder.
    fn tell_windows(&self, place: &str) {
        let place = std::path::Path::new(place);
        if !crate::lock::missed::is_place(place) {
            return;
        }
        let clean = |text: &str| text.replace(|c: char| c.is_control(), " ");
        let lines = self.shell.windows.iter().map(|window| {
            let title: String = clean(&window.title).chars().take(200).collect();
            format!("{}\t{}\t{title}\n", window.number, clean(&window.app))
        });
        let text: String = lines.take(100).collect();
        if let Err(error) = crate::page::tell(place, &text) {
            eprintln!("{}: {error}", place.display());
        }
    }
}
