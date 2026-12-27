//! Things on the desktop: what each of them is, and where it stands. Nothing here draws.

use crate::extensions::manifest;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

/// The large clock, which every screen has. All others count from 1.
pub const CLOCK: u32 = 0;
/// More than this nobody can find again.
pub const MOST: usize = 40;
/// What stands beside each other stands in line.
const STEP: f32 = 8.0;

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    /// The large one, without a ground.
    Large,
    /// The time in a zone, or here without one, with a name for it, and with hands or numbers.
    Clock {
        zone: String,
        name: String,
        hands: bool,
    },
    /// A picture, or the pictures in a folder.
    Photo(PathBuf),
    /// The name of its file, without the end.
    Note(String),
    Launcher(String),
    Month,
    Media,
    Resources,
    Extension(String),
}

/// Where something stands: this far from the nearest edges, so that it stays there on a larger screen.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Place {
    pub right: bool,
    pub bottom: bool,
    pub across: f32,
    pub down: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Thing {
    pub id: u32,
    pub kind: Kind,
    /// The name of its screen, or nothing for the first one.
    pub screen: String,
    pub place: Place,
    /// Small, usual or large.
    pub size: usize,
    pub locked: bool,
}

impl Kind {
    /// How large it is, without the room for its shadow.
    pub fn size(&self, size: usize) -> (f32, f32) {
        let ((width, height), steps): ((f32, f32), [f32; 3]) = match self {
            Self::Large => ((400.0, 112.0), [0.75, 1.0, 1.4]),
            Self::Clock { hands: true, .. } => ((168.0, 196.0), [0.8, 1.0, 1.35]),
            Self::Clock { .. } => ((208.0, 100.0), [0.85, 1.0, 1.3]),
            Self::Photo(_) => ((300.0, 220.0), [0.65, 1.0, 1.6]),
            Self::Note(_) => ((264.0, 220.0), [0.8, 1.0, 1.4]),
            Self::Launcher(_) => ((96.0, 104.0), [0.85, 1.0, 1.3]),
            Self::Month => ((300.0, 272.0), [0.88, 1.0, 1.2]),
            Self::Media => ((320.0, 88.0), [0.9, 1.0, 1.2]),
            Self::Resources => ((248.0, 176.0), [0.9, 1.0, 1.2]),
            Self::Extension(_) => ((300.0, 200.0), [0.8, 1.0, 1.35]),
        };
        let step = steps[size.min(2)];
        ((width * step).round(), (height * step).round())
    }

    fn name(&self) -> &'static str {
        match self {
            Self::Large => "large",
            Self::Clock { .. } => "clock",
            Self::Photo(_) => "photo",
            Self::Note(_) => "note",
            Self::Launcher(_) => "launcher",
            Self::Month => "month",
            Self::Media => "media",
            Self::Resources => "resources",
            Self::Extension(_) => "extension",
        }
    }
}

impl Place {
    /// What stands with its corner here in such a room, both with the room around them.
    pub fn of((left, top): (f32, f32), (width, height): (f32, f32), room: (f32, f32)) -> Self {
        let line = |at: f32| (at / STEP).round() * STEP;
        let fit = |at: f32, own: f32, all: f32| line(at.max(0.0)).min((all - own).max(0.0));
        let (left, top) = (fit(left, width, room.0), fit(top, height, room.1));
        let (from_right, from_bottom) = (room.0 - left - width, room.1 - top - height);
        let (right, bottom) = (from_right < left, from_bottom < top);
        let across = if right { line(from_right.max(0.0)) } else { left };
        let down = if bottom { line(from_bottom.max(0.0)) } else { top };
        Self { right, bottom, across, down }
    }

    /// The corner at the left and above, also where the room is too small for it.
    pub fn corner(&self, (width, height): (f32, f32), room: (f32, f32)) -> (f32, f32) {
        let at = |end: bool, by: f32, own: f32, all: f32| {
            let at = if end { all - own - by } else { by };
            at.clamp(0.0, (all - own).max(0.0))
        };
        (at(self.right, self.across, width, room.0), at(self.bottom, self.down, height, room.1))
    }
}

/// The large clock as it was from the start.
pub fn usual_clock() -> Thing {
    let place = Place { right: true, bottom: true, across: 12.0, down: 12.0 };
    Thing { id: CLOCK, kind: Kind::Large, screen: String::new(), place, size: 1, locked: true }
}

/// The corner and the size of something that is there already.
pub type Taken = ((f32, f32), (f32, f32));

/// Where there is room for something new: at the end of the screen first, from above to below, where neither
/// the icons nor the other things are. All are the corner and the size, with the room around them.
pub fn free_place(own: (f32, f32), room: (f32, f32), others: &[Taken]) -> Place {
    let is_free = |(left, top): (f32, f32)| {
        others.iter().all(|((x, y), (width, height))| {
            left >= x + width || x >= &(left + own.0) || top >= y + height || y >= &(top + own.1)
        })
    };
    let steps = |all: f32, own: f32| ((all - own).max(0.0) / STEP) as usize;
    for column in (0..=steps(room.0, own.0)).rev() {
        for row in 0..=steps(room.1, own.1) {
            let at = (column as f32 * STEP, row as f32 * STEP);
            if is_free(at) {
                return Place::of(at, own, room);
            }
        }
    }
    // It is full: a little further than the last one, so that both can be seen.
    let by = (others.len() % 8) as f32 * 3.0 * STEP;
    Place::of(((room.0 - own.0) / 2.0 - by, by), own, room)
}

pub fn write(all: &[Thing]) -> String {
    let write = |thing: &Thing| {
        let mut one = json!({
            "id": thing.id,
            "kind": thing.kind.name(),
            "screen": thing.screen,
            "right": thing.place.right,
            "bottom": thing.place.bottom,
            "across": thing.place.across,
            "down": thing.place.down,
            "size": thing.size,
            "locked": thing.locked,
        });
        match &thing.kind {
            Kind::Clock { zone, name, hands } => {
                (one["zone"], one["name"], one["hands"]) = (json!(zone), json!(name), json!(hands));
            }
            Kind::Photo(path) => one["what"] = json!(path.to_string_lossy()),
            Kind::Note(what) | Kind::Launcher(what) | Kind::Extension(what) => one["what"] = json!(what),
            _ => {}
        }
        one
    };
    format!("{:#}\n", Value::Array(all.iter().map(write).collect()))
}

/// Whatever is wrong in the file is left out.
pub fn read(text: &str) -> Vec<Thing> {
    let Ok(Value::Array(all)) = serde_json::from_str(text) else { return vec![usual_clock()] };
    let mut things: Vec<Thing> = Vec::new();
    for one in all.iter().filter_map(read_one) {
        if things.len() < MOST && things.iter().all(|known| known.id != one.id) {
            things.push(one);
        }
    }
    if things.iter().all(|thing| thing.id != CLOCK) {
        things.insert(0, usual_clock());
    }
    things
}

fn read_one(one: &Value) -> Option<Thing> {
    let text =
        |key: &str| one[key].as_str().filter(|text| !text.contains(char::is_control)).map(str::to_string);
    let far = |key: &str| one[key].as_f64().filter(|by| (0.0..20_000.0).contains(by)).map(|by| by as f32);
    let kind = match one["kind"].as_str()? {
        "large" => Kind::Large,
        "clock" => Kind::Clock {
            zone: text("zone").filter(|zone| is_zone(zone)).unwrap_or_default(),
            name: text("name").unwrap_or_default().chars().take(40).collect(),
            hands: one["hands"] == true,
        },
        "photo" => Kind::Photo(text("what").map(PathBuf::from).filter(|path| path.is_absolute())?),
        "note" => Kind::Note(text("what").filter(|name| is_note(name))?),
        "launcher" => Kind::Launcher(text("what")?),
        "month" => Kind::Month,
        "media" => Kind::Media,
        "resources" => Kind::Resources,
        "extension" => Kind::Extension(text("what").filter(|id| manifest::is_id(id))?),
        _ => return None,
    };
    let id = one["id"].as_u64().filter(|id| *id < 1 << 30)? as u32;
    ((id == CLOCK) == (kind == Kind::Large)).then_some(())?;
    Some(Thing {
        id,
        kind,
        screen: text("screen").unwrap_or_default(),
        place: Place {
            right: one["right"] == true,
            bottom: one["bottom"] == true,
            across: far("across").unwrap_or(0.0),
            down: far("down").unwrap_or(0.0),
        },
        size: one["size"].as_u64().map_or(1, |size| size.min(2) as usize),
        locked: one["locked"] == true,
    })
}

/// A name such as `Asia/Tokyo`: it is a path below the folder of the zones.
pub fn is_zone(zone: &str) -> bool {
    let is_part = |part: &str| {
        !part.is_empty()
            && part.chars().all(|letter| letter.is_ascii_alphanumeric() || matches!(letter, '_' | '-' | '+'))
    };
    zone.len() < 80 && zone.split('/').all(is_part)
}

fn is_note(name: &str) -> bool {
    (1..40).contains(&name.len())
        && name.chars().all(|letter| letter.is_ascii_alphanumeric() || letter == '-')
}

/// The name of a place as people say it: `America/New_York` is `New York`.
pub fn name_of_zone(zone: &str) -> String {
    zone.rsplit('/').next().unwrap_or_default().replace('_', " ")
}

/// Where the notes are: plain text files, which other programs can read too.
pub fn notes() -> Option<PathBuf> {
    let own = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|folder| folder.is_absolute());
    let folder = own.or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/share")))?;
    Some(folder.join("plumora/notes"))
}

/// The pictures in a folder, or the one that was chosen.
pub fn photos(path: &Path) -> Vec<PathBuf> {
    if !path.is_dir() {
        return vec![path.to_path_buf()];
    }
    let is_photo = |path: &PathBuf| {
        let end = path.extension().map(|end| end.to_string_lossy().to_lowercase()).unwrap_or_default();
        matches!(end.as_str(), "png" | "jpg" | "jpeg" | "webp" | "gif")
    };
    let entries = path.read_dir().into_iter().flatten().flatten().take(20_000);
    let mut all: Vec<PathBuf> = entries.map(|entry| entry.path()).filter(is_photo).collect();
    all.sort();
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn things_come_back_as_they_were() {
        let kinds = [
            Kind::Large,
            Kind::Clock { zone: "Asia/Tokyo".to_string(), name: "แม่".to_string(), hands: true },
            Kind::Photo("/home/mali/Pictures".into()),
            Kind::Note("note-1".to_string()),
            Kind::Launcher("org.xfce.thunar".to_string()),
            Kind::Month,
            Kind::Media,
            Kind::Resources,
            Kind::Extension("org.example.hello".to_string()),
        ];
        let place = Place { right: true, bottom: false, across: 16.0, down: 240.0 };
        let thing = |(id, kind): (usize, Kind)| Thing {
            id: id as u32,
            kind,
            screen: "DP-1".to_string(),
            place,
            size: id % 3,
            locked: id % 2 == 0,
        };
        let all: Vec<Thing> = kinds.into_iter().enumerate().map(thing).collect();
        assert_eq!(read(&write(&all)), all);
    }

    #[test]
    fn a_broken_file_leaves_the_clock() {
        for text in
            ["", "{}", "[1, null, {}]", "[{\"id\":3,\"kind\":\"moon\"}]", "[{\"id\":0,\"kind\":\"month\"}]"]
        {
            assert_eq!(read(text), [usual_clock()], "{text}");
        }
        let bad = [
            r#"{"id":1,"kind":"note","what":"../../.bashrc"}"#,
            r#"{"id":1,"kind":"photo","what":"a.png"}"#,
            r#"{"id":1,"kind":"extension","what":"/etc"}"#,
            r#"{"id":-1,"kind":"month"}"#,
        ];
        for one in bad {
            assert_eq!(read(&format!("[{one}]")).len(), 1, "{one}");
        }
        let zone = read(r#"[{"id":1,"kind":"clock","zone":"../../etc/passwd","across":-5,"size":99}]"#);
        assert_eq!(zone[1].kind, Kind::Clock { zone: String::new(), name: String::new(), hands: false });
        assert_eq!((zone[1].place.across, zone[1].size), (0.0, 2));
        let twice = r#"{"id":1,"kind":"month"}"#;
        assert_eq!(read(&format!("[{twice},{twice}]")).len(), 2);
    }

    #[test]
    fn a_thing_keeps_its_distance_to_the_nearest_edge() {
        let (small, large, own) = ((1366.0, 702.0), (1920.0, 1014.0), (200.0, 100.0));
        let place = Place::of((1100.0, 40.0), own, small);
        assert!(place.right && !place.bottom);
        let corner = place.corner(own, large);
        assert_eq!((large.0 - corner.0, corner.1), (small.0 - 1104.0 + 2.0, 40.0));
        // It never leaves the screen, not even a small one.
        for at in [(-500.0, -500.0), (5000.0, 5000.0), (700.0, 5000.0)] {
            let place = Place::of(at, own, small);
            for room in [small, large, (150.0, 90.0)] {
                let (left, top) = place.corner(own, room);
                assert!(left >= 0.0 && left + own.0 <= room.0.max(own.0), "{at:?} {room:?}");
                assert!(top >= 0.0 && top + own.1 <= room.1.max(own.1), "{at:?} {room:?}");
            }
        }
    }

    #[test]
    fn something_new_finds_a_free_place() {
        let (room, own) = ((1366.0, 702.0), (300.0, 200.0));
        let icons = ((0.0, 0.0), (220.0, 702.0));
        let mut others = vec![icons, ((934.0, 558.0), (420.0, 132.0))];
        for _ in 0..8 {
            let corner = free_place(own, room, &others).corner(own, room);
            for ((x, y), (width, height)) in &others {
                let apart = corner.0 >= x + width - 9.0
                    || corner.0 + own.0 <= x + 9.0
                    || corner.1 >= y + height - 9.0
                    || corner.1 + own.1 <= y + 9.0;
                assert!(apart, "{corner:?} over {x} {y}");
            }
            others.push((corner, own));
        }
        // A full screen, and one that is too small.
        others.push(((0.0, 0.0), room));
        free_place(own, room, &others);
        free_place(own, (100.0, 50.0), &others);
    }

    #[test]
    fn a_zone_is_no_path() {
        assert!(is_zone("America/Argentina/Buenos_Aires") && is_zone("Etc/GMT+7"));
        for zone in ["", "/etc/passwd", "../a", "a//b", "a b"] {
            assert!(!is_zone(zone), "{zone}");
        }
        assert_eq!(name_of_zone("America/New_York"), "New York");
    }
}
