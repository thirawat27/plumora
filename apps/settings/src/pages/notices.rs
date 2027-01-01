//! The messages of programs: where they pop up, when they do not, and which programs may.

use std::time::Duration;

use alovira::{Banner, Color, Corners, Rect, ResponseExt, Ui, Widgets, rect, vec2};
use plumora_look::link::{NoticeStand, Sender};
use plumora_look::settings::{
    BARS, DARK, Edge, Kind, NOTICE_CORNER, NOTICE_FULLSCREEN, NOTICE_PROGRAMS, NOTICE_SECONDS, NoticeCorner, QUIET,
    QUIET_FROM, QUIET_HOURS, QUIET_SHOWN, QUIET_UNTIL, Rule,
};
use plumora_look::words::to_say;

use crate::here::Here;
use crate::rows::{BETWEEN, card, choice, ground, number, one_of_said, row, switch};
use crate::small;

const QUIET_NAME: &str = to_say("Do not disturb");
const SHOWN: &str = to_say("Quiet while others see the screen");
const HOURS: &str = to_say("Every day between two hours");
const CORNER: &str = to_say("Where they pop up");
const SECONDS: &str = to_say("How long they stay");
const FULLSCREEN: &str = to_say("Also over a window that fills the screen");
const PROGRAMS: &str = to_say("Programs with notifications");
const ADD: &str = to_say("Add a program");

pub const FINDS: &[&str] =
    &[QUIET_NAME, SHOWN, HOURS, CORNER, SECONDS, FULLSCREEN, PROGRAMS, to_say("messages popups banners")];

const CORNERS: &[&str] = &[
    to_say("Below, where lines end"),
    to_say("At the top left"),
    to_say("At the top right"),
    to_say("At the bottom left"),
    to_say("At the bottom right"),
];
const RULES: [(Rule, &str); 4] = [
    (Rule::Usual, to_say("As all others")),
    (Rule::Always, to_say("Always")),
    (Rule::List, to_say("Without popping up")),
    (Rule::Never, to_say("Never")),
];

pub fn draw(ui: &mut Ui, here: &mut Here) {
    let stand = here.computer.notices.clone().unwrap_or(NoticeStand { is_ours: true, ..NoticeStand::default() });
    if !stand.is_ours {
        let text = here.say("Another program shows the notifications now. When it ends, Plumora does.");
        ui.add(Banner::warning(text.as_str()));
        ui.space(6.0);
    }
    card(ui, here, |ui, here| {
        switch(ui, here, QUIET_NAME, to_say("Only urgent ones pop up. The others are kept"), &QUIET);
        switch(
            ui,
            here,
            SHOWN,
            to_say("Nothing private pops up while you share the screen or record it"),
            &QUIET_SHOWN,
        );
        switch(ui, here, HOURS, "", &QUIET_HOURS);
        if here.desktop.settings.get(&QUIET_HOURS) {
            number(ui, here, to_say("From"), "", &QUIET_FROM, ":00");
            number(ui, here, to_say("Until"), "", &QUIET_UNTIL, ":00");
        }
    });
    here.part(ui, to_say("Place and time on the screen"));
    preview(ui, here);
    card(ui, here, |ui, here| {
        choice(ui, here, CORNER, &NOTICE_CORNER, CORNERS);
        let unit = here.say(" s");
        number(ui, here, SECONDS, to_say("Urgent ones stay until you close them"), &NOTICE_SECONDS, &unit);
        switch(ui, here, FULLSCREEN, "", &NOTICE_FULLSCREEN);
    });
    let title = here.say(PROGRAMS);
    here.heading(ui, &title);
    programs(ui, here, &stand.senders);
}

/// Those that have sent something, those with a way of their own, and any other.
fn programs(ui: &mut Ui, here: &mut Here, senders: &[Sender]) {
    let mut rules = here.desktop.settings.get(&NOTICE_PROGRAMS);
    let before = rules.clone();
    let mut all: Vec<(String, String)> = Vec::new();
    for sender in senders {
        all.push((sender.program.clone(), sender.name.clone()));
    }
    for (program, _) in &rules {
        if !all.iter().any(|(known, _)| known.eq_ignore_ascii_case(program)) {
            all.push((program.clone(), program.clone()));
        }
    }
    for (program, name) in &mut all {
        if let Some(known) = here.desktop.programs.called(program) {
            name.clone_from(&known.name);
        }
    }
    all.sort_by_key(|(_, name)| name.to_lowercase());
    let words: Vec<String> = RULES.iter().map(|(_, word)| here.say(word)).collect();
    card(ui, here, |ui, here| {
        for (program, name) in &all {
            let own = rules.iter().position(|(known, _)| known.eq_ignore_ascii_case(program));
            let now = own.map(|own| rules[own].1).unwrap_or_default();
            let mut place = RULES.iter().position(|(rule, _)| *rule == now).unwrap_or_default();
            ui.keyed(program, |ui| {
                row(ui, here, name, "", |ui, here| {
                    let is_silent = !senders.iter().any(|sender| sender.program.eq_ignore_ascii_case(program));
                    let tip = here.say("Remove");
                    let goes = is_silent && ui.icon_button(alovira::Icon::Trash).tooltip(ui, &tip).clicked;
                    if goes || one_of_said(ui, name, &mut place, &words) {
                        rules.retain(|(known, _)| !known.eq_ignore_ascii_case(program));
                        if !goes && (place > 0 || is_silent) {
                            rules.push((program.clone(), RULES[place].0));
                        }
                    }
                });
            });
        }
        let name = here.say(ADD);
        row(ui, here, &name, "", |ui, here| {
            let is_free = |id: &str| all.iter().all(|(known, _)| !known.eq_ignore_ascii_case(id));
            let mut programs: Vec<_> =
                here.desktop.programs.all().iter().filter(|it| it.is_shown && is_free(&it.id)).collect();
            programs.sort_by_key(|program| program.name.to_lowercase());
            let names: Vec<String> = programs.iter().map(|program| program.name.clone()).collect();
            let mut place = usize::MAX;
            if one_of_said(ui, &name, &mut place, &names)
                && let Some(program) = programs.get(place)
            {
                rules.push((program.id.clone(), Rule::Usual));
            }
        });
    });
    if rules != before {
        here.set_written(NOTICE_PROGRAMS.name, NOTICE_PROGRAMS.kind.write(&rules).to_string());
        // The daemon may have to say it first.
        ui.ctx.request_repaint_after(Duration::from_millis(100));
    }
}

/// The desktop with two of them.
fn preview(ui: &mut Ui, here: &Here) {
    let place = ui.allocate(vec2(ui.available_width(), 170.0));
    ground(ui, place);
    let screen = place.shrink(12.0);
    let wide = (screen.height() * 16.0 / 9.0).min(screen.width());
    let screen = Rect::from_center_size(screen.center(), vec2(wide, screen.height()));
    let (dark, bars) = (here.desktop.settings.get(&DARK), here.desktop.settings.get(&BARS));
    small::desktop(ui, here, screen, dark, &bars);
    let (is_right, is_above) = match here.desktop.settings.get(&NOTICE_CORNER) {
        NoticeCorner::Usual => (!here.is_mirrored, false),
        NoticeCorner::TopLeft => (false, true),
        NoticeCorner::TopRight => (true, true),
        NoticeCorner::BottomLeft => (false, false),
        NoticeCorner::BottomRight => (true, false),
    };
    let edge = |edge: Edge| 5.0 + if bars.iter().any(|bar| bar.edge == edge) { 0.13 * screen.height() } else { 0.0 };
    let size = vec2(0.27 * wide, 0.15 * screen.height());
    let left = if is_right { screen.max.x - edge(Edge::Right) - size.x } else { screen.min.x + edge(Edge::Left) };
    for number in 0..2_u8 {
        let far = f32::from(number) * (size.y + 4.0);
        let top = if is_above {
            screen.min.y + edge(Edge::Top) + far
        } else {
            screen.max.y - edge(Edge::Bottom) - size.y - far
        };
        notice(ui, rect(left, top, size.x, size.y), dark, here.is_mirrored);
    }
    ui.space(BETWEEN - ui.spacing);
}

fn notice(ui: &mut Ui, place: Rect, dark: bool, is_mirrored: bool) {
    let [ground, strong, quiet] =
        if dark { [0x42_43_4E, 0xF2_F2_F6, 0x9A_9C_AA] } else { [0xFB_FB_FC, 0x25_25_2C, 0xB4_B2_C2] }.map(Color::hex);
    let accent = ui.ctx.theme.accent;
    let (w, h) = (place.width(), place.height());
    let at = |x: f32, y: f32, wide: f32, high: f32| {
        let left = if is_mirrored { place.max.x - x - wide } else { place.min.x + x };
        rect(left, place.min.y + y * h, wide, high)
    };
    let mut painter = ui.painter();
    painter.shadow(place.translate(vec2(0.0, 1.0)), 5.0, 4.0, Color::BLACK.fade(0.25));
    painter.fill(place, 5.0, ground);
    painter.fill(at(4.5, 0.5 - 5.5 / h, 11.0, 11.0), Corners::Round(3.5), accent);
    painter.fill(at(20.0, 0.27, 0.4 * w, 3.0), Corners::Capsule, strong);
    painter.fill(at(20.0, 0.58, 0.58 * w, 2.5), Corners::Capsule, quiet);
}
