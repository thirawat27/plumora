//! How warm the computer is, how fast its fans turn, and how many watts it needs, as far as it tells. What nobody knows is
//! missing here, and is never a zero.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// What something belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Place {
    Processor,
    Graphics,
    Disk,
    Wireless,
    Battery,
    Board,
    Other,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Heat {
    pub place: Place,
    /// The model, or what the part that measures is called.
    pub name: String,
    /// Of Celsius.
    pub degrees: f32,
    /// From here on it slows down or switches itself off.
    pub most: Option<f32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fan {
    pub place: Place,
    pub name: String,
    /// In a minute. 0 is a fan that stands still.
    pub turns: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flow {
    /// What a part needs.
    Of(Place),
    /// What the whole computer takes from its battery.
    FromBattery,
    IntoBattery,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Watts {
    pub flow: Flow,
    pub name: String,
    pub watts: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sensed {
    /// The processor first.
    pub heats: Vec<Heat>,
    pub fans: Vec<Fan>,
    pub watts: Vec<Watts>,
    /// The processor counts what it needs, but tells only administrators.
    pub is_closed: bool,
}

impl Sensed {
    pub const fn is_empty(&self) -> bool {
        self.heats.is_empty() && self.fans.is_empty() && self.watts.is_empty()
    }
}

/// Looks again and again, because the processor only counts how much it has needed until now.
pub struct Sensors {
    system: PathBuf,
    before: HashMap<PathBuf, (Instant, u64)>,
}

impl Default for Sensors {
    fn default() -> Self {
        Self::of("/sys".into())
    }
}

/// What the chips of mainboards begin with. They tell zero where no fan is connected.
const BOARDS: [&str; 7] = ["nct", "it8", "w83", "f71", "f81", "sch", "asus"];

impl Sensors {
    fn of(system: PathBuf) -> Self {
        Self { system, before: HashMap::new() }
    }

    pub fn read(&mut self) -> Sensed {
        let mut sensed = Sensed::default();
        for chip in folders(&self.system.join("class/hwmon")) {
            read_chip(&chip, &mut sensed);
        }
        if sensed.heats.is_empty() {
            sensed.heats.extend(folders(&self.system.join("class/thermal")).iter().filter_map(|zone| zone_of(zone)));
        }
        self.processor(&mut sensed);
        let batteries = folders(&self.system.join("class/power_supply"));
        sensed.watts.extend(batteries.iter().filter_map(|battery| battery_of(battery)));
        sensed.heats.sort_by(|one, other| (one.place, &one.name).cmp(&(other.place, &other.name)));
        sensed
    }

    /// What Intel calls RAPL, and what AMD has as well: one counter for each processor.
    fn processor(&mut self, sensed: &mut Sensed) {
        for zone in folders(&self.system.join("class/powercap")) {
            // `package-0`, and not the parts of it, which are counted in it.
            if !text(&zone.join("name")).is_some_and(|name| name.starts_with("package")) {
                continue;
            }
            let file = zone.join("energy_uj");
            let Some(now) = number(&file) else {
                sensed.is_closed |= file.exists();
                continue;
            };
            let time = Instant::now();
            let Some((then, before)) = self.before.insert(zone.clone(), (time, now)) else { continue };
            let round = number(&zone.join("max_energy_range_uj")).unwrap_or(0);
            let seconds = time.duration_since(then).as_secs_f64();
            if let Some(watts) = watts_of(before, now, round, seconds) {
                sensed.watts.push(Watts { flow: Flow::Of(Place::Processor), name: String::new(), watts });
            }
        }
    }
}

/// In millionths of a joule. The counter begins anew when it is full.
fn watts_of(before: u64, now: u64, round: u64, seconds: f64) -> Option<f32> {
    let used = if now >= before { now - before } else { (now + round).checked_sub(before)? };
    (seconds > 0.0 && used > 0).then_some((used as f64 / 1e6 / seconds) as f32)
}

fn read_chip(chip: &Path, sensed: &mut Sensed) {
    let Some(kind) = text(&chip.join("name")) else { return };
    let place = place_of(&kind);
    let model = ["device/model", "device/device/model"].iter().find_map(|file| text(&chip.join(file)));
    let name = model.unwrap_or_else(|| kind.clone());
    let all = parts(chip, "temp", "_input").into_iter().filter_map(|number| heat(chip, number));
    // A processor tells of each core as well, and a disk of several places in it.
    let mut all: Vec<_> = all.collect();
    all.sort_by(|one, other| other.1.cmp(&one.1).then_with(|| other.0.total_cmp(&one.0)));
    if let Some((degrees, _, most)) = all.first().copied() {
        sensed.heats.push(Heat { place, name: name.clone(), degrees, most });
    }
    let is_board = BOARDS.iter().any(|start| kind.starts_with(start));
    for number_of in parts(chip, "fan", "_input") {
        let of = |end: &str| chip.join(format!("fan{number_of}{end}"));
        let is_broken = number(&of("_fault")).is_some_and(|fault| fault != 0);
        let Some(turns) = number(&of("_input")).filter(|turns| *turns < 60_000 && !is_broken) else { continue };
        if turns > 0 || !is_board {
            let name = text(&of("_label")).unwrap_or_else(|| format!("{kind} {number_of}"));
            sensed.fans.push(Fan { place, name, turns: turns as u32 });
        }
    }
    // Batteries are read for themselves, where it is known which way it flows.
    if place != Place::Battery {
        let power = ["power1_average", "power1_input"].iter().find_map(|file| number(&chip.join(file)));
        if let Some(power) = power.filter(|power| *power > 0) {
            sensed.watts.push(Watts { flow: Flow::Of(place), name, watts: (power as f64 / 1e6) as f32 });
        }
    }
}

/// How warm, whether this is the one for the whole part, and how much is too much.
fn heat(chip: &Path, number_of: u32) -> Option<(f32, bool, Option<f32>)> {
    const WHOLE: [&str; 7] = ["Package", "Tctl", "Tdie", "Composite", "edge", "SYSTIN", "CPU"];
    let of = |end: &str| chip.join(format!("temp{number_of}{end}"));
    let degrees = warm(&of("_input"))?;
    let is_whole = text(&of("_label")).is_some_and(|label| WHOLE.iter().any(|whole| label.starts_with(whole)));
    let most = warm(&of("_crit")).filter(|most| *most >= 40.0);
    Some((degrees, is_whole, most))
}

/// Parts that are not connected tell nonsense. Nothing in a running computer is as cold as ice.
fn warm(file: &Path) -> Option<f32> {
    let thousandths: i64 = text(file)?.parse().ok()?;
    (1_000..=150_000).contains(&thousandths).then_some(thousandths as f32 / 1000.0)
}

fn zone_of(zone: &Path) -> Option<Heat> {
    let name = text(&zone.join("type"))?;
    let degrees = warm(&zone.join("temp"))?;
    Some(Heat { place: place_of(&name), name, degrees, most: None })
}

fn battery_of(battery: &Path) -> Option<Watts> {
    let of = |name: &str| number(&battery.join(name));
    // A mouse or a headset has one too.
    let is_own = text(&battery.join("scope")).is_none_or(|scope| scope != "Device");
    if !is_own || text(&battery.join("type"))? != "Battery" {
        return None;
    }
    let flow = match text(&battery.join("status"))?.as_str() {
        "Discharging" => Flow::FromBattery,
        "Charging" => Flow::IntoBattery,
        _ => return None,
    };
    let product = || Some((of("current_now")? as f64 * of("voltage_now")? as f64 / 1e6) as u64);
    let power = of("power_now").filter(|power| *power > 0).or_else(product).filter(|power| *power > 0)?;
    let name = battery.file_name()?.to_string_lossy().into_owned();
    Some(Watts { flow, name, watts: (power as f64 / 1e6) as f32 })
}

fn place_of(name: &str) -> Place {
    let name = name.to_lowercase();
    let is = |all: &[&str]| all.iter().any(|one| name.contains(one));
    if is(&["coretemp", "k10temp", "k8temp", "zenpower", "cpu", "x86_pkg", "soc", "fam15h"]) {
        Place::Processor
    } else if is(&["amdgpu", "radeon", "nouveau", "nvidia", "i915", "gpu"]) || name == "xe" {
        Place::Graphics
    } else if is(&["nvme", "drivetemp"]) {
        Place::Disk
    } else if is(&["iwlwifi", "ath1", "ath9", "mt7", "rtw", "phy"]) {
        Place::Wireless
    } else if name.starts_with("bat") || name.contains("battery") {
        Place::Battery
    } else if is(&BOARDS) || is(&["acpi", "pch", "wmi", "thinkpad", "dell", "applesmc", "hp"]) {
        Place::Board
    } else {
        Place::Other
    }
}

/// The numbers that are there, as 1 and 3 of `temp1_input` and `temp3_input`.
fn parts(chip: &Path, start: &str, end: &str) -> Vec<u32> {
    let of = |entry: fs::DirEntry| {
        let name = entry.file_name();
        name.to_str()?.strip_prefix(start)?.strip_suffix(end)?.parse().ok()
    };
    let mut all: Vec<u32> = fs::read_dir(chip).into_iter().flatten().flatten().filter_map(of).collect();
    all.sort_unstable();
    all
}

fn folders(place: &Path) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = fs::read_dir(place).into_iter().flatten().flatten().map(|entry| entry.path()).collect();
    all.sort();
    all
}

fn text(file: &Path) -> Option<String> {
    let text = fs::read_to_string(file).ok()?;
    Some(text.trim().to_string()).filter(|text| !text.is_empty())
}

/// What flows out of a battery is below zero with some of them.
fn number(file: &Path) -> Option<u64> {
    text(file)?.trim_start_matches('-').parse().ok()
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use super::{Flow, Place, Sensors, watts_of};

    fn system(name: &str, files: &[(&str, &str)]) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("plumora-sensors-{name}-{}", std::process::id()));
        for (file, text) in files {
            let file = folder.join("class").join(file);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, text).unwrap();
        }
        folder
    }

    #[test]
    fn what_a_laptop_has() {
        let folder = system(
            "laptop",
            &[
                ("hwmon/hwmon0/name", "nvme\n"),
                ("hwmon/hwmon0/device/model", "Fast Disk 1T   \n"),
                ("hwmon/hwmon0/temp1_input", "41850\n"),
                ("hwmon/hwmon0/temp1_label", "Composite\n"),
                ("hwmon/hwmon0/temp2_input", "55850\n"),
                ("hwmon/hwmon1/name", "coretemp\n"),
                ("hwmon/hwmon1/temp1_input", "63000\n"),
                ("hwmon/hwmon1/temp1_label", "Package id 0\n"),
                ("hwmon/hwmon1/temp1_crit", "100000\n"),
                ("hwmon/hwmon1/temp2_input", "66000\n"),
                ("hwmon/hwmon1/temp2_label", "Core 0\n"),
                ("hwmon/hwmon2/name", "thinkpad\n"),
                ("hwmon/hwmon2/fan1_input", "0\n"),
                ("hwmon/hwmon2/fan2_input", "65535\n"),
                ("hwmon/hwmon3/name", "BAT0\n"),
                ("hwmon/hwmon3/power1_input", "9000000\n"),
                ("power_supply/BAT0/type", "Battery\n"),
                ("power_supply/BAT0/status", "Discharging\n"),
                ("power_supply/BAT0/current_now", "-1000000\n"),
                ("power_supply/BAT0/voltage_now", "12500000\n"),
                ("power_supply/mouse/type", "Battery\n"),
                ("power_supply/mouse/scope", "Device\n"),
                ("power_supply/mouse/status", "Discharging\n"),
                ("power_supply/mouse/power_now", "5\n"),
                ("powercap/intel-rapl:0/name", "package-0\n"),
                ("powercap/intel-rapl:0/energy_uj", "nobody may read this\n"),
            ],
        );
        let sensed = Sensors::of(folder.clone()).read();
        fs::remove_dir_all(&folder).unwrap();
        let heats: Vec<_> = sensed.heats.iter().map(|it| (it.place, it.name.as_str(), it.degrees, it.most)).collect();
        assert_eq!(
            heats,
            [(Place::Processor, "coretemp", 63.0, Some(100.0)), (Place::Disk, "Fast Disk 1T", 41.85, None)]
        );
        // This one stands still, and the other one is not there.
        assert_eq!(sensed.fans.iter().map(|fan| fan.turns).collect::<Vec<_>>(), [0]);
        assert_eq!(sensed.watts.len(), 1);
        assert_eq!((sensed.watts[0].flow, sensed.watts[0].watts), (Flow::FromBattery, 12.5));
        assert!(sensed.is_closed);
    }

    #[test]
    fn what_a_mainboard_does_not_have_is_not_shown() {
        let folder = system(
            "board",
            &[
                ("hwmon/hwmon0/name", "nct6798\n"),
                ("hwmon/hwmon0/temp1_input", "-128000\n"),
                ("hwmon/hwmon0/temp2_input", "0\n"),
                ("hwmon/hwmon0/temp3_input", "255000\n"),
                ("hwmon/hwmon0/fan1_input", "0\n"),
                ("hwmon/hwmon0/fan2_input", "840\n"),
                ("hwmon/hwmon1/name", "amdgpu\n"),
                ("hwmon/hwmon1/power1_average", "23000000\n"),
                ("thermal/thermal_zone0/type", "cpu-thermal\n"),
                ("thermal/thermal_zone0/temp", "48500\n"),
            ],
        );
        let sensed = Sensors::of(folder.clone()).read();
        fs::remove_dir_all(&folder).unwrap();
        assert_eq!(sensed.heats.iter().map(|heat| heat.degrees).collect::<Vec<_>>(), [48.5]);
        assert_eq!(sensed.fans.iter().map(|fan| fan.turns).collect::<Vec<_>>(), [840]);
        assert_eq!((sensed.watts[0].flow, sensed.watts[0].watts), (Flow::Of(Place::Graphics), 23.0));
        assert!(!sensed.is_closed);
    }

    #[test]
    fn a_computer_without_any_tells_nothing() {
        assert!(Sensors::of(Path::new("/nowhere").into()).read().is_empty());
    }

    #[test]
    fn the_counter_of_the_processor_goes_round() {
        assert_eq!(watts_of(1_000_000, 31_000_000, 0, 2.0), Some(15.0));
        assert_eq!(watts_of(90_000_000, 10_000_000, 100_000_000, 2.0), Some(10.0));
        // It has begun anew and nobody knows where.
        assert_eq!(watts_of(90_000_000, 10_000_000, 0, 2.0), None);
        assert_eq!(watts_of(5, 5, 0, 2.0), None);
    }
}
