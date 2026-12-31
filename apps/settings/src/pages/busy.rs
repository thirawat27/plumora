//! What needs the most of the computer now. The task manager knows all of it.

use std::time::{Duration, Instant};

use alovira::Ui;
use plumora_busy::{Of, Watch, Work, percent};
use plumora_files::shown;
use plumora_look::words::to_say;

use crate::here::Here;
use crate::rows::{amount, card, press, row};

pub const BUSY: &str = to_say("What needs the most now");
const EVERY: Duration = Duration::from_secs(3);
const MOST: usize = 5;

pub fn draw(ui: &mut Ui, here: &mut Here) {
    let heading = here.say(BUSY);
    here.heading(ui, &heading);
    let programs = &here.desktop.programs;
    let (_, look) = here.computer.busy.get_or_insert_with(|| Watch::begin(programs.all().to_vec(), EVERY)).now();
    let Some(look) = look else { return ui.ctx.request_repaint_after(Duration::from_millis(50)) };
    let wait = look.next.saturating_duration_since(Instant::now());
    ui.ctx.request_repaint_after(wait + Duration::from_millis(60));
    let whole = look.reading.whole.memory.1.max(1) as f32;
    // Whoever fills half of the memory is as much in the way as whoever works half of the time.
    let weight = |work: &Work| work.need.processor + work.need.memory as f32 / whole;
    let mut all: Vec<&Work> = look.works.iter().filter(|work| work.of != Of::System).collect();
    all.sort_by(|one, other| weight(other).total_cmp(&weight(one)));
    card(ui, here, |ui, here| {
        for work in all.iter().take(MOST) {
            let name = match &work.of {
                Of::Program(id) => here.desktop.programs.called(id).map_or_else(|| id.clone(), |it| it.name.clone()),
                Of::Other(name) => name.clone(),
                Of::Desktop | Of::System => here.say("The desktop"),
            };
            let part = percent(work.need.processor);
            let note = here.fill("{processor} of the processor", &[("processor", &part)]);
            ui.keyed(&work.of, |ui| row(ui, here, &name, &note, |ui, _| amount(ui, &shown(work.need.memory))));
        }
    });
    let name = here.say("Task manager");
    ui.space(12.0);
    if press(ui, here, &name)
        && let Err(error) = plumora_look::open_tasks()
    {
        plumora_base::complain!("plumora-settings: {error}");
    }
}
