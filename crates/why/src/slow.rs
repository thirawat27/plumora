//! Why everything takes so long.

use plumora_busy::{Need, Place, Sensed, Whole, Work, percent};
use plumora_files::{Disk, shown};
use plumora_link::{Act, Flow, Plan, Power, PowerAct};
use plumora_words::to_say;

use crate::finding::{About, Finding, Mend};

/// From here on others have to wait for the processor, or for memory.
const BUSY: f32 = 0.85;
const FULL: f32 = 0.9;
/// A program that needs less than this is not what it is about.
const MUCH: f32 = 0.25;
/// Programs cannot do their work with less room than that.
const ROOM: u64 = 2_000_000_000;
/// Small ones are for starting the computer, and nearly full from the beginning.
const SMALL: u64 = 8_000_000_000;
/// Where the disks are that somebody has plugged in. They make nothing slow.
const OUTSIDE: [&str; 3] = ["/media", "/run/media", "/mnt"];
/// As hot as this the processor slows down, if it does not say itself when it does.
const HOT: f32 = 95.0;

/// What is known of the computer.
#[derive(Clone, Copy)]
pub struct Slow<'a> {
    pub whole: &'a Whole,
    pub works: &'a [Work],
    pub disks: &'a [Disk],
    pub sensed: Option<&'a Sensed>,
    pub power: Option<&'a Power>,
}

pub fn slow(is: Slow) -> Vec<Finding> {
    let found = [memory(is), processor(is), disk(is.disks), heat(is.sensed), plan(is.power)];
    found.into_iter().flatten().collect()
}

/// Who needs the most of something.
pub fn most(works: &[Work], need: impl Fn(&Need) -> f32) -> Option<(&Work, f32)> {
    let all = works.iter().map(|work| (work, need(&work.need)));
    all.max_by(|one, other| one.1.total_cmp(&other.1))
}

fn processor(is: Slow) -> Option<Finding> {
    if is.whole.processor < BUSY {
        return None;
    }
    let help = to_say("Everything else has to wait for it");
    let (who, part) = most(is.works, |need| need.processor)?;
    if part < MUCH {
        let text = to_say("Many programs together need the whole processor");
        return Some(Finding::new(About::Slow, "processor", text, help).mend(Mend::Tasks));
    }
    let text = to_say("{program} needs {part} of the processor");
    Some(Finding::new(About::Slow, "processor", text, help).with("part", percent(part)).of(&who.of))
}

fn memory(is: Slow) -> Option<Finding> {
    let (used, all) = is.whole.memory;
    if all == 0 || (used as f32) < FULL * all as f32 {
        return None;
    }
    let text = to_say("The memory is full: {program} has {size}");
    let help = to_say("The computer puts some of it on the disk now, which takes long");
    let (who, size) = most(is.works, |need| need.memory as f32)?;
    Some(Finding::new(About::Slow, "memory", text, help).with("size", shown(size as u64)).of(&who.of))
}

fn disk(all: &[Disk]) -> Option<Finding> {
    let is_ours = |disk: &&Disk| disk.size >= SMALL && !OUTSIDE.iter().any(|outside| disk.place.starts_with(outside));
    let disk = all.iter().filter(is_ours).filter(|disk| disk.free < ROOM).min_by_key(|disk| disk.free)?;
    let text = to_say("The disk is nearly full: only {size} are free");
    let help = to_say("Programs cannot keep what they need, and can lose what you do");
    Some(Finding::new(About::Slow, "disk", text, help).with("size", shown(disk.free)).mend(Mend::Page("storage")))
}

fn heat(sensed: Option<&Sensed>) -> Option<Finding> {
    let is_hot =
        |degrees: f32, most: Option<f32>| degrees >= most.filter(|most| *most > 60.0).map_or(HOT, |it| it - 3.0);
    let heats = sensed?.heats.iter().filter(|heat| matches!(heat.place, Place::Processor | Place::Graphics));
    let hot = heats.filter(|heat| is_hot(heat.degrees, heat.most)).max_by(|a, b| a.degrees.total_cmp(&b.degrees))?;
    let text = to_say("The computer is too hot: {degrees} °C");
    let help = to_say("It slows down to cool. Keep its openings free, and take the dust out");
    let finding = Finding::new(About::Slow, "heat", text, help);
    Some(finding.with("degrees", format!("{:.0}", hot.degrees)).mend(Mend::Tasks))
}

/// Somebody has chosen that it is slower.
fn plan(power: Option<&Power>) -> Option<Finding> {
    let power = power?;
    let drains = power.battery.is_some_and(|battery| battery.flow == Flow::Drains);
    if power.plan != Some(Plan::Saver) || drains || !power.plans.contains(&Plan::Balanced) {
        return None;
    }
    let text = to_say("The computer saves energy, and works slower for it");
    let help = to_say("It is plugged in, so that it does not have to");
    Some(Finding::new(About::Slow, "saver", text, help).does(Act::Power(PowerAct::Plan(Plan::Balanced))))
}

#[cfg(test)]
mod tests {
    use plumora_busy::{Heat, Need, Of, Place, Sensed, Whole, Work};
    use plumora_files::Disk;
    use plumora_link::{Battery, Flow, Plan, Power};

    use super::{Slow, slow};
    use crate::finding::{Finding, Mend};

    fn work(of: Of, processor: f32, memory: u64) -> Work {
        Work { of, all: vec![1], need: Need { processor, memory, disk: (0, 0) } }
    }

    fn names(all: &[Finding]) -> Vec<&'static str> {
        all.iter().map(|it| it.name).collect()
    }

    const CALM: Slow = Slow {
        whole: &Whole {
            processor: 0.0,
            cores: Vec::new(),
            memory: (0, 0),
            swap: (0, 0),
            disk: (0, 0),
            network: (0, 0),
        },
        works: &[],
        disks: &[],
        sensed: None,
        power: None,
    };

    #[test]
    fn who_needs_too_much_is_named() {
        assert!(slow(CALM).is_empty());
        let firefox = Of::Program("firefox".into());
        let works = [work(Of::Desktop, 0.1, 5), work(firefox.clone(), 0.7, 20), work(Of::System, 0.1, 40)];
        let whole = Whole { processor: 0.9, memory: (95, 100), ..Whole::default() };
        let found = slow(Slow { whole: &whole, works: &works, ..CALM });
        assert_eq!(names(&found), ["memory", "processor"]);
        assert_eq!((&found[0].mend, &found[0].who), (&Some(Mend::Tasks), &Some(Of::System)));
        assert_eq!((&found[1].mend, &found[1].values[0].1), (&Some(Mend::End(firefox)), &"70%".to_string()));
        // Nobody alone is to blame, and nothing is to end.
        let works: Vec<Work> = (0..9).map(|number| work(Of::Other(number.to_string()), 0.1, 1)).collect();
        let whole = Whole { memory: (10, 100), ..whole };
        let found = slow(Slow { whole: &whole, works: &works, ..CALM });
        assert_eq!((found[0].who.as_ref(), &found[0].mend), (None, &Some(Mend::Tasks)));
    }

    #[test]
    fn a_full_disk_counts_only_if_programs_need_it() {
        let disk = |place: &str, size: u64, free: u64| Disk {
            place: place.into(),
            kind: "ext4".into(),
            size: size * 1_000_000_000,
            used: 0,
            free: free * 1_000_000_000,
        };
        let others = [disk("/boot", 1, 0), disk("/run/media/me/stick", 32, 0), disk("/", 100, 50)];
        assert!(slow(Slow { disks: &others, ..CALM }).is_empty());
        let found = slow(Slow { disks: &[disk("/", 100, 50), disk("/home", 500, 1)], ..CALM });
        assert_eq!((names(&found), &found[0].values[0].1), (vec!["disk"], &"1.0 GB".to_string()));
    }

    #[test]
    fn heat_and_a_thrifty_plan_are_told() {
        let heat = |place, degrees, most| Heat { place, name: String::new(), degrees, most };
        let sensed = |heats| Sensed { heats, ..Sensed::default() };
        let cool = sensed(vec![heat(Place::Processor, 90.0, Some(105.0)), heat(Place::Disk, 99.0, None)]);
        assert!(slow(Slow { sensed: Some(&cool), ..CALM }).is_empty());
        let hot = sensed(vec![heat(Place::Processor, 98.0, Some(100.0))]);
        assert_eq!(names(&slow(Slow { sensed: Some(&hot), ..CALM })), ["heat"]);
        // A chip that says nonsense about its limit does not count.
        let odd = sensed(vec![heat(Place::Processor, 50.0, Some(0.0))]);
        assert!(slow(Slow { sensed: Some(&odd), ..CALM }).is_empty());

        let plans = vec![Plan::Saver, Plan::Balanced];
        let mut power = Power { plan: Some(Plan::Saver), plans, ..Power::default() };
        assert_eq!(names(&slow(Slow { power: Some(&power), ..CALM })), ["saver"]);
        power.battery = Some(Battery { level: 50, flow: Flow::Drains, minutes: None, is_ups: false });
        assert!(slow(Slow { power: Some(&power), ..CALM }).is_empty());
    }
}
