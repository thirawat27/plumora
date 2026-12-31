//! The battery, and what counts more: that it lasts, or that the computer is fast.

use alovira::access::{AccessNode, Role};
use alovira::{Color, Corners, Motion, Rect, Ui};
use plumora_look::link::{Act, Plan, Power, PowerAct};
use plumora_look::words::to_say;
use plumora_look::{button, ground};

use super::here::{Here, NAME, PAD, SMALL};
use crate::status::{BATTERY, about_battery, show_battery};

const ROW: f32 = 42.0;
const PLAN: f32 = 34.0;
const GAP: f32 = 6.0;

/// Nothing for a computer that has neither.
pub fn high(power: &Power) -> f32 {
    match (power.battery.is_some(), power.plans.len() > 1) {
        (false, false) => 0.0,
        (_, false) => ROW,
        (_, true) => ROW + PLAN + PAD,
    }
}

pub fn show(ui: &mut Ui, here: &mut Here, area: Rect, power: &mut Power) {
    ground(ui, area);
    let ink = ui.surface.text();
    let mut from = PAD + 2.0;
    let text = match power.battery {
        Some(battery) => {
            let place = here.place(area, from, 0.0, BATTERY, ROW);
            show_battery(ui, place, battery, here.is_mirrored, None);
            from += BATTERY + 10.0;
            about_battery(battery, &here.desktop.words)
        }
        None => here.say("Energy mode"),
    };
    here.text(ui, here.place(area, from, 0.0, area.width() - from - PAD - SMALL, ROW), &text, &NAME, ink);
    here.more(ui, here.place(area, area.width() - PAD - SMALL + 6.0, 4.0, SMALL - 4.0, SMALL), "power");
    if power.plans.len() < 2 {
        return;
    }
    let count = power.plans.len() as f32;
    let wide = (area.width() - 2.0 * PAD - GAP * (count - 1.0)) / count;
    let mut chosen = None;
    for (at, plan) in power.plans.iter().enumerate() {
        let place = here.place(area, PAD + at as f32 * (wide + GAP), ROW, wide, PLAN);
        let fill = ui.surface.fill().fade(0.75);
        ui.painter().fill(place, Corners::Round(10.0), fill);
        let response = button(ui, ("plan", at), place, false);
        let is_chosen = power.plan == Some(*plan);
        let part = ui.ctx.animate(response.id.with("part"), f32::from(u8::from(is_chosen)), Motion::SMOOTH);
        let accent = ui.ctx.theme.accent.fade(part);
        ui.painter().fill(place, Corners::Round(10.0), accent);
        let name = here.say(name_of(*plan));
        here.text_in(ui, place.shrink(4.0), &name, &NAME, ink.lerp(Color::WHITE, part));
        ui.describe(|| AccessNode::new(response.id, Role::Radio, place, &name).toggled(is_chosen));
        if response.clicked {
            chosen = Some(*plan);
        }
    }
    if let Some(plan) = chosen {
        power.plan = Some(plan);
        here.act(Act::Power(PowerAct::Plan(plan)));
    }
}

fn name_of(plan: Plan) -> &'static str {
    match plan {
        Plan::Saver => to_say("Save energy"),
        Plan::Balanced => to_say("Balanced"),
        Plan::Fast => to_say("Fast"),
    }
}
