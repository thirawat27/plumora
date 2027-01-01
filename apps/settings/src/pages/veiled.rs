//! Joins a Wi-Fi network that hides its name, and so is in no list.

use alovira::{ResponseExt, TextField, Ui, Widgets};
use plumora_look::link::{Act, Guard, NetId, NetworkAct, Secret};
use plumora_look::words::to_say;

use crate::here::Here;
use crate::rows::{card, row};

pub const HIDDEN: &str = to_say("Hidden network");
const FIELD: f32 = 220.0;
/// In bytes, as Wi-Fi wants it.
const LONGEST_NAME: usize = 32;
const PASSWORD: std::ops::RangeInclusive<usize> = 8..=63;

/// The button that opens the form.
pub fn way(ui: &mut Ui, here: &mut Here) {
    if here.computer.veiled.is_none() && ui.button(&*here.say(HIDDEN)).clicked {
        here.computer.veiled = Some(Default::default());
    }
}

pub fn draw(ui: &mut Ui, here: &mut Here) {
    let Some([mut name, mut password]) = here.computer.veiled.take() else { return };
    let heading = here.say(HIDDEN);
    here.heading(ui, &heading);
    let mut wanted = None;
    card(ui, here, |ui, here| {
        let title = here.say("Name of the network");
        let note = here.say("Exactly as it is set there, with small and large letters");
        row(ui, here, &title, &note, |ui, _| {
            ui.add(TextField::new(title.as_str(), &mut name).width(FIELD).max_length(LONGEST_NAME));
        });
        let title = here.say("Password");
        let note = here.say("Leave it empty if the network has none");
        row(ui, here, &title, &note, |ui, _| {
            let field = TextField::new(title.as_str(), &mut password).password().width(FIELD);
            wanted = ui.add(field.max_length(*PASSWORD.end())).submitted(ui).then_some(true);
        });
        row(ui, here, "", "", |ui, here| {
            if ui.button(&*here.say("Cancel")).clicked {
                wanted = Some(false);
            }
            ui.enabled(net(&name, &password).is_some(), |ui| {
                if ui.prominent_button(&*here.say("Connect")).clicked {
                    wanted = Some(true);
                }
            });
        });
    });
    match (wanted, net(&name, &password)) {
        (Some(false), _) => {}
        (Some(true), Some(net)) => {
            let password = (net.guard == Guard::Password).then_some(Secret(password));
            here.act(Act::Network(NetworkAct::Join { net, password }));
        }
        _ => here.computer.veiled = Some([name, password]),
    }
}

/// Nothing while one of them cannot be right.
fn net(name: &str, password: &str) -> Option<NetId> {
    let guard = if password.is_empty() { Guard::Open } else { Guard::Password };
    let is_good = password.is_empty() || PASSWORD.contains(&password.len());
    // Spaces belong to the name.
    let is_good = is_good && (1..=LONGEST_NAME).contains(&name.len());
    is_good.then(|| NetId { name: name.as_bytes().to_vec(), guard })
}

#[cfg(test)]
mod tests {
    use plumora_look::link::Guard;

    use super::net;

    #[test]
    fn a_hidden_network_needs_a_name_and_a_password_that_can_be_right() {
        assert_eq!(net("", "long enough"), None);
        assert_eq!(net("Home", "short"), None);
        // Thirteen letters of Thai are 39 bytes.
        assert_eq!(net(&"ก".repeat(13), ""), None);
        assert_eq!(net("Cafe", "").map(|net| net.guard), Some(Guard::Open));
        let net = net("My home ", "long enough").unwrap();
        assert_eq!((net.name.as_slice(), net.guard), (b"My home ".as_slice(), Guard::Password));
    }
}
