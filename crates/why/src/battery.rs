//! What makes the battery empty fast. Nothing while the computer is plugged in.

use plumora_busy::{Of, Work, percent};
use plumora_link::{Act, Flow, Light, Plan, Power, PowerAct};
use plumora_words::to_say;

use crate::finding::{About, Finding};
use crate::slow::most;

/// Who works so much all the time costs hours.
const MUCH: f32 = 0.15;
/// In percent.
const BRIGHT: u64 = 80;

pub fn battery(power: &Power, light: Option<Light>, works: &[Work]) -> Vec<Finding> {
    let mut found = Vec::new();
    if !power.battery.is_some_and(|battery| battery.flow == Flow::Drains && !battery.is_ups) {
        return found;
    }
    let others: Vec<Work> = works.iter().filter(|work| work.of != Of::System).cloned().collect();
    if let Some((who, part)) = most(&others, |need| need.processor).filter(|(_, part)| *part >= MUCH) {
        let text = to_say("{program} needs {part} of the processor");
        let help = to_say("What works all the time needs the most energy");
        found.push(Finding::new(About::Battery, "program", text, help).with("part", percent(part)).of(&who.of));
    }
    if let Some(light) = light.filter(|it| it.most > 0 && u64::from(it.now) * 100 > u64::from(it.most) * BRIGHT) {
        let text = to_say("The screen is very bright");
        let help = to_say("Half of it is enough in most rooms, and saves a lot");
        let act = Act::Screen((light.most / 2).max(1));
        found.push(Finding::new(About::Battery, "bright", text, help).does(act));
    }
    let thrifty = power.plans.iter().filter(|plan| **plan != Plan::Fast).max();
    if let (Some(Plan::Fast), Some(plan)) = (power.plan, thrifty) {
        let text = to_say("The computer is as fast as it can be");
        let help = to_say("That needs more energy, also when you do little");
        let act = Act::Power(PowerAct::Plan(*plan));
        found.push(Finding::new(About::Battery, "fast", text, help).does(act));
    }
    found
}

#[cfg(test)]
mod tests {
    use plumora_busy::{Need, Of, Work};
    use plumora_link::{Act, Battery, Flow, Light, Plan, Power, PowerAct};

    use super::battery;
    use crate::finding::Mend;

    #[test]
    fn only_a_battery_that_empties_counts() {
        let of = |flow, is_ups| Power {
            battery: Some(Battery { level: 50, flow, minutes: None, is_ups }),
            plan: Some(Plan::Fast),
            plans: vec![Plan::Saver, Plan::Balanced, Plan::Fast],
            ..Power::default()
        };
        let light = Some(Light { now: 255, most: 255 });
        let need = Need { processor: 0.3, ..Need::default() };
        let works =
            [Work { of: Of::System, all: vec![1], need }, Work { of: Of::Other("game".into()), all: vec![2], need }];
        for calm in [Power::default(), of(Flow::Fills, false), of(Flow::Drains, true)] {
            assert!(battery(&calm, light, &works).is_empty());
        }
        let found = battery(&of(Flow::Drains, false), light, &works);
        assert_eq!(found.iter().map(|it| it.name).collect::<Vec<_>>(), ["program", "bright", "fast"]);
        assert_eq!(found[0].who, Some(Of::Other("game".into())));
        assert_eq!(found[1].mend, Some(Mend::Does(Act::Screen(127))));
        assert_eq!(found[2].mend, Some(Mend::Does(Act::Power(PowerAct::Plan(Plan::Balanced)))));
        assert!(battery(&of(Flow::Drains, false), Some(Light { now: 1, most: 2 }), &[]).len() == 1);
    }
}
