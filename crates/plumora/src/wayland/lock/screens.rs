//! What is on each screen: an opaque picture in shared memory, and above it a second surface with everything that
//! moves. If the second one fails, the first one is still there.

use super::rough::{Rough, plain};
use super::*;
use crate::shell::Output;
use crate::shell::told;
use crate::shell::{Painted, is_bright_above};
use crate::wayland::interface;
use crate::wayland::panes::usual_config;
use crate::words::Language;
use alovira::Embedded;
use alovira::Power;
use alovira::context::Repaint;
use alovira::input::Event;
use raw_window_handle as raw;
use rustix::fs::{MemfdFlags, memfd_create};
use std::os::fd::AsFd;
use std::os::unix::fs::FileExt;
use std::ptr::NonNull;
use wayland_client::globals::GlobalListContents;
use wayland_client::protocol::{
    wl_buffer, wl_callback, wl_region, wl_registry, wl_shm_pool, wl_subsurface, wl_surface,
};
use wayland_client::{Dispatch, QueueHandle, delegate_noop};
use wayland_protocols::ext::session_lock::v1::client::{
    ext_session_lock_surface_v1::{self as lock_surface, ExtSessionLockSurfaceV1},
    ext_session_lock_v1 as session_lock,
};
use wayland_protocols::xdg::xdg_output::zv1::client::zxdg_output_v1::{self, ZxdgOutputV1};

/// The screen of a surface, and whether it is the one above.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct On {
    pub screen: u32,
    pub is_upper: bool,
}

/// Everything else could not be read on a small screen.
const LEAST: (f32, f32) = (640.0, 480.0);

pub(super) struct Screen {
    pub number: u32,
    pub output: wl_output::WlOutput,
    place: Option<ZxdgOutputV1>,
    /// Its name, and where it stands.
    facts: Output,
    surface: wl_surface::WlSurface,
    role: ExtSessionLockSurfaceV1,
    /// In points, once the compositor has told it.
    size: Option<(u32, u32)>,
    scale: i32,
    /// The size of the picture that it has, in pixels, and the one that was asked for with the right look.
    pub base: Option<(u32, u32)>,
    pub paper: Option<(u32, u32)>,
    /// Whether that was on the screen.
    pub is_shown: bool,
    /// Whether it was off when we asked, so that it shows nothing.
    pub is_dark: bool,
    /// Since when it has the picture of the screensaver.
    pub picture: Option<Instant>,
    upper: Option<Upper>,
    pub events: Vec<Event>,
    pub due: Option<Instant>,
    /// The last frame is not on the screen yet.
    is_waiting: bool,
}

struct Upper {
    // The first ones go first: they use the surface.
    target: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    ui: Embedded,
    part: wl_subsurface::WlSubsurface,
    surface: wl_surface::WlSurface,
}

impl Screen {
    pub(super) fn next(&self) -> Option<Instant> {
        self.due.filter(|_| self.upper.is_some() && !self.is_waiting)
    }

    /// Takes the upper surface away.
    pub(super) fn lower(&mut self) {
        if let Some(Upper { target, ui, part, surface, .. }) = self.upper.take() {
            drop((target, ui));
            part.destroy();
            surface.destroy();
        }
        self.is_waiting = false;
    }

    fn end(mut self) {
        self.lower();
        self.role.destroy();
        self.surface.destroy();
        if let Some(place) = self.place {
            place.destroy();
        }
        if self.output.version() >= 3 {
            self.output.release();
        }
    }

    /// Everything is so much larger here than the compositor thinks.
    pub(super) fn factor(&self, wanted: f32) -> f32 {
        let (width, height) = self.size.unwrap_or((1, 1));
        let most = (width as f32 / LEAST.0).min(height as f32 / LEAST.1);
        wanted.min(most).max(1.0)
    }
}

impl Lock {
    pub(super) fn add_screen(
        &mut self,
        registry: &wl_registry::WlRegistry,
        number: u32,
        handle: &QueueHandle<Self>,
    ) {
        let output: wl_output::WlOutput = registry.bind(number, 3, handle, ());
        let surface = self.compositor.create_surface(handle, On { screen: number, is_upper: false });
        let role = self.lock.get_lock_surface(&surface, &output, handle, number);
        self.screens.push(Screen {
            number,
            place: self.places.as_ref().map(|places| places.get_xdg_output(&output, handle, number)),
            facts: Output { number, ..Default::default() },
            output,
            surface,
            role,
            size: None,
            scale: 1,
            base: None,
            paper: None,
            is_shown: false,
            is_dark: false,
            picture: None,
            upper: None,
            events: Vec::new(),
            due: None,
            is_waiting: false,
        });
        self.used.get_or_insert(number);
    }

    fn remove_screen(&mut self, number: u32) {
        let Some(place) = self.screens.iter().position(|screen| screen.number == number) else { return };
        self.screens.remove(place).end();
        self.pointed = self.pointed.filter(|(screen, _)| *screen != number);
        self.touched = self.touched.filter(|(screen, ..)| *screen != number);
        if self.used == Some(number) {
            self.used = self.screens.first().map(|screen| screen.number);
            self.redraw(Instant::now());
        }
    }

    pub(super) fn screen(&mut self, number: u32) -> Option<&mut Screen> {
        self.screens.iter_mut().find(|screen| screen.number == number)
    }

    /// Answers a new size at once with a picture that has it.
    fn fit(&mut self, number: u32, handle: &QueueHandle<Self>) -> Result<(), Box<dyn Error>> {
        let Some(screen) = self.screens.iter().find(|screen| screen.number == number) else { return Ok(()) };
        let Some((width, height)) = screen.size else { return Ok(()) };
        let pixels = (width * screen.scale as u32, height * screen.scale as u32);
        if screen.base == Some(pixels) {
            screen.surface.commit();
        } else {
            self.show_base(number, pixels, &plain(pixels), handle)?;
        }
        if let Some(screen) = self.screen(number) {
            (screen.due, screen.is_waiting) = (Some(Instant::now()), false);
        }
        Ok(())
    }

    /// Puts a picture on a screen, in memory that the compositor reads.
    fn show_base(
        &mut self,
        number: u32,
        (width, height): (u32, u32),
        pixels: &[u8],
        handle: &QueueHandle<Self>,
    ) -> Result<(), Box<dyn Error>> {
        let Some(screen) = self.screens.iter_mut().find(|screen| screen.number == number) else {
            return Ok(());
        };
        let file = std::fs::File::from(memfd_create("plumora-lock", MemfdFlags::CLOEXEC)?);
        file.write_all_at(pixels, 0)?;
        let (wide, high) = (i32::try_from(width)?, i32::try_from(height)?);
        let length = wide.checked_mul(high).and_then(|count| count.checked_mul(4)).ok_or("too large")?;
        let pool = self.memory.create_pool(file.as_fd(), length, handle, ());
        // It has no opacity, so that nothing shines through.
        let buffer = pool.create_buffer(0, wide, high, wide * 4, wl_shm::Format::Xrgb8888, handle, ());
        pool.destroy();
        screen.surface.set_buffer_scale(screen.scale);
        screen.surface.attach(Some(&buffer), 0, 0);
        screen.surface.damage_buffer(0, 0, wide, high);
        if !screen.is_shown {
            screen.surface.frame(handle, On { screen: number, is_upper: false });
        }
        screen.surface.commit();
        screen.base = Some((width, height));
        Ok(())
    }

    /// Asks for the pictures below that are missing, and shows those that have come.
    fn follow_papers(&mut self, handle: &QueueHandle<Self>, now: Instant) -> Result<(), Box<dyn Error>> {
        if self.is_rough {
            self.tell_simple(now);
            let look = Rough {
                letters: self.told.letters,
                is_busy: self.told.is_busy,
                is_bad: self.told.failure.is_some(),
            };
            let old =
                self.screens.iter().filter(|screen| screen.base.is_some() && screen.base != screen.paper);
            let old = old.filter_map(|screen| Some((screen.number, screen.base?, screen.scale as u32)));
            for (number, size, scale) in old.collect::<Vec<_>>() {
                self.show_base(number, size, &look.draw(size, scale), handle)?;
                if let Some(screen) = self.screen(number) {
                    screen.paper = Some(size);
                }
            }
            return Ok(());
        }
        let has_pictures = self.saver.as_ref().is_some_and(Saver::has_pictures);
        let picture = self.saver_picture();
        let Some(shell) = &mut self.shell else { return Ok(()) };
        shell.set_outputs(self.screens.iter().map(|screen| screen.facts.clone()).collect());
        for screen in &mut self.screens {
            if let Some(size) = screen.base.filter(|size| screen.paper != Some(*size)) {
                screen.paper = Some(size);
                match &picture {
                    Some(picture) => shell.draw_saver(screen.number, size, picture.clone()),
                    None if has_pictures => {}
                    None => shell.draw_lock_paper(screen.number, size),
                }
            }
        }
        for Painted { screen: number, size, pixels, .. } in std::mem::take(&mut shell.papers) {
            let is_wanted = |screen: &Screen| screen.number == number && screen.base == Some(size);
            if !self.screens.iter().any(is_wanted) {
                continue;
            }
            if let Some(pixels) = &pixels {
                if let Some(locked) = self.shell.as_mut().and_then(|shell| shell.locked.as_mut())
                    && self.saver.is_none()
                {
                    locked.is_bright = is_bright_above(pixels, size);
                }
                self.show_base(number, size, pixels, handle)?;
            }
            if let Some(screen) = self.screen(number) {
                (screen.picture, screen.due) = (Some(now), Some(now));
            }
        }
        Ok(())
    }

    /// The rough picture has only the field.
    fn tell_simple(&mut self, now: Instant) {
        if let Some(voice) = self.voice.as_mut().filter(|_| self.is_told) {
            let note = self.told.note.as_ref().map(|(note, _)| note.clone());
            let failure = self.told.failure.map(|word| Language::of_session().say(word).to_string());
            let said: Vec<String> = failure.into_iter().chain(note).collect();
            let (parts, focus) = voice::simple(&said.join(" "));
            voice.tell(&parts, focus, now);
        }
    }

    pub(super) fn draw(&mut self, handle: &QueueHandle<Self>, now: Instant) -> Result<(), Box<dyn Error>> {
        self.follow_papers(handle, now)?;
        if self.shell.is_none() {
            return Ok(());
        }
        let ready = self.screens.iter().filter(|screen| screen.base.is_some() && !screen.is_waiting);
        let ready = ready.filter(|screen| screen.due.is_some_and(|due| due <= now));
        for number in ready.map(|screen| screen.number).collect::<Vec<_>>() {
            if let Err(error) = self.raise(number, handle).and_then(|()| self.paint(number, handle, now)) {
                self.undress(&error.to_string());
                return self.follow_papers(handle, now);
            }
        }
        Ok(())
    }

    /// Makes the upper surface, and gives it the size of the screen.
    fn raise(&mut self, number: u32, handle: &QueueHandle<Self>) -> Result<(), Box<dyn Error>> {
        let Some(place) = self.screens.iter().position(|screen| screen.number == number) else {
            return Ok(());
        };
        let screen = &mut self.screens[place];
        let Some(size) = screen.base else { return Ok(()) };
        if let (Some(upper), Some(gpu)) = (&mut screen.upper, &self.gpu) {
            if (upper.config.width, upper.config.height) != size {
                (upper.config.width, upper.config.height) = size;
                upper.target.configure(&gpu.device, &upper.config);
            }
            upper.surface.set_buffer_scale(screen.scale);
            return Ok(());
        }
        let parts = self.parts.as_ref().ok_or("the compositor has no surfaces above others")?;
        let surface = self.compositor.create_surface(handle, On { screen: number, is_upper: true });
        // The pointer and the finger go to the one below.
        let nothing = self.compositor.create_region(handle, ());
        surface.set_input_region(Some(&nothing));
        nothing.destroy();
        surface.set_buffer_scale(screen.scale);
        let part = parts.get_subsurface(&surface, &screen.surface, handle, ());
        part.set_desync();
        screen.surface.commit();

        let instance = self.instance.get_or_insert_with(Gpu::quick_instance);
        let display = NonNull::new(self.connection.backend().display_ptr().cast()).ok_or("no display")?;
        let window = NonNull::new(surface.id().as_ptr().cast()).ok_or("no surface")?;
        // SAFETY: both pointers come from live objects of the Wayland library. The connection lives as long
        // as the program, and `lower` drops the target before the surface.
        let target = unsafe {
            instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle {
                raw_display_handle: Some(raw::RawDisplayHandle::Wayland(raw::WaylandDisplayHandle::new(
                    display,
                ))),
                raw_window_handle: raw::RawWindowHandle::Wayland(raw::WaylandWindowHandle::new(window)),
            })?
        };
        if self.gpu.is_none() {
            self.gpu = Some(pollster::block_on(Gpu::for_surface(instance, &target, Power::Low, None))?);
        }
        let gpu = self.gpu.as_ref().ok_or("no graphics card")?;
        if self.usual.is_none() {
            self.usual = Some(usual_config(gpu, &target)?);
        }
        let (mut config, kind) = self.usual.clone().ok_or("no graphics card")?;
        if !kind.1 {
            return Err("the graphics card draws nothing that shines through".into());
        }
        (config.width, config.height) = size;
        target.configure(&gpu.device, &config);
        let ui = interface(gpu, kind);
        screen.upper = Some(Upper { target, config, ui, part, surface });
        Ok(())
    }

    fn paint(&mut self, number: u32, handle: &QueueHandle<Self>, now: Instant) -> Result<(), Box<dyn Error>> {
        let is_used = self.used == Some(number);
        let wanted = self.factor;
        let Some(screen) = self.screens.iter_mut().find(|screen| screen.number == number) else {
            return Ok(());
        };
        let factor = screen.factor(wanted);
        let (Some(upper), Some(shell), Some(gpu)) = (&mut screen.upper, &mut self.shell, &self.gpu) else {
            return Ok(());
        };
        let frame = match upper.target.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame) | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => {
                frame
            }
            _ => {
                upper.target.configure(&gpu.device, &upper.config);
                screen.due = Some(now + Duration::from_millis(16));
                return Ok(());
            }
        };
        let texture = frame.texture.create_view(&Default::default());
        let (width, height) = screen.size.unwrap_or((1, 1));
        let points = |length: u32| (length as f32 / factor) as u32;
        if is_used {
            shell.screen = (points(width), points(height));
        }
        for event in screen.events.drain(..) {
            upper.ui.event(event);
        }
        upper.ui.ctx.theme = shell::theme(shell);
        let look = self.saver.as_ref().map(|saver| saver.look(screen.picture, shell.is_still(), now));
        let mut heard = None;
        upper.ui.ctx.set_accessibility(is_used && look.is_none() && self.voice.is_some());
        let mut program = |ui: &mut Ui| match look {
            Some((look, _)) => shell.show_saver(ui, look),
            None => {
                shell.show_lock(ui, is_used);
                heard = ui.ctx.accessibility().then(|| (told::gather(ui), ui.ctx.focus()));
            }
        };
        let scale = screen.scale as f32 * factor;
        let painted = upper.ui.draw(&texture, (upper.config.width, upper.config.height), scale, &mut program);
        // It says when this picture is on the screen, which is the time for the next one.
        upper.surface.frame(handle, On { screen: number, is_upper: true });
        gpu.queue.present(frame);
        screen.is_waiting = true;
        if let (Some((parts, focus)), Some(voice)) = (heard, &mut self.voice) {
            voice.tell(&parts, focus, now);
        }
        let again = match painted.repaint {
            Repaint::Now => Some(now),
            Repaint::After(wait) => Some(now + wait),
            Repaint::Wait => None,
        };
        screen.due = again.into_iter().chain(look.map(|(_, next)| next)).min();
        if self.pointed.is_some_and(|(screen, _)| screen == number) {
            self.look(match painted.cursor {
                _ if look.is_some() => None,
                Cursor::Hand => Some(Shape::Pointer),
                _ => Some(Shape::Default),
            });
        }
        Ok(())
    }
}

impl Dispatch<session_lock::ExtSessionLockV1, ()> for Lock {
    fn event(
        lock: &mut Self,
        _: &session_lock::ExtSessionLockV1,
        event: session_lock::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            session_lock::Event::Locked => lock.locked = Some(Instant::now()),
            session_lock::Event::Finished => lock.is_refused = true,
            _ => {}
        }
    }
}

impl Dispatch<ExtSessionLockSurfaceV1, u32> for Lock {
    fn event(
        lock: &mut Self,
        role: &ExtSessionLockSurfaceV1,
        event: lock_surface::Event,
        number: &u32,
        _: &Connection,
        handle: &QueueHandle<Self>,
    ) {
        if let lock_surface::Event::Configure { serial, width, height } = event {
            role.ack_configure(serial);
            if let Some(screen) = lock.screen(*number) {
                screen.size = Some((width.max(1), height.max(1)));
            }
            lock.try_to_fit(*number, handle);
        }
    }
}

impl Lock {
    /// Without a picture the compositor shows black, and another lock may have more luck.
    fn try_to_fit(&mut self, number: u32, handle: &QueueHandle<Self>) {
        if let Err(error) = self.fit(number, handle) {
            eprintln!("no picture for the lock: {error}");
            std::process::exit(1);
        }
    }
}

impl Dispatch<wl_surface::WlSurface, On> for Lock {
    fn event(
        lock: &mut Self,
        _: &wl_surface::WlSurface,
        event: wl_surface::Event,
        on: &On,
        _: &Connection,
        handle: &QueueHandle<Self>,
    ) {
        if let (wl_surface::Event::PreferredBufferScale { factor }, false) = (event, on.is_upper)
            && let Some(screen) = lock.screen(on.screen)
            && screen.scale != factor.max(1)
        {
            screen.scale = factor.max(1);
            lock.try_to_fit(on.screen, handle);
        }
    }
}

impl Dispatch<ZxdgOutputV1, u32> for Lock {
    fn event(
        lock: &mut Self,
        _: &ZxdgOutputV1,
        event: zxdg_output_v1::Event,
        number: &u32,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let Some(screen) = lock.screen(*number)
            && screen.facts.learn(event)
        {
            // It can have a picture of its own.
            screen.paper = None;
        }
    }
}

impl Dispatch<wl_callback::WlCallback, On> for Lock {
    fn event(
        lock: &mut Self,
        _: &wl_callback::WlCallback,
        _: wl_callback::Event,
        on: &On,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let Some(screen) = lock.screen(on.screen) {
            if on.is_upper { screen.is_waiting = false } else { screen.is_shown = true }
        }
    }
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Lock {
    fn event(
        lock: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        handle: &QueueHandle<Self>,
    ) {
        match event {
            wl_registry::Event::Global { name, interface, .. }
                if interface == wl_output::WlOutput::interface().name =>
            {
                lock.add_screen(registry, name, handle);
            }
            wl_registry::Event::GlobalRemove { name } => lock.remove_screen(name),
            _ => {}
        }
    }
}

impl Dispatch<wl_buffer::WlBuffer, ()> for Lock {
    fn event(
        _: &mut Self,
        buffer: &wl_buffer::WlBuffer,
        event: wl_buffer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_buffer::Event::Release = event {
            buffer.destroy();
        }
    }
}

delegate_noop!(Lock: ignore wl_compositor::WlCompositor);
delegate_noop!(Lock: ignore wl_subcompositor::WlSubcompositor);
delegate_noop!(Lock: ignore wl_subsurface::WlSubsurface);
delegate_noop!(Lock: ignore wl_region::WlRegion);
delegate_noop!(Lock: ignore wl_shm::WlShm);
delegate_noop!(Lock: ignore wl_shm_pool::WlShmPool);
delegate_noop!(Lock: ignore wl_output::WlOutput);
delegate_noop!(Lock: ignore ZxdgOutputManagerV1);
delegate_noop!(Lock: ignore WpCursorShapeManagerV1);
delegate_noop!(Lock: ignore WpCursorShapeDeviceV1);
delegate_noop!(Lock: ignore ExtSessionLockManagerV1);
