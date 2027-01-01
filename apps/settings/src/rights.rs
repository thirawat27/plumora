//! What programs in a box may do. They ask once, and `xdg-permission-store` keeps the answers for all portals. The
//! portal of Flatpak knows which of them go on without a window.

use std::collections::HashMap;

use plumora_base::clean;
use zbus::{Connection, Message, OwnedVariant};

use crate::command::run;
use crate::service::{Why, change_on_session, read_on_session};

const STORE: &str = "org.freedesktop.impl.portal.PermissionStore";
const STORE_PLACE: &str = "/org/freedesktop/impl/portal/PermissionStore";
const MONITOR: &str = "org.freedesktop.background.Monitor";
const MONITOR_PLACE: &str = "/org/freedesktop/background/monitor";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum What {
    Camera,
    Microphone,
    Place,
    Screenshot,
    Background,
    Notices,
}

impl What {
    const ALL: [Self; 6] =
        [Self::Camera, Self::Microphone, Self::Place, Self::Screenshot, Self::Background, Self::Notices];

    /// The table and the name in it.
    const fn kept(self) -> (&'static str, &'static str) {
        match self {
            Self::Camera => ("devices", "camera"),
            Self::Microphone => ("devices", "microphone"),
            Self::Place => ("location", "location"),
            Self::Screenshot => ("screenshot", "screenshot"),
            Self::Background => ("background", "background"),
            Self::Notices => ("notifications", "notification"),
        }
    }

    /// The words that stand for it in the store. A place comes with how exact it is and when it was used last.
    fn words(self, may: bool) -> Vec<&'static str> {
        match (self, may) {
            (Self::Place, true) => vec!["EXACT", "0"],
            (Self::Place, false) => vec!["NONE", "0"],
            (_, true) => vec!["yes"],
            (_, false) => vec!["no"],
        }
    }
}

/// An answer that somebody has given.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Right {
    /// The id of the program.
    pub program: String,
    pub what: What,
    pub may: bool,
}

/// A program of Flatpak that goes on without a window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Behind {
    pub program: String,
    /// What it says of itself.
    pub does: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rights {
    pub all: Vec<Right>,
    pub behind: Vec<Behind>,
}

/// Without one of the two services its part is empty.
pub fn read() -> Result<Rights, Why> {
    read_on_session(|connection| {
        let mut all: Vec<Right> = What::ALL.into_iter().flat_map(|what| rights(connection, what)).collect();
        all.sort();
        Ok(Rights { all, behind: behind(connection).unwrap_or_default() })
    })
}

type Kept = (HashMap<String, Vec<String>>, OwnedVariant);

fn rights(connection: &Connection, what: What) -> Vec<Right> {
    // It fails as long as nobody was asked for this.
    let kept = call(connection, "Lookup", &what.kept()).and_then(|told| told.body().deserialize::<Kept>());
    kept.map(|(all, _)| of(what, all)).unwrap_or_default()
}

fn of(what: What, all: HashMap<String, Vec<String>>) -> Vec<Right> {
    let one = |(program, words): (String, Vec<String>)| {
        let may = match words.first()?.as_str() {
            "no" | "NONE" => false,
            // Each time somebody is asked again, so there is nothing to take back.
            "ask" => return None,
            _ => true,
        };
        // Programs without a box have no name there, and all of them share one answer.
        (!program.is_empty()).then_some(Right { program, what, may })
    };
    all.into_iter().filter_map(one).collect()
}

fn behind(connection: &Connection) -> zbus::Result<Vec<Behind>> {
    let asked = (MONITOR, "BackgroundApps");
    let properties = Some("org.freedesktop.DBus.Properties");
    let told = zbus::block_on(connection.call_method(Some(MONITOR), MONITOR_PLACE, properties, "Get", &asked))?;
    let all = told.body().deserialize::<OwnedVariant>()?;
    Ok(Vec::<HashMap<String, OwnedVariant>>::try_from(all)?.iter().filter_map(one_behind).collect())
}

fn one_behind(is: &HashMap<String, OwnedVariant>) -> Option<Behind> {
    let text = |name: &str| is.get(name).and_then(|value| <&str>::try_from(&**value).ok()).map(clean);
    Some(Behind { program: text("app_id")?, does: text("message").unwrap_or_default() })
}

pub fn allow(right: &Right, may: bool) -> Result<(), Why> {
    let (table, name) = right.what.kept();
    let about = (table, false, name, right.program.as_str(), right.what.words(may));
    change_on_session(|connection| call(connection, "SetPermission", &about).map(drop))
}

/// It has to ask again.
pub fn forget(right: &Right) -> Result<(), Why> {
    let (table, name) = right.what.kept();
    let about = (table, name, right.program.as_str());
    change_on_session(|connection| call(connection, "DeletePermission", &about).map(drop))
}

pub fn end(program: &str) -> Result<(), Why> {
    run("flatpak", &["kill", program]).map(drop)
}

fn call<B>(connection: &Connection, what: &str, about: &B) -> zbus::Result<Message>
where
    B: serde::Serialize + zbus::DynamicType,
{
    zbus::block_on(connection.call_method(Some(STORE), STORE_PLACE, Some(STORE), what, about))
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use zbus::{OwnedVariant, Str};

    use super::{Right, What, of, one_behind};

    #[test]
    fn answers_are_read_as_the_portals_keep_them() {
        let read = |what, program: &str, words: &[&str]| {
            let words = words.iter().map(ToString::to_string).collect();
            of(what, HashMap::from([(program.to_string(), words)])).pop()
        };
        let right = |what, may| Some(Right { program: "org.a.B".into(), what, may });
        assert_eq!(read(What::Camera, "org.a.B", &["yes"]), right(What::Camera, true));
        assert_eq!(read(What::Background, "org.a.B", &["no"]), right(What::Background, false));
        assert_eq!(read(What::Place, "org.a.B", &["NONE", "0"]), right(What::Place, false));
        assert_eq!(read(What::Place, "org.a.B", &["STREET", "17"]), right(What::Place, true));
        assert_eq!(read(What::Screenshot, "org.a.B", &["ask"]), None);
        assert_eq!((read(What::Camera, "org.a.B", &[]), read(What::Camera, "", &["yes"])), (None, None));
    }

    #[test]
    fn whatever_is_set_is_read_the_same() {
        for what in What::ALL {
            for may in [true, false] {
                let words = what.words(may).into_iter().map(String::from).collect();
                assert_eq!(of(what, HashMap::from([("a".into(), words)]))[0].may, may);
            }
        }
    }

    #[test]
    fn a_program_in_the_background_says_what_it_does() {
        let text = |text: &str| OwnedVariant::from(Str::from(text.to_string()));
        let is = HashMap::from([("app_id".to_string(), text("org.a.B")), ("message".to_string(), text("Syncs\nall"))]);
        let it = one_behind(&is).unwrap();
        assert!(it.program == "org.a.B" && !it.does.contains('\n') && it.does.starts_with("Syncs"));
        assert!(one_behind(&HashMap::new()).is_none());
    }
}
