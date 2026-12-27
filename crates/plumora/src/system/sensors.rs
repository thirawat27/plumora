//! How the computer is held, and how bright the room is: iio-sensor-proxy.

use super::pointers::is_inner;
use super::screens::{screens, set_screens};
use super::wires::{self, Facts, Service};
use super::*;
use std::sync::atomic::{AtomicBool, Ordering};
use zbus::blocking::Connection;

pub const SENSORS: Service = ["net.hadess.SensorProxy", "/net/hadess/SensorProxy", "net.hadess.SensorProxy"];

/// Whether somebody wants to know how the computer is held, and how bright it is. A sensor that nobody
/// needs sleeps.
static WANTED: [AtomicBool; 2] = [AtomicBool::new(false), AtomicBool::new(false)];
const NAMES: [(&str, &str); 2] = [("HasAccelerometer", "Accelerometer"), ("HasAmbientLight", "Light")];

/// What the sensors know. `None` is a sensor that is not there.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Senses {
    /// A place in `TURNS`, or the last one while nobody can say how it is held.
    pub turn: Option<Option<usize>>,
    /// In lux.
    pub light: Option<Option<f64>>,
}

pub fn want(turn: bool, light: bool) {
    for (wanted, now) in WANTED.iter().zip([turn, light]) {
        wanted.store(now, Ordering::Relaxed);
    }
    if let Some(bus) = wires::system_bus() {
        claim(bus);
    }
}

/// Wakes the sensors that are wanted, and lets the others sleep.
pub fn claim(bus: &Connection) {
    if wires::owner(bus, SENSORS[0]).is_none() {
        return;
    }
    let facts = wires::facts(bus, SENSORS).unwrap_or_default();
    for (wanted, (is_there, name)) in WANTED.iter().zip(NAMES) {
        if wires::is_so(&facts, is_there) {
            let verb = if wanted.load(Ordering::Relaxed) { "Claim" } else { "Release" };
            if let Err(error) = wires::call::<_, ()>(bus, SENSORS, &format!("{verb}{name}"), &()) {
                eprintln!("the sensor stays as it is: {error}");
            }
        }
    }
}

pub fn senses(facts: &Facts) -> Senses {
    // What a sensor said before it went to sleep does not count.
    let is_on = |index: usize| WANTED[index].load(Ordering::Relaxed);
    let turn = turn(facts).filter(|_| is_on(0));
    // Others count in steps of their own, of which nobody knows how bright they are.
    let is_lux = wires::word(facts, "LightLevelUnit") == "lux";
    let light = light(facts).filter(|_| is_on(1));
    Senses {
        turn: wires::is_so(facts, NAMES[0].0).then_some(turn),
        light: (wires::is_so(facts, NAMES[1].0) && is_lux).then_some(light),
    }
}

/// How it is held, if that is new.
pub fn turn(news: &Facts) -> Option<usize> {
    turn_of(&wires::word(news, "AccelerometerOrientation"))
}

/// How bright it is in lux, if that is new.
pub fn light(news: &Facts) -> Option<f64> {
    wires::number(news, "LightLevel")
}

/// Whether a sensor has come or gone.
pub fn has_other_sensors(news: &Facts) -> bool {
    NAMES.iter().any(|(is_there, _)| news.contains_key(*is_there))
}

/// How the picture has to be turned when this side of the screen is above.
fn turn_of(side: &str) -> Option<usize> {
    ["normal", "left-up", "bottom-up", "right-up"].iter().position(|known| *known == side)
}

/// Turns the screen that is a part of the computer. This is not written down: at the next login it is held in
/// another way. Tells how the screens are then, if that has changed something.
pub fn turn_screen(turn: usize) -> Option<Vec<Screen>> {
    let mut all = screens();
    let inner = all.iter_mut().find(|screen| screen.on && is_inner(&screen.name))?;
    if inner.turn == turn {
        return None;
    }
    inner.turn = turn;
    set_screens(&mut all).then_some(all)
}

/// How much of the light that somebody has set a screen needs in a room with so many lux: the eye sees
/// ten times the light as one step more.
pub fn share_of_light(lux: f64) -> f32 {
    const DARK_ROOM: f64 = 0.3;
    // An office by day has 500.
    let steps = (1.0 + lux.max(0.0)).log10() / 501_f64.log10();
    (DARK_ROOM + (1.0 - DARK_ROOM) * steps.min(1.0)) as f32
}

/// Whether the eye would see the difference between two of them.
pub fn is_other_light(before: f32, now: f32) -> bool {
    (before - now).abs() >= 0.08 || (now == 1.0 && before < 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use zbus::zvariant::{OwnedValue, Value};

    fn facts(facts: &[(&str, Value)]) -> Facts {
        facts.iter().map(|(name, value)| (name.to_string(), OwnedValue::try_from(value).unwrap())).collect()
    }

    #[test]
    fn a_dark_room_needs_less_light() {
        let share = [0.0, 10.0, 100.0, 500.0, 90_000.0].map(share_of_light);
        assert!(share.is_sorted() && share[0] >= 0.29 && share[3] > 0.99 && share[4] == 1.0, "{share:?}");
        assert_eq!(share_of_light(-5.0), share[0]);
        // A cloud is nothing, and the whole light always comes back.
        assert!(!is_other_light(share_of_light(300.0), share_of_light(340.0)));
        assert!(
            is_other_light(share[0], share[2]) && is_other_light(0.97, 1.0) && !is_other_light(1.0, 0.97)
        );
    }

    #[test]
    fn the_sensors_say_what_they_know() {
        for wanted in &WANTED {
            wanted.store(true, Ordering::Relaxed);
        }
        let all = facts(&[
            ("HasAccelerometer", true.into()),
            ("AccelerometerOrientation", "left-up".into()),
            ("HasAmbientLight", true.into()),
            ("LightLevelUnit", "lux".into()),
            ("LightLevel", 12.5.into()),
        ]);
        assert_eq!(senses(&all), Senses { turn: Some(Some(1)), light: Some(Some(12.5)) });
        let odd = facts(&[
            ("HasAccelerometer", true.into()),
            ("AccelerometerOrientation", "undefined".into()),
            ("HasAmbientLight", true.into()),
            ("LightLevelUnit", "vendor".into()),
            ("LightLevel", f64::NAN.into()),
        ]);
        assert_eq!(senses(&odd), Senses { turn: Some(None), light: None });
        assert_eq!(senses(&facts(&[("HasAccelerometer", 1_u32.into())])), Senses::default());
    }
}
