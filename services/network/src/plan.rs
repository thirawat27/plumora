//! What has to be done so that somebody gets what they want.

use plumora_link::{Failed, Guard, NetId, NetworkAct, Secret, Target, Why};

use crate::world::World;

/// Where there is no path.
pub const NONE: &str = "/";
/// A shorter password is none, but for the newest networks.
const SHORTEST: usize = 8;

#[derive(Debug, PartialEq)]
pub enum Job {
    Radio(bool),
    /// With all these devices.
    Search(Vec<String>),
    /// Makes a connection, and uses it.
    Add {
        net: Vec<u8>,
        key: Key,
        is_hidden: bool,
        device: String,
        point: String,
    },
    /// Uses a saved connection.
    Use {
        connection: String,
        device: String,
        password: Option<Secret>,
    },
    /// Ends an active connection.
    End(String),
    /// Deletes saved ones.
    Delete(Vec<String>),
}

#[derive(Debug, PartialEq)]
pub enum Key {
    Nothing,
    /// Without a password, but nobody can read it.
    Veiled,
    Password(Secret),
    /// In the newest way only.
    Newest(Secret),
}

/// Nothing is what is done already.
pub fn plan(world: &World, does: NetworkAct) -> Result<Option<Job>, Failed> {
    Ok(match does {
        NetworkAct::Radio(on) => Some(Job::Radio(on)),
        NetworkAct::Search => Some(Job::Search(world.radios().map(str::to_string).collect())),
        NetworkAct::Join { net, password } => {
            Some(join(world, &net, password).map_err(|why| Failed { what: Target::Net(net), why })?)
        }
        NetworkAct::Tunnel(id) => match world.tunnel(&id) {
            Some(path) => Some(Job::Use { connection: path.to_string(), device: NONE.to_string(), password: None }),
            None => return Err(Failed { what: Target::Tunnel(id), why: Why::Other }),
        },
        NetworkAct::Leave(Target::Net(net)) => {
            let used = world.nets().into_iter().find(|heard| heard.net.id == net);
            used.filter(|heard| !heard.active.is_empty() && heard.active != NONE).map(|heard| Job::End(heard.active))
        }
        NetworkAct::Leave(Target::Tunnel(id)) => {
            let active = world.tunnel(&id).and_then(|path| world.active_for(path));
            active.map(|active| Job::End(active.to_string()))
        }
        NetworkAct::Forget(net) => Some(world.known_for(&net)).filter(|known| !known.is_empty()).map(Job::Delete),
    })
}

fn join(world: &World, id: &NetId, password: Option<Secret>) -> Result<Job, Why> {
    let heard = world.nets().into_iter().find(|heard| heard.net.id == *id && !heard.point.is_empty());
    let device = heard.as_ref().map(|heard| heard.device.clone());
    let device = device.or_else(|| world.radios().next().map(str::to_string)).ok_or(Why::Other)?;
    let is_newest = heard.as_ref().is_some_and(|heard| heard.is_newest);
    let is_short = |Secret(password): &Secret| password.len() < if is_newest { 1 } else { SHORTEST };
    if id.guard == Guard::Password && password.as_ref().is_some_and(is_short) {
        return Err(Why::WrongPassword);
    }
    if let Some(connection) = world.known_for(id).pop() {
        return Ok(Job::Use { connection, device, password });
    }
    let key = match (id.guard, password) {
        (Guard::Open, _) if heard.as_ref().is_some_and(|heard| heard.is_veiled) => Key::Veiled,
        (Guard::Open, _) => Key::Nothing,
        (Guard::Password, Some(password)) if is_newest => Key::Newest(password),
        (Guard::Password, Some(password)) => Key::Password(password),
        (Guard::Password, None) => return Err(Why::WrongPassword),
        (Guard::Company | Guard::Old, _) => return Err(Why::NeedsSettings),
    };
    let is_hidden = heard.is_none();
    let point = heard.map_or_else(|| NONE.to_string(), |heard| heard.point);
    Ok(Job::Add { net: id.name.clone(), key, is_hidden, device, point })
}

#[cfg(test)]
mod tests {
    use plumora_link::{Failed, Guard, NetId, NetworkAct, Secret, Target, Why};

    use super::{Job, Key, NONE, plan};
    use crate::know::Known;
    use crate::world::tests::{at_home, known};

    fn id(name: &str, guard: Guard) -> NetId {
        NetId { name: name.into(), guard }
    }

    fn join(net: NetId, password: Option<&str>) -> NetworkAct {
        NetworkAct::Join { net, password: password.map(|password| Secret(password.into())) }
    }

    fn why(does: NetworkAct) -> Why {
        plan(&at_home(), does).unwrap_err().why
    }

    #[test]
    fn a_new_network_is_joined_as_it_wants() {
        let mut world = at_home();
        let add = |net, password, wanted: Key, wanted_point: &str| {
            let job = plan(&world, join(net, password)).unwrap().unwrap();
            let Job::Add { key, is_hidden, device, point, .. } = job else { panic!("{job:?}") };
            assert_eq!((key, is_hidden, point.as_str()), (wanted, wanted_point == NONE, wanted_point));
            assert_eq!(device, "/radio");
        };
        let password = || Secret("correct horse".into());
        add(id("Home", Guard::Open), None, Key::Nothing, "/point/3");
        add(id("Cafe", Guard::Open), None, Key::Veiled, "/point/8");
        add(id("Cellar", Guard::Password), Some("correct horse"), Key::Password(password()), NONE);
        world.go("/known/3");
        let job = plan(&world, join(id("Grandma", Guard::Password), Some("tea"))).unwrap();
        assert!(matches!(job, Some(Job::Add { key: Key::Newest(_), .. })), "{job:?}");
    }

    #[test]
    fn what_cannot_work_is_not_tried() {
        assert_eq!(why(join(id("Cellar", Guard::Password), None)), Why::WrongPassword);
        assert_eq!(why(join(id("Home", Guard::Password), Some("short"))), Why::WrongPassword);
        assert_eq!(why(join(id("Work", Guard::Company), None)), Why::NeedsSettings);
        let gone = plan(&at_home(), NetworkAct::Tunnel("gone".into()));
        assert_eq!(gone, Err(Failed { what: Target::Tunnel("gone".into()), why: Why::Other }));
    }

    #[test]
    fn what_is_known_is_used_ended_and_forgotten() {
        let mut world = at_home();
        world.learn("/known/9", Known { kind: "vpn".into(), uuid: "u".into(), ..known("Work", Guard::Open) });
        let home = id("Home", Guard::Password);
        let job = plan(&world, join(home.clone(), None)).unwrap();
        let used = |connection: &str, device: &str| {
            Some(Job::Use { connection: connection.into(), device: device.into(), password: None })
        };
        assert_eq!(job, used("/known/2", "/radio"));
        assert_eq!(plan(&world, NetworkAct::Tunnel("u".into())), Ok(used("/known/9", NONE)));
        let leave = plan(&world, NetworkAct::Leave(Target::Net(home.clone())));
        assert_eq!(leave, Ok(Some(Job::End("/active".into()))));
        assert_eq!(plan(&world, NetworkAct::Leave(Target::Tunnel("u".into()))), Ok(None));
        let forget = plan(&world, NetworkAct::Forget(home));
        assert_eq!(forget, Ok(Some(Job::Delete(vec!["/known/1".into(), "/known/2".into()]))));
        assert_eq!(plan(&world, NetworkAct::Forget(id("Home", Guard::Open))), Ok(None));
    }
}
