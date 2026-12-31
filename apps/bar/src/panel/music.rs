//! The program that plays music or a film.

use std::time::{Duration, SystemTime};

use alovira::access::{AccessNode, Role};
use alovira::{Corners, Icon, Rect, TextStyle, Ui, Weight, icons, rect, vec2};
use plumora_look::link::{Act, Music, MusicAct, Place};
use plumora_look::words::to_say;
use plumora_look::{Picture, button, ground, picture, show_face, show_icon, show_picture};

use super::here::{Here, NOTE, PAD, SMALL, line};
use crate::answers::raise;

const COVER: f32 = 52.0;
const SLIDER: f32 = 30.0;
const BUTTONS: f32 = 38.0;
const PLAY: f32 = 44.0;
const TITLE: TextStyle = TextStyle::new(14.0).weight(Weight::Semibold).max_lines(1);
const TIME: TextStyle = TextStyle::new(12.0).max_lines(1);
const NO_COVER: Picture = picture!("icons", "music");

/// Where somebody holds the slider, and until when that counts although the program has not said it yet.
#[derive(Default)]
pub struct Seeks(Option<(u64, f64)>);

pub fn high(music: &Music) -> f32 {
    2.0 * PAD + COVER + BUTTONS + if music.place.is_some() { SLIDER } else { 0.0 }
}

fn now() -> i64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |time| time.as_millis() as i64)
}

pub fn show(ui: &mut Ui, here: &mut Here, area: Rect, music: &Music, seeks: &mut Seeks) {
    ground(ui, area);
    let head = here.place(area, PAD - 4.0, PAD - 4.0, area.width() - 2.0 * PAD + 8.0, COVER + 8.0);
    let (ink, quiet) = (ui.surface.text(), ui.surface.secondary());
    let response = button(ui, "music", head, false);
    let title = if music.title.is_empty() { &music.name } else { &music.title };
    let known = here.desktop.programs.called(&music.program).map(|program| program.name.clone());
    let artist = if music.artist.is_empty() { known.unwrap_or(music.name.clone()) } else { music.artist.clone() };
    ui.describe(|| AccessNode::new(response.id, Role::Button, head, title).value(artist.clone()));
    show_cover(ui, here, here.place(area, PAD, PAD, COVER, COVER), music);
    let from = PAD + COVER + 11.0;
    let wide = area.width() - from - PAD;
    here.text(ui, here.place(area, from, PAD + 5.0, wide, 22.0), title, &TITLE, ink);
    here.text(ui, here.place(area, from, PAD + 27.0, wide, 20.0), &artist, &NOTE, quiet);
    if response.clicked {
        here.is_done |= raise(&music.program, here.desktop);
    }

    let mut top = PAD + COVER;
    let mut times = None;
    if let Some(place) = music.place {
        let row = here.place(area, PAD + 2.0, top + 2.0, area.width() - 2.0 * PAD - 4.0, SLIDER);
        times = Some((show_place(ui, here, row, (music, place), seeks), place.long));
        top += SLIDER;
    }
    let row = here.place(area, PAD, top + 2.0, area.width() - 2.0 * PAD, BUTTONS);
    if let Some((at, long)) = times {
        // The slider also goes from the left to the right in every language.
        for (at, side) in [(at, 0.0), (long, 1.0)] {
            let place = rect(row.min.x + 2.0, row.min.y, row.width() - 4.0, BUTTONS - 6.0);
            line(ui, place, &written(at), (&TIME, quiet), side);
        }
    }
    let middle = row.center();
    // What is played goes from the left to the right in every language.
    let beside = PLAY / 2.0 + 8.0 + SMALL / 2.0;
    let (play, say) = if music.plays { (icons::PAUSE, to_say("Pause")) } else { (icons::PLAY, to_say("Play")) };
    let buttons: [(f32, Icon, &str, bool, MusicAct); 3] = [
        (-beside, icons::SKIP_PREVIOUS, to_say("Play the one before"), music.can_back, MusicAct::Back),
        (0.0, play, say, music.can_play, MusicAct::Play),
        (beside, icons::SKIP_NEXT, to_say("Play the next one"), music.can_next, MusicAct::Next),
    ];
    for (x, icon, tip, can, does) in buttons {
        let size = if x == 0.0 { vec2(PLAY, SMALL) } else { vec2(SMALL, SMALL) };
        let place = Rect::from_center_size(middle + vec2(x, -2.0), size);
        if !can {
            ui.painter().icon(place.center(), 20.0, icon, quiet.fade(0.4));
            continue;
        }
        if x == 0.0 {
            let fill = ui.surface.fill();
            ui.painter().fill(place, Corners::Round(12.0), fill);
        }
        let tip = here.say(tip);
        if here.sign_in(ui, place, (icon, 20.0), &tip, ink) {
            here.act(Act::Music(does));
        }
    }
}

fn show_cover(ui: &mut Ui, here: &Here, place: Rect, music: &Music) {
    let pixels = (COVER * ui.ctx.pixels_per_point()).round() as u32;
    let programs = &here.desktop.programs;
    let cover = music.cover.as_ref().and_then(|cover| programs.icon_drawn(cover, pixels));
    if cover.is_some_and(|cover| show_face(ui, place, 10.0, &cover)) {
        return;
    }
    match programs.called(&music.program).map(|program| programs.icon(program, pixels)) {
        Some(icon) => show_icon(ui, place, &icon),
        None => show_picture(ui, place, NO_COVER),
    }
}

/// The slider with how far it is. Says that in milliseconds.
fn show_place(ui: &mut Ui, here: &mut Here, row: Rect, (music, place): (&Music, Place), seeks: &mut Seeks) -> u64 {
    /// So long the program may need until it is there.
    const WAIT: f64 = 1.0;
    let time = ui.ctx.time();
    let held = seeks.0.filter(|(_, until)| time < *until).map(|(at, _)| at);
    let at = held.unwrap_or_else(|| music.at(now()));
    if music.plays || held.is_some() {
        // Until the next whole second.
        let pace = u64::from(place.pace.max(1));
        ui.ctx.request_repaint_after(Duration::from_millis(((1000 - at % 1000) * 100 / pace).max(50)));
    }
    let (now, most) = ((at / 1000) as u32, (place.long / 1000).max(1) as u32);
    let name = here.say("Place in what is played");
    if !place.can_seek {
        let (line, fill, accent) = (4.0, ui.surface.fill(), ui.ctx.theme.accent);
        let all = Rect::from_center_size(row.center(), vec2(row.width(), line));
        ui.painter().fill(all, Corners::Capsule, fill);
        let part = Rect::from_min_max(all.min, vec2(all.min.x + all.width() * now as f32 / most as f32, all.max.y));
        ui.painter().fill(part, Corners::Capsule, accent);
        let id = ui.name("played");
        ui.describe(|| AccessNode::new(id, Role::Progress, all, &name).value(written(at)));
        return at;
    }
    let (to, is_new, is_free) = here.slider(ui, row, &name, now, most);
    let to = u64::from(to) * 1000;
    if is_new {
        seeks.0 = Some((to, f64::INFINITY));
    }
    if let Some((to, _)) = seeks.0.filter(|(_, until)| until.is_infinite() && is_free) {
        seeks.0 = Some((to, time + WAIT));
        here.act(Act::Music(MusicAct::Seek(to)));
    }
    if is_new { to } else { at }
}

/// `3:07`, or `1:02:07` for a film.
fn written(at: u64) -> String {
    let (seconds, minutes, hours) = (at / 1000 % 60, at / 60_000 % 60, at / 3_600_000);
    if hours > 0 { format!("{hours}:{minutes:02}:{seconds:02}") } else { format!("{minutes}:{seconds:02}") }
}

#[cfg(test)]
mod tests {
    use super::written;

    #[test]
    fn a_time_is_short() {
        assert_eq!([999, 61_000, 3_727_500].map(written), ["0:00", "1:01", "1:02:07"]);
    }
}
