//! A video of a screen, a part of it, or a window. GStreamer makes the file in a process of its own, and gets the pictures
//! through its input.

use std::path::{Path, PathBuf};
use std::process;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use plumora_look::link::{Act, Cast as Told, CastKind, CastTold, CastWish, Follower, NoticeAct};
use plumora_look::surface::{CastOf, CastPicture, CastSaid, CastTo};
use plumora_look::words::{self, to_say};

use crate::choose::Chosen;
use crate::film::{Film, Frame, RATE};
use crate::gear::{self, Sounds};
use crate::live::{follower, wishes};
use crate::place;
use crate::ring::Ring;
use crate::sources::name_of;
use crate::work::Work;

enum News {
    Cast(CastSaid),
    /// The file is whole, or there is none.
    Done(Result<(), String>),
}

/// Returns what whoever asked hears last. `part` is from the left and the top, and how large, in pixels.
pub fn record(
    mut work: Work,
    chosen: &Chosen,
    part: Option<[u32; 4]>,
    file: Option<&Path>,
) -> Result<CastTold, String> {
    let ended = go_on(&mut work, chosen, part, file);
    let words = &work.desktop.words;
    let (title, text, file) = match &ended {
        Ok((file, has_all)) => {
            let mut text = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
            if !has_all {
                text = format!("{text}\n{}", words.say("Not all of the sound is in it: this computer gave none."));
            }
            (to_say("The video is saved"), text, Some(file.clone()))
        }
        Err(why) => (to_say("There is no video"), words.say(why).to_string(), None),
    };
    let show = NoticeAct::Show {
        title: words.say(title).to_string(),
        text,
        is_urgent: ended.is_err(),
        icon: String::new(),
        file,
    };
    tell(Act::Notice(show));
    ended.map(|(file, _)| CastTold::Saved(file))
}

fn tell(act: Act) {
    let told = plumora_look::link::socket().and_then(|place| {
        let mut talk = plumora_look::link::Talk::begin(&place).map_err(|error| error.to_string())?;
        talk.act(act).map_err(|error| error.to_string())
    });
    if let Err(error) = told {
        plumora_base::complain!("plumora-cast: {error}");
    }
}

fn go_on(
    work: &mut Work,
    chosen: &Chosen,
    part: Option<[u32; 4]>,
    file: Option<&Path>,
) -> Result<(PathBuf, bool), String> {
    let of = *chosen.all.first().ok_or("nothing is chosen")?;
    let gear = gear::find()?;
    let wanted = Sounds { computer: chosen.sound, microphone: chosen.microphone };
    let sounds = wanted.that_are_there();
    let place = place::new(&work.desktop, file, gear.ending).map_err(|error| error.to_string())?;
    let ring = Ring::new().map_err(|error| error.to_string())?;
    let (frame, tells, done) = (Arc::new(Mutex::new(Frame::default())), ring.tells(), ring.tells());
    let keeps = {
        let frame = Arc::clone(&frame);
        move |picture: CastPicture<'_>| frame.lock().unwrap_or_else(PoisonError::into_inner).take(&picture, part)
    };
    let to = CastTo::Keeper { rate: RATE, keeps: Box::new(keeps) };
    let cast = work.client.cast(of, chosen.pointer, to, move |said| tells(News::Cast(said)));
    let _cast = cast.map_err(|error| error.to_string())?;
    let mut film = Some(Film::begin(frame, gear, sounds, place.hidden.clone(), move |ended| done(News::Done(ended))));
    let mut follower = follower();
    if let Some(follower) = &mut follower {
        follower.show(told(work, of));
    }
    loop {
        let files = [Some(ring.bell()), follower.as_ref().and_then(Follower::file)];
        let files: Vec<_> = files.into_iter().flatten().collect();
        let due = follower.as_ref().and_then(Follower::due);
        // The end of the session ends the video as well, and it is kept.
        let is_over = work.client.wait(due, &files).is_err();
        let is_ended = wishes(follower.as_mut()).contains(&CastWish::End);
        let mut stops = is_over || is_ended;
        for news in ring.take() {
            match news {
                News::Done(Ok(())) => {
                    let file = place.keep().map_err(|error| error.to_string())?;
                    return Ok((file, sounds == wanted));
                }
                News::Done(Err(why)) => return Err(why),
                News::Cast(CastSaid::Gone) => stops = true,
                News::Cast(CastSaid::Failed(why)) => return Err(why),
                News::Cast(CastSaid::Ready(_) | CastSaid::Size(_)) => {}
            }
        }
        if stops && let Some(film) = film.take() {
            // The sign on the bar goes now, although the file is not whole yet.
            drop(follower.take());
            film.stop();
        }
        if is_over {
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

fn told(work: &Work, of: CastOf) -> Told {
    Told {
        number: process::id(),
        kind: CastKind::Video,
        who: String::new(),
        what: vec![name_of(&work.desktop, of)],
        since: words::now().timestamp().as_second(),
    }
}
