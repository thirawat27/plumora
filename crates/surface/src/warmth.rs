//! Warmer colors on all screens, for the night. Only one program can do that at a time, with a connection of its own.

use std::fs::File;
use std::io::{Seek, Write};
use std::os::fd::{AsFd, BorrowedFd};
use std::time::Instant;

use plumora_base::complain;

use rustix::fs::{MemfdFlags, memfd_create};
use wayland_client::globals::{GlobalList, GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_output::WlOutput;
use wayland_client::protocol::wl_registry::{self, WlRegistry};
use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle, delegate_noop};
use wayland_protocols_wlr::gamma_control::v1::client::zwlr_gamma_control_manager_v1::ZwlrGammaControlManagerV1;
use wayland_protocols_wlr::gamma_control::v1::client::zwlr_gamma_control_v1::{self, ZwlrGammaControlV1};

use crate::error::Error;
use crate::waiting::wait;

/// The light of the day, in kelvins: nothing is warmer than usual.
pub const DAY: u32 = 6500;
/// No screen has longer tables.
const LONGEST: u32 = 65536;

pub struct Warmth {
    connection: Connection,
    list: GlobalList,
    queue: EventQueue<Lights>,
    manager: ZwlrGammaControlManagerV1,
    lights: Lights,
    now: u32,
}

#[derive(Default)]
struct Lights {
    all: Vec<Light>,
    /// Something is new. It says nothing itself.
    events: Vec<()>,
}

struct Light {
    /// The number of the screen.
    screen: u32,
    output: WlOutput,
    /// Nothing for a screen that cannot do it.
    control: Option<ZwlrGammaControlV1>,
    /// How many steps each color has.
    steps: u32,
}

impl Warmth {
    pub fn new() -> Result<Self, Error> {
        let connection = Connection::connect_to_env()?;
        let (list, queue) = registry_queue_init(&connection)?;
        let manager = list.bind(&queue.handle(), 1..=1, ()).map_err(|error| Error::Unable(error.to_string()))?;
        Ok(Self { connection, list, queue, manager, lights: Lights::default(), now: DAY })
    }

    /// Shows this many kelvins from now on, also on screens that come later.
    pub fn set(&mut self, kelvins: u32) -> Result<(), Error> {
        self.now = kelvins;
        self.show()
    }

    /// Waits until then, or until the file has something to read.
    pub fn wait(&mut self, until: Option<Instant>, file: BorrowedFd<'_>) -> Result<(), Error> {
        let news =
            wait(&self.connection, &mut self.queue, &mut self.lights, |lights| &mut lights.events, until, &[file])?;
        if news.is_empty() { Ok(()) } else { self.show() }
    }

    fn show(&mut self) -> Result<(), Error> {
        if self.now >= DAY {
            // Then every screen is again as it was.
            self.lights.all.drain(..).for_each(Light::end);
        } else {
            self.meet()?;
            for light in &self.lights.all {
                let Some(control) = light.control.as_ref().filter(|_| light.steps > 0) else { continue };
                let mut file = File::from(memfd_create("colors", MemfdFlags::CLOEXEC).map_err(std::io::Error::from)?);
                file.write_all(&table(light.steps, self.now))?;
                file.rewind()?;
                control.set_gamma(file.as_fd());
            }
        }
        self.connection.flush()?;
        Ok(())
    }

    /// The screens that there are now.
    fn meet(&mut self) -> Result<(), Error> {
        let globals = self.list.contents().clone_list();
        let screens: Vec<_> = globals.iter().filter(|it| it.interface == WlOutput::interface().name).collect();
        self.lights.all.retain(|light| screens.iter().any(|it| it.name == light.screen));
        let mut is_new = false;
        for screen in screens {
            if self.lights.all.iter().all(|light| light.screen != screen.name) {
                let handle = self.queue.handle();
                let output = self.list.registry().bind(screen.name, 1, &handle, ());
                let control = Some(self.manager.get_gamma_control(&output, &handle, screen.name));
                self.lights.all.push(Light { screen: screen.name, output, control, steps: 0 });
                is_new = true;
            }
        }
        if is_new {
            // Each one says how long its table is, or that it has none.
            self.queue.roundtrip(&mut self.lights)?;
            self.lights.events.clear();
        }
        Ok(())
    }
}

impl Light {
    fn end(self) {
        if let Some(control) = self.control {
            control.destroy();
        }
        drop(self.output);
    }
}

/// How strong each step of red, green and blue is, one color after the other.
fn table(steps: u32, kelvins: u32) -> Vec<u8> {
    let last = steps.saturating_sub(1).max(1) as f32;
    let step =
        |color: f32| (0..steps).flat_map(move |step| ((step as f32 / last * color * 65535.0) as u16).to_ne_bytes());
    colors(kelvins).into_iter().flat_map(step).collect()
}

/// The parts of red, green and blue in the light of something that is so hot, as Tanner Helland has measured them.
fn colors(kelvins: u32) -> [f32; 3] {
    let hot = kelvins.clamp(1000, DAY) as f32 / 100.0;
    let green = (99.470_8 * hot.ln() - 161.119_57) / 255.0;
    let blue = if hot <= 19.0 { 0.0 } else { (138.517_73 * (hot - 10.0).ln() - 305.044_8) / 255.0 };
    [1.0, green.clamp(0.0, 1.0), blue.clamp(0.0, 1.0)]
}

impl Dispatch<WlRegistry, GlobalListContents> for Lights {
    fn event(
        lights: &mut Self,
        _: &WlRegistry,
        event: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let is_screen = match event {
            wl_registry::Event::Global { interface, .. } => interface == WlOutput::interface().name,
            wl_registry::Event::GlobalRemove { name } => lights.all.iter().any(|light| light.screen == name),
            _ => false,
        };
        if is_screen {
            lights.events.push(());
        }
    }
}

impl Dispatch<ZwlrGammaControlV1, u32> for Lights {
    fn event(
        lights: &mut Self,
        control: &ZwlrGammaControlV1,
        event: zwlr_gamma_control_v1::Event,
        screen: &u32,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let Some(light) = lights.all.iter_mut().find(|light| light.screen == *screen) else { return };
        match event {
            zwlr_gamma_control_v1::Event::GammaSize { size } => light.steps = size.min(LONGEST),
            zwlr_gamma_control_v1::Event::Failed => {
                control.destroy();
                light.control = None;
                complain!("plumora: a screen cannot be warmer, or another program does it already");
            }
            _ => {}
        }
        lights.events.push(());
    }
}

delegate_noop!(Lights: ZwlrGammaControlManagerV1);
delegate_noop!(Lights: ignore WlOutput);

#[cfg(test)]
mod tests {
    use super::{DAY, colors, table};

    #[test]
    fn the_night_takes_blue_away_first() {
        assert!(colors(DAY).iter().all(|part| *part > 0.98));
        let [red, green, blue] = colors(3500);
        assert!(red == 1.0 && green < red && blue < green && blue > 0.3, "{green} {blue}");
        assert_eq!(colors(1500)[2], 0.0);
        let table = table(256, 3500);
        let at = |place: usize| u16::from_ne_bytes([table[2 * place], table[2 * place + 1]]);
        assert_eq!((table.len(), at(0), at(255), at(256)), (256 * 6, 0, 65535, 0));
        assert!(at(767) < at(511));
    }
}
