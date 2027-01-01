//! Why the computer is slow, silent or has no internet, and a button that mends it.

use std::path::Path;
use std::time::{Duration, Instant};

use alovira::{Ui, Widgets};
use plumora_base::complain;
use plumora_busy::{Look, Of, Wants, Watch};
use plumora_files::disks;
use plumora_look::link::Act;
use plumora_look::programs::open;
use plumora_look::words::to_say;
use plumora_why::{About, Finding, Mend, Slow, ask_to_end, battery, network, slow, sound};

use crate::here::Here;
use crate::rows::{card, row};
use crate::under::Under;

/// What the page "Problems" finds here, as people say it.
pub const FINDS: [&str; 4] =
    [About::Slow.title(), About::Network.title(), About::Sound.title(), About::Battery.title()];
const EVERY: Duration = Duration::from_secs(3);

pub fn draw(ui: &mut Ui, here: &mut Here) {
    let watch = here.computer.busy.get_or_insert_with(|| {
        let programs = here.desktop.programs.all().to_vec();
        Watch::begin(programs, EVERY)
    });
    watch.want(Wants { sensors: true, ..Wants::default() });
    let under = here.computer.under.get_or_insert_with(Under::service).look(ui).is;
    let (number, look) = watch.now();
    // The first look knows nothing of how busy the programs are.
    let (Some(look), Some(under)) = (look.filter(|_| number > 1), under) else {
        ui.ctx.request_repaint_after(Duration::from_millis(100));
        return calm(ui, here, to_say("Looking for what is wrong …"));
    };
    let wait = look.next.saturating_duration_since(Instant::now());
    ui.ctx.request_repaint_after(wait + Duration::from_millis(60));
    let now = ui.ctx.time();
    if here.computer.disks.as_ref().is_none_or(|(read, _)| now - read > 5.0) {
        here.computer.disks = Some((now, disks()));
    }
    let found: Vec<(About, Vec<Finding>)> =
        About::ALL.map(|about| (about, findings(here, about, &look, &under))).into();
    if found.iter().all(|(_, all)| all.is_empty()) {
        return calm(ui, here, to_say("Nothing is wrong: it is fast enough, online, and can be heard."));
    }
    for (about, all) in found.iter().filter(|(_, all)| !all.is_empty()) {
        here.part(ui, about.title());
        ui.keyed(about, |ui| {
            card(ui, here, |ui, here| {
                for finding in all {
                    // Several programs can be silent at once.
                    ui.keyed((finding.name, &finding.values), |ui| one(ui, here, finding, &look));
                }
            });
        });
    }
}

fn findings(here: &Here, about: About, look: &Look, under: &Under) -> Vec<Finding> {
    let computer = &*here.computer;
    let power = computer.power.as_ref();
    match about {
        About::Slow => slow(Slow {
            whole: &look.reading.whole,
            works: &look.works,
            disks: computer.disks.as_ref().map_or(&[], |(_, all)| all),
            sensed: look.sensed.as_ref(),
            power,
        }),
        About::Network => network(computer.network.as_ref(), computer.airplane, &under.ground).into_iter().collect(),
        About::Sound => computer.sound.as_ref().map(|it| sound(it, under.sound_answers)).unwrap_or_default(),
        About::Battery => power.map(|it| battery(it, computer.screen, &look.works)).unwrap_or_default(),
    }
}

fn one(ui: &mut Ui, here: &mut Here, finding: &Finding, look: &Look) {
    let program = finding.who.as_ref().map(|who| name_of(here, who)).unwrap_or_default();
    let mut values: Vec<(&str, &str)> = finding.values.iter().map(|(name, value)| (*name, value.as_str())).collect();
    values.push(("program", &program));
    let (text, help) = (here.fill(finding.text, &values), here.fill(finding.help, &values));
    row(ui, here, &text, &help, |ui, here| {
        if let Some(mend) = &finding.mend
            && ui.button(&*here.say(mend.label())).clicked
        {
            does(here, finding.about, mend);
        }
    });
    let Some(Mend::End(who)) = &finding.mend else { return };
    if here.computer.ending.as_ref() != Some(&(finding.about, who.clone())) {
        return;
    }
    let name = here.fill("End {program}?", &[("program", &program)]);
    let note = here.say("What is not saved there can be lost");
    row(ui, here, &name, &note, |ui, here| {
        if ui.button(&*here.say("Cancel")).clicked {
            here.computer.ending = None;
        }
        if ui.prominent_button(&*here.say("End it")).clicked {
            here.computer.ending = None;
            ask_to_end(look, who)
                .unwrap_or_else(|error| complain!("plumora-settings: {program} does not end: {error}"));
        }
    });
}

fn does(here: &mut Here, about: About, mend: &Mend) {
    let done = match mend {
        Mend::Does(act) => {
            here.act(act.clone());
            Ok(())
        }
        Mend::Page(page) => {
            here.act(Act::Page((*page).into()));
            Ok(())
        }
        Mend::End(who) => {
            here.computer.ending = Some((about, who.clone()));
            Ok(())
        }
        Mend::Tasks => plumora_look::open_tasks(),
        Mend::Site(page) => open(Path::new(page)),
    };
    done.unwrap_or_else(|error| complain!("plumora-settings: {error}"));
}

fn name_of(here: &Here, who: &Of) -> String {
    match who {
        Of::Program(id) => here.desktop.programs.called(id).map_or_else(|| id.clone(), |it| it.name.clone()),
        Of::Other(name) => name.clone(),
        Of::Desktop => here.say("The desktop"),
        Of::System => here.say("The system"),
    }
}

fn calm(ui: &mut Ui, here: &mut Here, text: &str) {
    let text = here.say(text);
    card(ui, here, |ui, here| {
        ui.space(10.0);
        here.note(ui, &text);
        ui.space(10.0);
    });
}
