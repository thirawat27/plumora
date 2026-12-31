//! A code that lets a phone join a network.

use alovira::{QrCode, Rect, Ui, Widgets, vec2};

use crate::here::Here;
use crate::invite::Invite;
use crate::service::Why;

const CODE: f32 = 200.0;
const SOON: std::time::Duration = std::time::Duration::from_millis(100);

/// The button that shows and hides it, for a row.
pub fn button(ui: &mut Ui, here: &mut Here, net: &[u8], is_own: bool) {
    let is_shown = is_it(here, net, is_own);
    let name = here.say(if is_shown { "Hide the code" } else { "Show a code" });
    if ui.button(&*name).clicked {
        here.computer.invite = (!is_shown).then(|| Invite::new(net.to_vec(), is_own));
    }
}

/// The code itself, below the row.
pub fn draw(ui: &mut Ui, here: &mut Here, net: &[u8], is_own: bool) {
    if !is_it(here, net, is_own) {
        return;
    }
    let text = here.computer.invite.as_ref().and_then(|invite| invite.text().cloned());
    ui.space(6.0);
    match text {
        None => ui.ctx.request_repaint_after(SOON),
        Some(Ok(text)) => {
            let place = ui.allocate(vec2(ui.available_width(), CODE));
            let area = Rect::from_center_size(place.center(), vec2(CODE, CODE));
            let name = here.say("Wi-Fi code");
            let id = ui.name("code");
            ui.at(id, area, |ui| ui.add(QrCode::new(name.as_str(), text.as_str()).size(CODE)));
            ui.space(6.0);
            let note = here.say("Point the camera of a phone at it to join. Whoever sees it knows the password.");
            here.note(ui, &note);
        }
        Some(Err(why)) => {
            let note = match why {
                Why::NotAllowed => here.say("You are not allowed to see the password."),
                Why::Missing => here.say("The system does not keep a password for it."),
                Why::Other(text) | Why::Silent(text) => text,
            };
            here.note(ui, &note);
        }
    }
    ui.space(10.0);
}

fn is_it(here: &Here, net: &[u8], is_own: bool) -> bool {
    here.computer.invite.as_ref().is_some_and(|invite| invite.net == net && invite.is_own == is_own)
}
