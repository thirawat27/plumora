//! What connects the computer, and what could.

use std::path::Path;

use alovira::{ResponseExt, TextField, Ui, Widgets, icons};
use plumora_base::complain;
use plumora_look::link::{
    Act, Failed, Guard, Net, Network, NetworkAct, Secret, Stand, Target, Trouble, Tunnel, Way, Why,
};
use plumora_look::programs::open;
use plumora_look::words::to_say;

use crate::here::Here;
use crate::pages::{hotspot, invite, places, scan, veiled};
use crate::rows::{card, missing, row, toggle};

const RADIO: &str = to_say("Wi-Fi");
const AIRPLANE: &str = to_say("Airplane mode");
const NETS: &str = to_say("Networks nearby");
const VPN: &str = to_say("VPN");

pub const FINDS: &[&str] = &[
    RADIO,
    AIRPLANE,
    NETS,
    VPN,
    hotspot::HOTSPOT,
    veiled::HIDDEN,
    scan::SCAN,
    places::PLACES,
    to_say("Cable"),
    to_say("Password"),
];

pub fn draw(ui: &mut Ui, here: &mut Here) {
    let Some(network) = here.computer.network.clone().filter(|network| network.is_there) else {
        let text = here.say("Nobody looks after the networks. It needs NetworkManager.");
        return missing(ui, here, &text);
    };
    card(ui, here, |ui, here| state(ui, here, &network));
    if let Some(failed) = &network.failed {
        let why = here.say(why(failed));
        ui.add(alovira::Banner::warning(why.as_str()));
        ui.space(6.0);
    }
    if network.radio.is_some_and(|radio| radio.is_on) {
        let heading = here.say(NETS);
        here.heading(ui, &heading);
        card(ui, here, |ui, here| {
            if network.nets.is_empty() {
                let text = here.say("No network can be heard.");
                ui.space(10.0);
                here.note(ui, &text);
                ui.space(10.0);
            }
            for net in &network.nets {
                ui.keyed((&net.id.name, net.id.guard as u8), |ui| one(ui, here, net));
            }
            row(ui, here, &here.say("Is yours not here?"), "", |ui, here| {
                if ui.button(&*here.say("Search again")).clicked {
                    here.act(Act::Network(NetworkAct::Search));
                }
                veiled::way(ui, here);
            });
            scan::way(ui, here);
        });
        veiled::draw(ui, here);
        scan::draw(ui, here);
    }
    if network.radio.is_some() {
        places::all(ui, here, &network);
    }
    hotspot::draw(ui, here, &network);
    if !network.tunnels.is_empty() {
        let heading = here.say(VPN);
        here.heading(ui, &heading);
        card(ui, here, |ui, here| network.tunnels.iter().for_each(|it| tunnel(ui, here, it)));
    }
}

fn state(ui: &mut Ui, here: &mut Here, network: &Network) {
    let name = match &network.way {
        Some(Way::Cable) => here.say("Cable"),
        Some(Way::Radio { name, .. }) => name.clone(),
        Some(Way::Mobile) => here.say("Mobile network"),
        None => here.say("No network"),
    };
    let note = match (&network.way, network.trouble) {
        (_, Some(Trouble::Portal)) => here.say("A web page wants something first"),
        (_, Some(Trouble::NoInternet)) => here.say("No internet"),
        (Some(_), None) => here.say("Connected"),
        (None, None) if network.begins => here.say("Connecting"),
        (None, None) => String::new(),
    };
    row(ui, here, &name, &note, |ui, here| {
        if let Some(page) = &network.login
            && ui.button(here.say("Open the login page")).clicked
            && let Err(error) = open(Path::new(page))
        {
            complain!("plumora-settings: {error}");
        }
    });
    if let Some(radio) = network.radio {
        let name = here.say(RADIO);
        let note = if radio.is_allowed { String::new() } else { here.say("A switch at the computer keeps it off") };
        row(ui, here, &name, &note, |ui, here| {
            ui.enabled(radio.is_allowed, |ui| {
                if let Some(is) = toggle(ui, &name, radio.is_on) {
                    here.act(Act::Network(NetworkAct::Radio(is)));
                }
            });
        });
    }
    if let Some(is_on) = here.computer.airplane {
        let (name, note) = (here.say(AIRPLANE), here.say("Wi-Fi, mobile networks and Bluetooth off at once"));
        row(ui, here, &name, &note, |ui, here| {
            if let Some(is) = toggle(ui, &name, is_on) {
                here.act(Act::Airplane(Some(is)));
            }
        });
    }
}

fn one(ui: &mut Ui, here: &mut Here, net: &Net) {
    let note = match (net.stand, net.id.guard, net.is_known) {
        (Stand::On, ..) => to_say("Connected"),
        (Stand::Begins, ..) => to_say("Connecting"),
        (Stand::Off, _, true) => to_say("Used before"),
        (Stand::Off, Guard::Open, _) => to_say("Open: everybody can read along"),
        (Stand::Off, Guard::Old, _) => to_say("Protected by WEP, which is broken"),
        (Stand::Off, Guard::Company, _) => to_say("Needs an account"),
        (Stand::Off, Guard::Password, _) => to_say("Needs a password"),
    };
    let note = here.say(note);
    let is_asked = here.computer.asked.as_ref().is_some_and(|(id, _)| *id == net.id);
    row(ui, here, &net.name, &note, |ui, here| {
        places::button(ui, here, net);
        if net.is_known {
            if matches!(net.id.guard, Guard::Open | Guard::Password) {
                invite::button(ui, here, &net.id.name, false);
            }
            let tip = here.say("Forget this network");
            if ui.icon_button(alovira::Icon::Trash).tooltip(ui, &tip).clicked {
                here.act(Act::Network(NetworkAct::Forget(net.id.clone())));
            }
        }
        if net.stand == Stand::Off {
            let join = here.say("Connect");
            if !is_asked && ui.button(&*join).clicked {
                if net.is_known || net.id.guard == Guard::Open {
                    here.act(Act::Network(NetworkAct::Join { net: net.id.clone(), password: None }));
                } else {
                    here.computer.asked = Some((net.id.clone(), String::new()));
                }
            }
        } else {
            let leave = here.say("Disconnect");
            if ui.button(&*leave).clicked {
                here.act(Act::Network(NetworkAct::Leave(Target::Net(net.id.clone()))));
            }
        }
        let place = ui.allocate(alovira::vec2(20.0, 20.0));
        let ink = ui.surface.text().fade(0.35 + 0.65 * f32::from(net.step) / 3.0);
        ui.painter().icon(place.center(), 20.0, icons::WIFI, ink);
    });
    if is_asked {
        password(ui, here, net);
    }
    places::draw(ui, here, &net.name);
    invite::draw(ui, here, &net.id.name, false);
}

fn password(ui: &mut Ui, here: &mut Here, net: &Net) {
    let Some((id, mut typed)) = here.computer.asked.take() else { return };
    let name = here.say("Password");
    let mut is_open = true;
    row(ui, here, &name, "", |ui, here| {
        let field = ui.add(TextField::new(name.as_str(), &mut typed).password().width(220.0));
        let join = here.say("Connect");
        let is_sent = field.submitted(ui) || ui.prominent_button(&*join).clicked;
        if is_sent && !typed.is_empty() {
            let password = Some(Secret(std::mem::take(&mut typed)));
            here.act(Act::Network(NetworkAct::Join { net: net.id.clone(), password }));
            is_open = false;
        }
        let cancel = here.say("Cancel");
        if ui.button(&*cancel).clicked {
            is_open = false;
        }
    });
    if is_open {
        here.computer.asked = Some((id, typed));
    }
}

fn tunnel(ui: &mut Ui, here: &mut Here, tunnel: &Tunnel) {
    row(ui, here, &tunnel.name, "", |ui, here| {
        if let Some(is) = toggle(ui, &tunnel.name, tunnel.stand != Stand::Off) {
            let act = if is {
                NetworkAct::Tunnel(tunnel.id.clone())
            } else {
                NetworkAct::Leave(Target::Tunnel(tunnel.id.clone()))
            };
            here.act(Act::Network(act));
        }
    });
}

fn why(failed: &Failed) -> &'static str {
    match failed.why {
        Why::WrongPassword => to_say("The password is wrong."),
        Why::Refused => to_say("The network did not let the computer in. The password may be wrong."),
        Why::NoAddress => to_say("The network gave the computer no address."),
        Why::TooFar => to_say("The network is too far away."),
        Why::NotAllowed => to_say("You are not allowed to change the network."),
        Why::NeedsSettings => to_say("This network needs more than a password."),
        Why::CannotShare => to_say("Others cannot go online through this computer. It may need dnsmasq."),
        Why::Other if failed.what == Target::Hotspot => to_say("The hotspot did not start."),
        Why::Other => to_say("The network did not connect."),
    }
}
