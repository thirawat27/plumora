//! One picture, from the wish to the file.

use std::path::Path;
use std::thread::{JoinHandle, spawn};
use std::time::{Duration, Instant, SystemTime};

use plumora_base::complain;
use plumora_look::link::{Act, NoticeAct, ShotDone, ShotTo, ShotWanted, ShotWhat, Talk, VideoWhat, socket};
use plumora_look::settings::{ACCENT, CLIPS, DARK, FONT, SHOT_COPY, SHOT_POINTER};
use plumora_look::surface::{Client, Copied, Copies, Event, ScreenId, WindowId};
use plumora_look::{Desktop, png, run_on, theme, words};

use crate::color::{Pick, said};
use crate::draw::finished;
use crate::later::Later;
use crate::live::Live;
use crate::picture::Picture;
use crate::question::Question;
use crate::save;
use crate::shot::Shot;
use crate::view::{End, View};

/// A window that shows nothing gives no picture.
const PATIENCE: Duration = Duration::from_secs(3);
/// So long what was closed last is still seen fading away.
const FADES: Duration = Duration::from_millis(250);
/// The history of the clipboard keeps nothing larger.
const KEEPS: usize = 16 << 20;

/// What has come of it, and what is on the clipboard until something else is copied.
pub type Done = (ShotDone, Option<Held>);

/// Whether the desktop keeps it, so that it is enough that it has been read.
pub type Held = (Copies, bool);

struct Work {
    client: Client,
    desktop: Desktop,
    wanted: ShotWanted,
    /// The ones that were used before anything of this was on the screens.
    screen: ScreenId,
    window: Option<WindowId>,
}

/// Where it goes in the end.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Ways {
    saves: bool,
    copies: bool,
}

fn ways(to: &ShotTo, end: End, copies_too: bool) -> Ways {
    match (to, end) {
        (ShotTo::Asker, _) | (_, End::Save) => Ways { saves: true, copies: false },
        (ShotTo::Copy, _) | (_, End::Copy) => Ways { saves: false, copies: true },
        (ShotTo::File(_), _) => Ways { saves: true, copies: false },
        (ShotTo::Usual, _) => Ways { saves: true, copies: copies_too },
    }
}

pub fn take(wanted: ShotWanted) -> Result<Done, String> {
    let mut client = Client::connect().map_err(|error| error.to_string())?;
    client.follow_windows();
    client.settle().map_err(|error| error.to_string())?;
    let mut desktop = Desktop::new(&[]);
    (desktop.screens, desktop.windows) = (client.screens(), client.windows());
    let screen = desktop.used_screen().or(desktop.screens.first()).map(|screen| screen.id);
    let screen = screen.ok_or("there is no screen")?;
    let window = desktop.windows.iter().find(|window| window.active).map(|window| window.id);
    Work { client, desktop, wanted, screen, window }.take()
}

impl Work {
    fn take(mut self) -> Result<Done, String> {
        if let Some(who) = self.wanted.who.clone().filter(|_| self.wanted.is_quiet()) {
            let mut question = Question::new(who, self.screen);
            run_on(&mut self.client, &mut question)?;
            if !question.is_allowed() {
                return Ok((ShotDone::Left, None));
            }
            std::thread::sleep(FADES);
        }
        let mut after = self.wanted.after;
        loop {
            if after > 0 {
                let mut later = Later::new(self.screen, after);
                run_on(&mut self.client, &mut later)?;
                if later.is_left() {
                    return Ok((ShotDone::Left, None));
                }
                self.look_again()?;
            }
            match self.wanted.what {
                ShotWhat::Screen => {
                    let picture = self.shoot()?.into_iter().find(|shot| shot.screen == self.screen);
                    return self.finish(&picture.ok_or("the screen gives no picture")?.picture, End::Finish);
                }
                ShotWhat::Window => {
                    let window = self.window.ok_or("no window is used now")?;
                    let picture = self.window_picture(window)?;
                    return self.finish(&picture, End::Finish);
                }
                ShotWhat::Color => return self.color(),
                ShotWhat::Draw => {
                    run_on(&mut self.client, &mut Live::new(self.screen)?)?;
                    return Ok((ShotDone::Left, None));
                }
                ShotWhat::Choose | ShotWhat::ChooseWindow => match self.choose()? {
                    Ok(done) => return Ok(done),
                    Err(seconds) => after = seconds,
                },
            }
        }
    }

    /// Somebody may have gone elsewhere meanwhile.
    fn look_again(&mut self) -> Result<(), String> {
        self.client.settle().map_err(|error| error.to_string())?;
        (self.desktop.screens, self.desktop.windows) = (self.client.screens(), self.client.windows());
        self.window = self.desktop.windows.iter().find(|window| window.active).map(|window| window.id);
        if let Some(screen) = self.desktop.used_screen() {
            self.screen = screen.id;
        }
        Ok(())
    }

    fn shoot(&mut self) -> Result<Vec<Shot>, String> {
        let has_pointer = self.wanted.pointer.unwrap_or_else(|| self.desktop.settings.get(&SHOT_POINTER));
        let all = self.client.shoot(has_pointer).map_err(|error| error.to_string())?;
        let shot = |one: plumora_look::surface::ScreenPicture| Shot {
            screen: one.screen,
            picture: Picture { size: one.picture.size, pixels: one.picture.pixels },
            is_window: false,
            image: None,
        };
        Ok(all.into_iter().map(shot).collect())
    }

    /// With all its pixels, also when it lies behind others.
    fn window_picture(&mut self, window: WindowId) -> Result<Picture, String> {
        // It may be known smaller.
        self.client.watch(&[]);
        self.client.watch(&[(window, (u32::MAX, u32::MAX))]);
        let until = Instant::now() + PATIENCE;
        while Instant::now() < until {
            let events = self.client.wait(Some(until), &[]).map_err(|error| error.to_string())?;
            if events.contains(&Event::Picture(window))
                && let Some(picture) = self.client.picture(window)
            {
                let picture = Picture { size: picture.size, pixels: picture.pixels.clone() };
                self.client.watch(&[]);
                return Ok(picture);
            }
        }
        Err("the window gives no picture".into())
    }

    fn color(&mut self) -> Result<Done, String> {
        let shots = self.shoot()?;
        let used = shots.iter().position(|shot| shot.screen == self.screen).unwrap_or(0);
        let mut pick = Pick::new(shots, used, self.wanted.who.clone());
        run_on(&mut self.client, &mut pick)?;
        let Some(color) = pick.done() else { return Ok((ShotDone::Left, None)) };
        if self.wanted.to == ShotTo::Asker {
            return Ok((ShotDone::Color(color), None));
        }
        let held = self.copy(Copied::Text(said(color).into()), 0)?;
        self.tell(words::to_say("The color can be pasted"), &said(color), None);
        Ok((ShotDone::Color(color), Some(held)))
    }

    /// Or in how many seconds everything begins anew.
    fn choose(&mut self) -> Result<Result<Done, u32>, String> {
        let shots = self.shoot()?;
        let used = shots.iter().position(|shot| shot.screen == self.screen).unwrap_or(0);
        let shows_windows = self.wanted.what == ShotWhat::ChooseWindow;
        let mut view = View::new(shots, used, self.wanted.who.clone(), shows_windows);
        run_on(&mut self.client, &mut view)?;
        let mut end = view.end();
        if let End::Window(window) = end {
            let shot =
                Shot { screen: self.screen, picture: self.window_picture(window)?, is_window: true, image: None };
            view = View::new(vec![shot], 0, self.wanted.who.clone(), false);
            run_on(&mut self.client, &mut view)?;
            end = view.end();
        }
        if end == End::Film {
            return Ok(Ok((ShotDone::Film(self.film(&view)), None)));
        }
        let part = match (end, view.chosen()) {
            (End::Later(seconds), _) => return Ok(Err(seconds)),
            (End::Left | End::Window(_), _) | (_, None) => return Ok(Ok((ShotDone::Left, None))),
            (_, Some(part)) => part,
        };
        let get = &self.desktop.settings;
        let theme = theme(get.get(&DARK), get.get(&ACCENT), &get.get(&FONT), false);
        let (picture, area, marks) = part;
        let picture = finished(picture, area, marks, theme)?;
        self.finish(&picture, end).map(Ok)
    }

    /// The part that is chosen, or somebody chooses anew.
    fn film(&self, view: &View) -> VideoWhat {
        let Some((screen, part)) = view.part() else { return VideoWhat::Choose };
        let screen = self.desktop.screens.iter().find(|known| known.id == screen);
        let of = [part.x, part.y, part.width, part.height].map(|it| it.max(0).cast_unsigned());
        screen.map_or(VideoWhat::Choose, |screen| VideoWhat::Part(screen.name.clone(), of))
    }

    /// To where it belongs.
    fn finish(&mut self, picture: &Picture, end: End) -> Result<Done, String> {
        let file = png(picture.size, picture.pixels.clone()).ok_or("the picture is broken")?;
        let ways = ways(&self.wanted.to, end, self.desktop.settings.get(&SHOT_COPY));
        let failed =
            |error: std::io::Error| self.desktop.words.fill("not saved: {why}", &[("why", &error.to_string())]);
        let saved = match (&self.wanted.to, ways.saves) {
            (_, false) => None,
            (ShotTo::File(place), _) => Some(save::save_as(place, &file).map_err(failed)?),
            (ShotTo::Asker, _) => {
                // It is only for that program, and goes soon.
                let folder = std::env::var_os("XDG_RUNTIME_DIR").ok_or("there is no XDG_RUNTIME_DIR")?;
                let folder = Path::new(&folder).join("plumora/shots");
                save::forget_old(&folder, SystemTime::now());
                Some(save::save(&folder, "picture.png", &file).map_err(failed)?)
            }
            _ => Some(self.save(&file).map_err(failed)?),
        };
        let size = file.len();
        let held = if ways.copies { Some(self.copy(Copied::Picture(file.into()), size)?) } else { None };
        if self.wanted.to != ShotTo::Asker {
            let name = saved.as_deref().and_then(Path::file_name).unwrap_or_default().to_string_lossy();
            let title = match (&saved, ways.copies) {
                (Some(_), true) => words::to_say("The picture is saved, and can be pasted"),
                (Some(_), false) => words::to_say("The picture is saved"),
                (None, _) => words::to_say("The picture can be pasted"),
            };
            self.tell(title, &name, saved.as_deref());
        }
        Ok((saved.map_or(ShotDone::Copied, ShotDone::Saved), held))
    }

    fn save(&self, file: &[u8]) -> std::io::Result<std::path::PathBuf> {
        let words = &self.desktop.words;
        let folder = save::folder(&self.desktop.settings, words, &|name| std::env::var_os(name));
        let folder = folder.ok_or_else(|| std::io::Error::other("there is no HOME"))?;
        let time = words::now().strftime("%Y-%m-%d %H.%M.%S").to_string();
        save::save(&folder, &save::name(words, &time), file)
    }

    fn copy(&self, what: Copied, size: usize) -> Result<Held, String> {
        let keeps = self.desktop.settings.get(&CLIPS) > 0 && size <= KEEPS;
        Ok((Copies::give(what).map_err(|error| error.to_string())?, keeps))
    }

    /// Says on the screen what has become of it. Nobody waits for that.
    fn tell(&self, title: &str, text: &str, file: Option<&Path>) {
        let (title, text) = (self.desktop.words.say(title).to_string(), text.to_string());
        let show = NoticeAct::Show { title, text, is_urgent: false, icon: String::new(), file: file.map(Into::into) };
        let told: JoinHandle<Result<(), String>> = spawn(move || {
            let mut talk = Talk::begin(&socket()?).map_err(|error| error.to_string())?;
            talk.act(Act::Notice(show)).map_err(|error| error.to_string())
        });
        if let Ok(Err(error)) = told.join() {
            complain!("plumora-shot: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use plumora_look::link::ShotTo;

    use super::{Ways, ways};
    use crate::view::End;

    #[test]
    fn a_picture_goes_where_somebody_wants_it() {
        let (both, saved, copied) = (
            Ways { saves: true, copies: true },
            Ways { saves: true, copies: false },
            Ways { saves: false, copies: true },
        );
        assert_eq!(ways(&ShotTo::Usual, End::Finish, true), both);
        assert_eq!(ways(&ShotTo::Usual, End::Finish, false), saved);
        assert_eq!(ways(&ShotTo::Usual, End::Save, true), saved);
        assert_eq!(ways(&ShotTo::Usual, End::Copy, false), copied);
        assert_eq!(ways(&ShotTo::Copy, End::Finish, false), copied);
        assert_eq!(ways(&ShotTo::File("a".into()), End::Finish, true), saved);
        // Another program gets it, and nothing else does.
        assert_eq!(ways(&ShotTo::Asker, End::Copy, true), saved);
    }
}
