//! Why there is no internet. One thing needs the one before it, so only the first that is broken is told.

use plumora_link::{Act, Network, NetworkAct, Target, Trouble, Why};
use plumora_words::to_say;

use crate::finding::{About, Finding, Mend};
use crate::ground::Ground;

const NEAR: &str = to_say("Ask whoever looks after the network, or start the router anew");

/// `airplane` is whether all radios are off, if there are any.
pub fn network(is: Option<&Network>, airplane: Option<bool>, ground: &Ground) -> Option<Finding> {
    let new = |name, text, help| Finding::new(About::Network, name, text, help);
    let Some(is) = is.filter(|it| it.is_there) else {
        // Something else may look after it, and then nobody tells more than the kernel.
        let help = to_say("NetworkManager has to run for Wi-Fi and the settings of the network");
        return (!ground.has_way).then(|| new("no-service", to_say("Nobody looks after the networks"), help));
    };
    if is.begins && is.way.is_none() {
        let text = to_say("The computer is just connecting");
        return Some(new("begins", text, to_say("That can take half a minute")));
    }
    if is.way.is_none() {
        return Some(no_link(is, airplane));
    }
    if is.trouble == Some(Trouble::Portal) {
        let text = to_say("The network wants you to log in on a web page");
        let found = new("portal", text, to_say("That is usual in hotels, trains and cafes"));
        return Some(match &is.login {
            Some(page) => found.mend(Mend::Site(page.clone())),
            None => found.mend(Mend::Page("network")),
        });
    }
    // Whoever can reach the internet has all of the rest.
    is.trouble?;
    Some(if !ground.has_address {
        new("no-address", to_say("The network gives the computer no address"), NEAR)
    } else if !ground.has_way {
        new("no-gateway", to_say("The network has no way to others"), NEAR)
    } else if let Some(gateway) = ground.gateway.filter(|_| ground.is_gateway_silent) {
        let text = to_say("The router does not answer ({address})");
        new("gateway", text, to_say("Start it anew, or go nearer to it")).with("address", gateway.to_string())
    } else if ground.names.is_empty() {
        let help = to_say("Without one no page is found by its name");
        new("no-names", to_say("No server for names (DNS) is set"), help)
    } else if ground.are_names_silent {
        let help = to_say("No page is found by its name. Another server may help, such as that of the router");
        let address = ground.names[0].to_string();
        new("names", to_say("The server for names (DNS) does not answer: {address}"), help).with("address", address)
    } else {
        let help = to_say("Start the router anew, or ask the company that brings the internet to you");
        new("outside", to_say("The network works, but it has no internet itself"), help)
    })
}

/// Nothing connects the computer.
fn no_link(is: &Network, airplane: Option<bool>) -> Finding {
    let new = |name, text, help| Finding::new(About::Network, name, text, help);
    let page = Mend::Page("network");
    if airplane == Some(true) {
        let help = to_say("It keeps Wi-Fi, mobile networks and Bluetooth off");
        return new("airplane", to_say("Airplane mode is on"), help).does(Act::Airplane(Some(false)));
    }
    let Some(radio) = is.radio else {
        let text = to_say("No cable is plugged in, and the computer has no Wi-Fi");
        return new("no-cable", text, to_say("If it should have Wi-Fi, its driver may be missing")).mend(page);
    };
    if !radio.is_allowed {
        let help = to_say("Look for a switch at the side, or a key with an antenna");
        return new("switch", to_say("A switch at the computer keeps Wi-Fi off"), help);
    }
    if !radio.is_on {
        let help = to_say("No cable is plugged in either");
        return new("radio", to_say("Wi-Fi is off"), help).does(Act::Network(NetworkAct::Radio(true)));
    }
    let choose = to_say("Choose a network, and type its password if it wants one");
    if let Some(failed) = is.failed.as_ref().filter(|failed| matches!(failed.what, Target::Net(_))) {
        let (name, text, help) = match failed.why {
            Why::WrongPassword => ("password", to_say("The password for the network was wrong"), choose),
            Why::NoAddress => ("no-address", to_say("The network gives the computer no address"), NEAR),
            Why::TooFar => ("far", to_say("The network is too far away"), to_say("Go nearer to it")),
            _ => ("refused", to_say("The network has not let the computer in"), choose),
        };
        return new(name, text, help).mend(page);
    }
    if is.nets.is_empty() {
        return new("no-nets", to_say("No Wi-Fi network can be heard here"), to_say("Go nearer to it")).mend(page);
    }
    new("not-joined", to_say("The computer is not connected to any network"), choose).mend(page)
}

#[cfg(test)]
mod tests {
    use plumora_link::{Act, Failed, Net, NetId, Network, NetworkAct, Radio, Stand, Target, Trouble, Way, Why};

    use super::network;
    use crate::finding::Mend;
    use crate::ground::Ground;

    fn good() -> Ground {
        let (gateway, names) = (Some([10, 0, 0, 1].into()), vec![[10, 0, 0, 1].into()]);
        Ground { has_address: true, has_way: true, gateway, names, ..Ground::default() }
    }

    fn radio(is_on: bool, is_allowed: bool) -> Network {
        Network { is_there: true, radio: Some(Radio { is_on, is_allowed }), ..Network::default() }
    }

    fn name(is: &Network, airplane: Option<bool>, ground: &Ground) -> Option<&'static str> {
        network(Some(is), airplane, ground).map(|it| it.name)
    }

    #[test]
    fn without_a_link_it_says_how_to_get_one() {
        let none = Ground::default();
        assert_eq!(network(None, None, &none).unwrap().name, "no-service");
        assert!(network(Some(&Network::default()), None, &good()).is_none());
        assert_eq!(name(&radio(false, true), Some(true), &none), Some("airplane"));
        assert_eq!(name(&radio(false, false), Some(false), &none), Some("switch"));
        let off = network(Some(&radio(false, true)), None, &none).unwrap();
        assert_eq!((off.name, off.mend), ("radio", Some(Mend::Does(Act::Network(NetworkAct::Radio(true))))));
        assert_eq!(name(&Network { radio: None, ..radio(true, true) }, None, &none), Some("no-cable"));
        assert_eq!(name(&radio(true, true), None, &none), Some("no-nets"));
        let id = NetId { name: b"home".to_vec(), guard: plumora_link::Guard::Password };
        let net = Net { id: id.clone(), name: "home".into(), step: 2, stand: Stand::Off, is_known: false };
        let mut is = Network { nets: vec![net], ..radio(true, true) };
        assert_eq!(name(&is, None, &none), Some("not-joined"));
        is.failed = Some(Failed { what: Target::Net(id), why: Why::WrongPassword });
        assert_eq!(name(&is, None, &none), Some("password"));
        is.begins = true;
        assert_eq!(name(&is, None, &none), Some("begins"));
    }

    #[test]
    fn with_a_link_the_first_that_is_broken_is_told() {
        let mut is = Network { way: Some(Way::Cable), ..radio(true, true) };
        assert_eq!(name(&is, None, &Ground::default()), None);
        is.trouble = Some(Trouble::NoInternet);
        let mut ground = Ground { are_names_silent: true, is_gateway_silent: true, ..Ground::default() };
        assert_eq!(name(&is, None, &ground), Some("no-address"));
        ground.has_address = true;
        assert_eq!(name(&is, None, &ground), Some("no-gateway"));
        (ground.has_way, ground.gateway) = (true, good().gateway);
        assert_eq!(name(&is, None, &ground), Some("gateway"));
        ground.is_gateway_silent = false;
        assert_eq!(name(&is, None, &ground), Some("no-names"));
        ground.names = good().names;
        assert_eq!(name(&is, None, &ground), Some("names"));
        assert_eq!(name(&is, None, &good()), Some("outside"));
        (is.trouble, is.login) = (Some(Trouble::Portal), Some("http://login.test/".into()));
        let found = network(Some(&is), None, &ground).unwrap();
        assert_eq!((found.name, found.mend), ("portal", Some(Mend::Site("http://login.test/".into()))));
    }
}
