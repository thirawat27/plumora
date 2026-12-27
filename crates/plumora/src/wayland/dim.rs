//! Makes all screens darker before they go dark or lock, so that whoever is still there can move the pointer.

use super::*;
use wayland_protocols::ext::idle_notify::v1::client::ext_idle_notification_v1::{
    Event as Idle, ExtIdleNotificationV1,
};
use wayland_protocols::ext::idle_notify::v1::client::ext_idle_notifier_v1::ExtIdleNotifierV1;
use wayland_protocols::wp::viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter};

/// How much of the light goes, how long that takes, and the time between two steps of it.
const DARKNESS: f32 = 0.65;
const TIME: Duration = Duration::from_millis(600);
const STEP: Duration = Duration::from_millis(40);

/// So long nobody has done anything when it is asked who comes back, in thousandths of a second.
const REST: u32 = 100;

/// The number of the screen that it covers.
#[derive(Clone, Copy)]
pub(super) struct Shade(u32);

struct Cover {
    screen: u32,
    surface: wl_surface::WlSurface,
    layer: layer_surface::ZwlrLayerSurfaceV1,
    viewport: WpViewport,
    has_size: bool,
}

#[derive(Default)]
pub(super) struct Dim {
    /// Makes one point as large as a screen.
    viewports: Option<WpViewporter>,
    covers: Vec<Cover>,
    /// Tells that somebody is back, also if the program is gone that has said that nobody is there.
    idle: Option<ExtIdleNotifierV1>,
    back: Option<ExtIdleNotificationV1>,
    /// Since when, and when the next step is due.
    since: Option<Instant>,
    pub(super) due: Option<Instant>,
}

impl Dim {
    pub(super) fn new(globals: &GlobalList, handle: &QueueHandle<Desktop>) -> Self {
        let (viewports, idle) = (globals.bind(handle, 1..=1, ()).ok(), globals.bind(handle, 1..=1, ()).ok());
        Self { viewports, idle, ..Default::default() }
    }
}

/// How dark it is after so long.
fn darkness(since: Duration, still: bool) -> f32 {
    if still { DARKNESS } else { (since.as_secs_f32() / TIME.as_secs_f32()).min(1.0) * DARKNESS }
}

impl Desktop {
    /// Covers the screens, or takes that away. A screen that comes meanwhile is new, and somebody is there.
    pub(super) fn follow_dim(&mut self, handle: &QueueHandle<Self>) -> Result<(), Box<dyn Error>> {
        if !self.shell.dimmed {
            self.dim.covers.drain(..).for_each(Cover::end);
            (self.dim.since, self.dim.due) = (None, None);
            _ = self.dim.back.take().map(|back| back.destroy());
            return Ok(());
        }
        let now = Instant::now();
        if self.dim.since.is_none() {
            (self.dim.since, self.dim.due) = (Some(now), Some(now));
            self.cover(handle);
            let idle = self.dim.idle.as_ref().zip(self.seat.as_ref());
            self.dim.back = idle.map(|(idle, seat)| idle.get_idle_notification(REST, seat, handle, ()));
        }
        if self.dim.due.is_some_and(|due| due <= now) {
            let since = now - self.dim.since.unwrap_or(now);
            self.dim.due = (since < TIME && !self.shell.still).then(|| now + STEP);
            for index in 0..self.dim.covers.len() {
                self.shade(index, handle)?;
            }
        }
        Ok(())
    }

    fn cover(&mut self, handle: &QueueHandle<Self>) {
        let Some(viewports) = &self.dim.viewports else { return };
        for (screen, output, _) in &self.screens {
            let surface = self.compositor.create_surface(handle, ());
            let viewport = viewports.get_viewport(&surface, handle, ());
            let name = "undora-dim".to_string();
            let layer = self.layers.get_layer_surface(
                &surface,
                Some(output),
                Layer::Overlay,
                name,
                handle,
                Shade(*screen),
            );
            layer.set_anchor(Anchor::all());
            layer.set_exclusive_zone(-1);
            // Whoever comes back uses what is below it.
            let nothing = self.compositor.create_region(handle, ());
            surface.set_input_region(Some(&nothing));
            nothing.destroy();
            surface.commit();
            self.dim.covers.push(Cover { screen: *screen, surface, layer, viewport, has_size: false });
        }
    }

    /// Gives a cover the darkness of this moment.
    fn shade(&self, index: usize, handle: &QueueHandle<Self>) -> Result<(), Box<dyn Error>> {
        let cover = &self.dim.covers[index];
        if !cover.has_size {
            return Ok(());
        }
        let since = self.dim.since.map_or(TIME, |since| since.elapsed());
        let alpha = (darkness(since, self.shell.still) * 255.0) as u8;
        let file = memfd_create("undora-dim", MemfdFlags::CLOEXEC)?;
        let file = std::fs::File::from(file);
        // Black, with the least byte first.
        file.write_all_at(&[0, 0, 0, alpha], 0)?;
        let pool = self.memory.create_pool(file.as_fd(), 4, handle, ());
        let buffer = pool.create_buffer(0, 1, 1, 4, wl_shm::Format::Argb8888, handle, ());
        pool.destroy();
        cover.surface.attach(Some(&buffer), 0, 0);
        cover.surface.damage_buffer(0, 0, 1, 1);
        cover.surface.commit();
        Ok(())
    }

    pub(super) fn uncover(&mut self, screen: u32) {
        let (gone, rest) =
            std::mem::take(&mut self.dim.covers).into_iter().partition(|it| it.screen == screen);
        self.dim.covers = rest;
        let gone: Vec<Cover> = gone;
        gone.into_iter().for_each(Cover::end);
    }
}

impl Cover {
    fn end(self) {
        self.viewport.destroy();
        self.layer.destroy();
        self.surface.destroy();
    }
}

impl Dispatch<layer_surface::ZwlrLayerSurfaceV1, Shade> for Desktop {
    fn event(
        desktop: &mut Self,
        layer: &layer_surface::ZwlrLayerSurfaceV1,
        event: layer_surface::Event,
        shade: &Shade,
        _: &Connection,
        handle: &QueueHandle<Self>,
    ) {
        match event {
            layer_surface::Event::Configure { serial, width, height } => {
                layer.ack_configure(serial);
                let Some(index) = desktop.dim.covers.iter().position(|cover| cover.screen == shade.0) else {
                    return;
                };
                let (Ok(width @ 1..), Ok(height @ 1..)) = (i32::try_from(width), i32::try_from(height))
                else {
                    return;
                };
                let cover = &mut desktop.dim.covers[index];
                cover.has_size = true;
                cover.viewport.set_destination(width, height);
                if let Err(error) = desktop.shade(index, handle) {
                    eprintln!("the screen does not become darker: {error}");
                }
            }
            layer_surface::Event::Closed => desktop.uncover(shade.0),
            _ => {}
        }
    }
}

impl Dispatch<ExtIdleNotificationV1, ()> for Desktop {
    fn event(
        desktop: &mut Self,
        _: &ExtIdleNotificationV1,
        event: Idle,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let Idle::Resumed = event {
            desktop.shell.idle("back");
            desktop.refresh();
        }
    }
}

delegate_noop!(Desktop: ExtIdleNotifierV1);
delegate_noop!(Desktop: WpViewporter);
delegate_noop!(Desktop: WpViewport);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_becomes_darker_in_steps_and_never_black() {
        let at = |milliseconds: u64| darkness(Duration::from_millis(milliseconds), false);
        assert_eq!([at(0), at(600), at(9000)], [0.0, DARKNESS, DARKNESS]);
        assert!(at(100) < at(300) && at(300) < DARKNESS);
        assert_eq!(darkness(Duration::ZERO, true), DARKNESS);
    }
}
