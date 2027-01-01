//! The program that plays music or a film.

use alovira::{Color, Corners, Icon, Rect, TextStyle, Ui, Weight, icons, vec2};
use plumora_look::link::{Act, Music, MusicAct};
use plumora_look::words::to_say;
use plumora_look::{show_face, show_icon, told_text};

use super::card::{Card, NOTE, SMALL};

/// Between the cover and the edges of the card.
const AROUND: f32 = 12.0;
const TITLE: TextStyle = TextStyle::new(14.0).weight(Weight::Semibold).max_lines(1);

pub fn show(ui: &mut Ui, card: &mut Card, music: Option<&Music>) {
    let area = card.area;
    let side = (area.height() - 2.0 * AROUND).min(0.34 * area.width()).round();
    let cover = card.place(area, AROUND, ((area.height() - side) / 2.0).round(), side, side);
    let (ink, quiet) = (ui.surface.text(), ui.surface.secondary());
    let from = AROUND + side + 14.0;
    let wide = area.width() - from - AROUND;
    if !music.is_some_and(|music| show_cover(ui, card, cover, music)) {
        let (fill, sign) = (ui.ctx.theme.accent.fade(0.14), ui.ctx.theme.accent.fade(0.85));
        ui.painter().fill(cover, Corners::Round(12.0), fill);
        ui.painter().icon(cover.center(), (side * 0.42).round(), icons::MUSIC, sign);
    }
    // Two lines and the buttons stand in the middle of the height together.
    let top = (area.center().y - area.min.y - (20.0 + 18.0 + 4.0 + SMALL) / 2.0).round();
    let lines = [card.place(area, from, top, wide, 20.0), card.place(area, from, top + 20.0, wide, 18.0)];
    let Some(music) = music else {
        let middle = card.place(area, from, 0.0, wide, area.height());
        let text = card.say("Nothing is playing");
        card.text(ui, middle, &text, &TITLE, quiet);
        return told_text(ui, "nothing", middle, &text);
    };
    let title = if music.title.is_empty() { &music.name } else { &music.title };
    let known = card.desktop.programs.called(&music.program).map(|program| program.name.clone());
    let artist = if music.artist.is_empty() { known.unwrap_or(music.name.clone()) } else { music.artist.clone() };
    card.text(ui, lines[0], title, &TITLE, ink);
    card.text(ui, lines[1], &artist, &NOTE, quiet);
    told_text(ui, "title", lines[0], title);
    told_text(ui, "artist", lines[1], &artist);

    let (play, say) = if music.plays { (icons::PAUSE, to_say("Pause")) } else { (icons::PLAY, to_say("Play")) };
    let buttons: [(Icon, &str, bool, MusicAct); 3] = [
        (icons::SKIP_PREVIOUS, to_say("Play the one before"), music.can_back, MusicAct::Back),
        (play, say, music.can_play, MusicAct::Play),
        (icons::SKIP_NEXT, to_say("Play the next one"), music.can_next, MusicAct::Next),
    ];
    // What is played goes from the left to the right in every language, and the whole stands where the lines begin.
    let (gap, long) = (8.0, 3.0 * SMALL + 2.0 * 8.0);
    let row = card.place(area, from - 6.0, top + 42.0, long, SMALL);
    for (number, (icon, tip, can, does)) in buttons.into_iter().enumerate() {
        let left = row.min.x + number as f32 * (SMALL + gap);
        let place = Rect::from_min_size(vec2(left, row.min.y), vec2(SMALL, SMALL));
        if !can {
            ui.painter().icon(place.center(), 19.0, icon, quiet.fade(0.4));
            continue;
        }
        let mut color = ink;
        if number == 1 {
            let accent = ui.ctx.theme.accent;
            ui.painter().fill(place, Corners::Capsule, accent);
            color = Color::WHITE;
        }
        if card.sign(ui, place, (icon, 19.0), &card.say(tip), color) {
            card.desktop.act(Act::Music(does));
        }
    }
}

/// The picture of what is played, or else the icon of the program. Says whether there is one of them.
fn show_cover(ui: &mut Ui, card: &Card, place: Rect, music: &Music) -> bool {
    let pixels = (place.width() * ui.ctx.pixels_per_point()).round() as u32;
    let programs = &card.desktop.programs;
    let cover = music.cover.as_ref().and_then(|cover| programs.icon_drawn(cover, pixels));
    if cover.is_some_and(|cover| show_face(ui, place, 12.0, &cover)) {
        return true;
    }
    let Some(program) = programs.called(&music.program) else { return false };
    show_icon(ui, place.shrink(0.1 * place.width()), &programs.icon(program, pixels));
    true
}
