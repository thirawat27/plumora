//! What counts more: a battery that lasts, or a computer that is fast. `power-profiles-daemon` knows it, or `tuned`,
//! which says the same.

use std::collections::HashMap;

use plumora_link::Plan;
use zbus::{Connection, Variant};

const PROPERTIES: &str = "org.freedesktop.DBus.Properties";

/// The service has had two names, and offers both of them for now.
#[derive(Clone, Copy)]
pub struct Names {
    pub name: &'static str,
    path: &'static str,
}

pub const NAMES: [Names; 2] = [
    Names { name: "org.freedesktop.UPower.PowerProfiles", path: "/org/freedesktop/UPower/PowerProfiles" },
    Names { name: "net.hadess.PowerProfiles", path: "/net/hadess/PowerProfiles" },
];

const WORDS: [(Plan, &str); 3] =
    [(Plan::Saver, "power-saver"), (Plan::Balanced, "balanced"), (Plan::Fast, "performance")];

pub struct Plans {
    names: Names,
    pub now: Option<Plan>,
    pub all: Vec<Plan>,
}

pub fn ask(connection: &Connection, names: Names) -> Option<Plans> {
    let Names { name, path } = names;
    let answer = zbus::block_on(connection.call_method(Some(name), path, Some(PROPERTIES), "GetAll", &(name,))).ok()?;
    let body = answer.body();
    let values = body.deserialize::<HashMap<String, Variant<'_>>>().ok()?;
    let (now, all) = read(&values);
    (!all.is_empty()).then_some(Plans { names, now, all })
}

fn read(values: &HashMap<String, Variant<'_>>) -> (Option<Plan>, Vec<Plan>) {
    let plan = |value: Option<&Variant<'_>>| {
        let Some(Variant::Str(word)) = value else { return None };
        WORDS.iter().find(|(_, known)| *known == word.as_str()).map(|(plan, _)| *plan)
    };
    let mut all = Vec::new();
    if let Some(Variant::Array(profiles)) = values.get("Profiles") {
        for profile in profiles.iter() {
            let Ok(profile) = profile.try_clone().and_then(HashMap::<String, Variant<'_>>::try_from) else { continue };
            all.extend(plan(profile.get("Profile")));
        }
    }
    all.sort_unstable();
    all.dedup();
    (plan(values.get("ActiveProfile")), all)
}

pub fn set(connection: &Connection, plans: &Plans, plan: Plan) -> zbus::Result<()> {
    let Names { name, path } = plans.names;
    let word = WORDS.iter().find(|(known, _)| *known == plan).map_or("balanced", |(_, word)| word);
    let about = (name, "ActiveProfile", Variant::from(word));
    zbus::block_on(connection.call_method(Some(name), path, Some(PROPERTIES), "Set", &about))?;
    Ok(())
}
