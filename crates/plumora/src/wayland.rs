//! Puts the views of the shell on the screen, as surfaces of the layer shell.

use crate::desk::Watch;
use crate::keys::Keys;
use crate::pictures::Pictures;
use crate::shell::{self, Face, Now, Painted, Paper, Shell, Space, State, View, Window, Wish};
use alovira::context::Command;
use alovira::context::{Repaint, Viewport};
use alovira::input::{Event, Modifiers};
use alovira::prelude::*;
use alovira::wgpu::{Gpu, Renderer, wgpu};
use alovira::{Embedded, Power};
use raw_window_handle as raw;
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::fs::{MemfdFlags, memfd_create};
use std::collections::HashMap;
use std::error::Error;
use std::os::fd::AsFd;
use std::os::unix::fs::FileExt;
use std::os::unix::net::UnixDatagram;
use std::ptr::NonNull;
use std::time::{Duration, Instant};
use wayland_client::backend::{ReadEventsGuard, WaylandError};
use wayland_client::globals::{GlobalList, GlobalListContents, registry_queue_init};
use wayland_client::protocol::{
    wl_buffer, wl_callback, wl_compositor, wl_keyboard, wl_output, wl_pointer, wl_region, wl_registry,
    wl_seat, wl_shm, wl_shm_pool, wl_surface, wl_touch,
};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, WEnum, delegate_noop, event_created_child};
use wayland_protocols::ext::workspace::v1::client::{
    ext_workspace_group_handle_v1 as space_group, ext_workspace_handle_v1 as space,
    ext_workspace_manager_v1 as spaces,
};
use wayland_protocols::wp::cursor_shape::v1::client::wp_cursor_shape_device_v1::{
    Shape as Pointer, WpCursorShapeDeviceV1,
};
use wayland_protocols::wp::cursor_shape::v1::client::wp_cursor_shape_manager_v1::WpCursorShapeManagerV1;
use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::zwp_virtual_keyboard_manager_v1::ZwpVirtualKeyboardManagerV1;
use wayland_protocols_wlr::foreign_toplevel::v1::client::{
    zwlr_foreign_toplevel_handle_v1 as toplevel, zwlr_foreign_toplevel_manager_v1 as toplevels,
};
use wayland_protocols_wlr::layer_shell::v1::client::{
    zwlr_layer_shell_v1::{self as layer_shell, Layer},
    zwlr_layer_surface_v1::{self as layer_surface, Anchor, KeyboardInteractivity},
};

mod awake;
mod bars;
mod dim;
mod fit;
mod front;
mod icons;
mod input;
mod larger;
pub mod lock;
mod panes;
mod places;
mod popups;
mod reader;
mod recorder;
mod repeat;
mod retire;
mod things;
mod transfer;
mod typist;
mod wake;
mod windows;
mod words;

use awake::Keeper;
use bars::Bars;
use dim::Dim;
use fit::Fit;
use front::Front;
use icons::Icons;
use larger::Larger;
use panes::{Pane, Spot};
use places::Places;
use popups::PopupsFace;
use reader::{Reach, Reading, Told};
use recorder::Recorder;
use repeat::{Held, Rhythm};
use retire::Retired;
use transfer::{Own, Transfer};
use typist::Typist;
use wake::Wake;
use windows::SpaceGroup;
use words::wishes;

/// How long after a view has gone its memory goes back: another one often follows at once.
const TIDY: Duration = Duration::from_secs(3);

/// What every screen has, beside its bars.
const ALWAYS: [View; 2] = [View::Wallpaper, View::Clock];

pub struct Desktop {
    pub shell: Shell,
    connection: Connection,
    compositor: wl_compositor::WlCompositor,
    layers: layer_shell::ZwlrLayerShellV1,
    pub memory: wl_shm::WlShm,
    /// The screens, with the numbers and the names that the compositor gives them.
    screens: Vec<(u32, wl_output::WlOutput, String)>,
    places: Places,
    /// The screen on which one of the views was touched or pointed at. A window hides that.
    used: Option<u32>,
    /// How the surfaces are set up, and what they are like: their format, and whether what is behind
    /// them shines through.
    usual: Option<(wgpu::SurfaceConfiguration, Kind)>,
    /// The interface of the view that opens next.
    spare: Option<(Kind, Embedded)>,
    /// What the large clock shows.
    face: Option<Face>,
    icons: Icons,
    things: things::Things,
    /// What all views have shown last.
    state: Option<State>,
    /// When memory that is free goes back to the system.
    tidy: Option<Instant>,
    bars: Bars,
    /// The stage for which the views are set up.
    staged: Option<u32>,
    seat: Option<wl_seat::WlSeat>,
    pointer: Option<wl_pointer::WlPointer>,
    pointers: Option<WpCursorShapeManagerV1>,
    /// Sets the picture of the pointer.
    pointer_look: Option<WpCursorShapeDeviceV1>,
    /// The number of the event with which the pointer came, and the picture it has since then.
    pointer_now: (u32, Option<Pointer>),
    keyboard: Option<wl_keyboard::WlKeyboard>,
    touch: Option<wl_touch::WlTouch>,
    keys: Option<Keys>,
    recorder: Recorder,
    held: Option<Held>,
    reach: Reach,
    rhythm: Rhythm,
    /// Makes keyboards such as the one on the screen, and types for that one while it is there.
    typing: Option<ZwpVirtualKeyboardManagerV1>,
    typist: Option<Typist>,
    /// The number of the layout that is on for the real keyboard, and what it was when the one on the
    /// screen has typed last, with the layout of that.
    real_layout: u32,
    last_layout: Option<(u32, u32)>,
    instance: wgpu::Instance,
    gpu: Option<Gpu>,
    panes: Vec<Pane>,
    retired: Vec<Retired>,
    /// The view below the pointer, and below the finger.
    pointed: Option<Spot>,
    pointer_at: Vec2,
    /// Whether a button is held that went down on the free desktop.
    is_grabbed: bool,
    /// Since when there is time for what moves.
    began: Instant,
    /// The keys such as Shift that are held.
    modifiers: Modifiers,
    transfer: Transfer,
    touched: Option<(Spot, i32, Vec2)>,
    windows: HashMap<u32, (toplevel::ZwlrForeignToplevelHandleV1, Window)>,
    space_manager: Option<spaces::ExtWorkspaceManagerV1>,
    spaces: Vec<(space::ExtWorkspaceHandleV1, Space)>,
    /// The groups of workspaces, with their screens and what is in them.
    space_groups: Vec<SpaceGroup>,
    pub pictures: Option<Pictures>,
    /// The window whose picture was above the bar last.
    peeked: Option<u32>,
    popups: PopupsFace,
    /// Whether there was a screen that is on, the last time that somebody looked.
    has_screens: bool,
    /// What keeps the screens on, and what makes them darker.
    keeper: Keeper,
    dim: Dim,
    failure: Option<String>,
    front: Front,
}

pub fn run(shell: Shell) -> Result<(), Box<dyn Error>> {
    let connection = Connection::connect_to_env().map_err(|error| format!("no Wayland desktop: {error}"))?;
    let (globals, mut queue) = registry_queue_init::<Desktop>(&connection)?;
    let handle = queue.handle();
    let mut desktop = Desktop::new(shell, &connection, &globals, &handle)?;
    // Without it the bar only starts programs.
    let _windows: Option<toplevels::ZwlrForeignToplevelManagerV1> = globals.bind(&handle, 1..=3, ()).ok();
    desktop.places.manager = globals.bind(&handle, 1..=3, ()).ok();
    // Without it the overview shows only the windows.
    desktop.space_manager = globals.bind(&handle, 1..=1, ()).ok();
    let is_login = desktop.shell.login.is_some();
    if !is_login {
        desktop.pictures = Pictures::new(&globals, &handle);
        desktop.shell.has_pictures = desktop.pictures.is_some();
        desktop.keeper = Keeper::new(&globals, &handle);
        desktop.dim = Dim::new(&globals, &handle);
        desktop.front.manager = globals.bind(&handle, 1..=1, ()).ok();
        desktop.recorder = Recorder::new(&globals, &handle);
        desktop.shell.can_have_all_keys = desktop.recorder.is_possible();
    }
    // Also before the login: somebody who cannot use a keyboard has a password too.
    desktop.typing = globals.bind(&handle, 1..=1, ()).ok();
    desktop.shell.can_type = desktop.typing.is_some();
    for global in globals.contents().clone_list() {
        if global.interface == wl_output::WlOutput::interface().name {
            desktop.add_screen(globals.registry(), global.name, &handle);
        }
    }
    if is_login {
        desktop.open(View::Login.into(), &handle);
    } else {
        desktop.shell.listen();
        desktop.shell.begin_notices();
        desktop.shell.read_extras();
        desktop.shell.start_programs();
        desktop.shell.start_energy();
        desktop.shell.follow_drives();
        desktop.shell.start_devices();
        desktop.shell.start_afar();
    }
    desktop.shell.follow_reader();
    let wishes = if is_login { Err(std::io::Error::other("nobody has logged in")) } else { wishes() };
    if !is_login && let Err(error) = &wishes {
        eprintln!("the Windows key does not open the menu: {error}");
    }

    let wake = Wake::new().inspect_err(|error| eprintln!("the clock can be late after sleep: {error}")).ok();

    let watch = (!is_login).then(Watch::new).and_then(|watch| {
        watch.inspect_err(|error| eprintln!("the icons do not follow their folder: {error}")).ok()
    });
    let mut is_mounted = false;

    let mut word = vec![0; crate::LONGEST];
    loop {
        // First of all: while something moves, there is always more to do below, and a key had to wait
        // until it stood still.
        while let Some(length) = wishes.as_ref().ok().and_then(|socket| socket.recv(&mut word).ok()) {
            desktop.wish(&word[..length]);
        }
        if wake.as_ref().is_some_and(Wake::has_jumped) | desktop.shell.hear() | desktop.shell.follow_energy()
        {
            desktop.refresh();
        }
        // Also while nobody shows them: what was heard is gone then.
        if is_mounted {
            desktop.shell.look_at_drives();
        }
        if (watch.as_ref().is_some_and(Watch::has_changed) | is_mounted) && desktop.shell.has_icons() {
            desktop.shell.read_icons();
        }
        queue.dispatch_pending(&mut desktop)?;
        desktop.repeat();
        desktop.follow(&handle)?;
        desktop.draw(&handle)?;
        if let Some(failure) = desktop.failure.take() {
            return Err(failure.into());
        }
        if desktop.shell.login.as_ref().is_some_and(|login| login.done) {
            return Ok(());
        }
        desktop.rest_icons();
        desktop.rest_things();
        desktop.tidy_up();
        desktop.shell.keep_programs();
        let is_sent = flush(&connection)?;
        let Some(guard) = queue.prepare_read() else { continue };
        let wait = desktop.time_to_rest();
        let ready = {
            let mut files = vec![way_out(&guard, is_sent)];
            files.extend(wishes.as_ref().ok().map(|socket| PollFd::new(socket, PollFlags::IN)));
            files.extend(desktop.shell.worker.bell().map(|bell| PollFd::new(bell, PollFlags::IN)));
            files.extend(wake.as_ref().map(|wake| PollFd::new(wake.file(), PollFlags::IN)));
            files.extend(watch.iter().flat_map(Watch::files));
            let ready = match poll(&mut files, wait.as_ref()) {
                Ok(_) => can_be_read(&files[0]),
                Err(rustix::io::Errno::INTR) => false,
                Err(error) => return Err(error.into()),
            };
            // The kernel tells it once, and only here.
            is_mounted = watch.is_some() && files.last().is_some_and(|file| !file.revents().is_empty());
            ready
        };
        if ready {
            guard.read()?;
        } else {
            drop(guard);
        }
    }
}

/// Sends what was wished for. A compositor that is busy takes the rest later, which is no failure: says whether
/// it has everything.
fn flush(connection: &Connection) -> Result<bool, Box<dyn Error>> {
    match connection.flush() {
        Ok(()) => Ok(true),
        Err(WaylandError::Io(error)) if error.kind() == std::io::ErrorKind::WouldBlock => Ok(false),
        Err(error) => Err(error.into()),
    }
}

/// Waits for what the compositor says, and until it takes more if it does not have everything.
fn way_out(reading: &ReadEventsGuard, is_sent: bool) -> PollFd<'_> {
    let wanted = if is_sent { PollFlags::IN } else { PollFlags::IN | PollFlags::OUT };
    PollFd::from_borrowed_fd(reading.connection_fd(), wanted)
}

/// Whether there is something to read, or the end. That more can be sent is neither.
fn can_be_read(file: &PollFd) -> bool {
    !file.revents().difference(PollFlags::OUT).is_empty()
}

type Kind = (wgpu::TextureFormat, bool);

/// What draws a view. This takes a tenth of a second: it opens the fonts and prepares the card.
fn interface(gpu: &Gpu, (format, see_through): Kind) -> Embedded {
    let mut ui = Embedded::new(&gpu.device, &gpu.queue, format);
    if see_through {
        ui.renderer = Renderer::see_through(&gpu.device, &gpu.queue, format);
        ui.ctx.clear = Color::TRANSPARENT;
    }
    ui
}

/// One frame, as `Embedded::draw` makes it. What a field copies comes back: Alovira would give it to the clipboard
/// of X11, and wait for that. Also when the next frame is due, and what the pointer looks like.
fn paint(
    ui: &mut Embedded,
    target: &wgpu::TextureView,
    (size, scale): ((u32, u32), f32),
    (events, time): (Vec<Event>, f64),
    program: &mut impl Program,
) -> (Repaint, Cursor, Option<String>) {
    ui.renderer.take_measurements(|id, measured| _ = ui.ctx.set_measurement(id, measured));
    let viewport = Viewport::new(vec2(size.0 as f32, size.1 as f32) / scale, scale);
    let out = ui.ctx.run(viewport, time, events, |ctx| Ui::root(ctx, |ui| program.ui(ui)));
    let mut copied = None;
    for command in &out.commands {
        match command {
            Command::Copy(text) => copied = Some(text.clone()),
            command => ui.renderer.apply(command),
        }
    }
    ui.renderer.render(target, viewport, &out, &mut ui.ctx.text);
    // What lies behind glass is known a little later, and may change the color of its text.
    let repaint = if ui.renderer.is_measuring() { Repaint::Now } else { out.repaint };
    (repaint, out.cursor, copied)
}

/// Takes everything out of a picture with an empty frame that nobody sees. Alovira 0.10 remembers
/// what was in the last one when the size changes, and ends if the first one of the new size is
/// still empty, as in the overview.
fn forget(ui: &mut Embedded, size: (u32, u32), scale: f32) {
    let viewport = Viewport::new(vec2(size.0 as f32, size.1 as f32) / scale, scale);
    let empty = ui.ctx.run(viewport, 0.0, [], |_| {});
    ui.renderer.prepare(viewport, &empty, &mut ui.ctx.text);
}

/// The C library keeps what was freed between things that are still used.
fn give_back() {
    unsafe extern "C" {
        fn malloc_trim(rest: usize) -> std::ffi::c_int;
    }
    // SAFETY: it takes a number and only touches memory that nobody uses.
    unsafe { malloc_trim(0) };
}

/// What the pointer looks like above something that wants this.
fn pointer_for(cursor: Cursor) -> Pointer {
    match cursor {
        Cursor::Hand => Pointer::Pointer,
        Cursor::Text => Pointer::Text,
        Cursor::Grab => Pointer::Grab,
        _ => Pointer::Default,
    }
}

/// How long something waits, as the kernel takes it.
pub(crate) fn time_for(wait: Duration) -> Timespec {
    Timespec { tv_sec: wait.as_secs() as _, tv_nsec: wait.subsec_nanos() as _ }
}

impl Desktop {
    /// Memory with pixels in it, which the compositor reads. It is destroyed when the compositor gives it back.
    fn buffer_of(
        &self,
        pixels: &[u8],
        (width, height): (i32, i32),
        format: wl_shm::Format,
        handle: &QueueHandle<Self>,
    ) -> std::io::Result<wl_buffer::WlBuffer> {
        const BYTES: i32 = 4;
        let file = std::fs::File::from(memfd_create("plumora-pixels", MemfdFlags::CLOEXEC)?);
        file.write_all_at(pixels, 0)?;
        let pool = self.memory.create_pool(file.as_fd(), width * height * BYTES, handle, ());
        let buffer = pool.create_buffer(0, width, height, width * BYTES, format, handle, ());
        pool.destroy();
        Ok(buffer)
    }

    fn new(
        shell: Shell,
        connection: &Connection,
        globals: &GlobalList,
        handle: &QueueHandle<Desktop>,
    ) -> Result<Desktop, Box<dyn Error>> {
        let seat = globals.bind(handle, 1..=5, ()).ok();
        let mut shell = shell;
        shell.zoom = 1.0;
        let transfer = match shell.login {
            Some(_) => Transfer::default(),
            None => Transfer::new(globals, seat.as_ref(), handle),
        };
        shell.desk.can_drag = transfer.can_drag();
        Ok(Desktop {
            shell,
            connection: connection.clone(),
            compositor: globals.bind(handle, 4..=6, ())?,
            layers: globals
                .bind(handle, 1..=4, ())
                .map_err(|_| "the compositor has no layer shell; Undora uses labwc")?,
            memory: globals.bind(handle, 1..=1, ())?,
            screens: Vec::new(),
            places: Places::default(),
            used: None,
            usual: None,
            spare: None,
            face: None,
            icons: Icons::default(),
            things: things::Things::default(),
            state: None,
            // The start needs much for a moment, such as the drawing of the wallpaper.
            tidy: Some(Instant::now() + TIDY),
            bars: Bars::default(),
            staged: None,
            seat,
            pointer: None,
            pointers: globals.bind(handle, 1..=1, ()).ok(),
            pointer_look: None,
            pointer_now: (0, None),
            keyboard: None,
            touch: None,
            keys: None,
            recorder: Recorder::default(),
            held: None,
            reach: Reach::default(),
            rhythm: Rhythm::default(),
            typing: None,
            typist: None,
            real_layout: 0,
            last_layout: None,
            instance: Gpu::quick_instance(),
            gpu: None,
            panes: Vec::new(),
            retired: Vec::new(),
            pointed: None,
            pointer_at: Vec2::ZERO,
            is_grabbed: false,
            began: Instant::now(),
            modifiers: Modifiers::default(),
            transfer,
            touched: None,
            windows: HashMap::new(),
            space_manager: None,
            spaces: Vec::new(),
            space_groups: Vec::new(),
            pictures: None,
            peeked: None,
            popups: PopupsFace::default(),
            has_screens: false,
            keeper: Keeper::default(),
            dim: Dim::default(),
            failure: None,
            front: Front::default(),
        })
    }

    /// Gives back what was needed only for a moment, and makes ready what the next view needs.
    fn tidy_up(&mut self) {
        if self.tidy.is_none_or(|due| due > Instant::now()) {
            return;
        }
        self.tidy = None;
        let is_shown = |pane: &Pane| matches!(pane.spot.view, View::Overview | View::Peek);
        if !self.panes.iter().any(is_shown) {
            self.shell.pictures.clear();
        }
        // It is most of the time that a view needs to open.
        if let (None, Some(gpu), Some((_, kind))) = (&self.spare, &self.gpu, &self.usual) {
            self.spare = Some((*kind, interface(gpu, *kind)));
        }
        give_back();
    }

    /// How long nothing has to be done, if nothing happens. Without an answer that is for ever.
    fn time_to_rest(&self) -> Option<Timespec> {
        let panes = self.panes.iter().filter(|pane| pane.canvas.is_some()).filter_map(Pane::next);
        let pictures = self.pictures.as_ref().and_then(Pictures::due);
        let (energy, popups) = (self.shell.energy_due(), self.shell.popups.due());
        let others = [pictures, self.tidy, self.icons.rest, self.shell.programs_due(), energy, self.dim.due]
            .into_iter()
            .chain([popups, self.things.rest, self.shell.extras_due(), self.shell.notes_due()]);
        let wait = panes
            .chain(others.flatten())
            .chain(self.retired.iter().map(Retired::due))
            .chain(self.held.map(|held| held.due))
            .min();
        let wait = wait.map(|due| due.saturating_duration_since(Instant::now()));
        wait.map(time_for)
    }

    /// A screen was there from the start, or has just come.
    fn add_screen(&mut self, registry: &wl_registry::WlRegistry, screen: u32, handle: &QueueHandle<Self>) {
        let output = registry.bind(screen, 4, handle, ());
        self.places.add(screen, &output, handle);
        self.screens.push((screen, output, String::new()));
        let views = if self.shell.login.is_some() { &ALWAYS[..1] } else { &ALWAYS };
        for view in views {
            self.open(Spot::on(*view, screen), handle);
        }
    }

    fn remove_screen(&mut self, screen: u32) {
        self.screens
            .extract_if(.., |(known, ..)| *known == screen)
            .for_each(|(_, output, _)| output.release());
        self.places.remove(screen);
        ALWAYS.iter().for_each(|view| self.close(Spot::on(*view, screen)));
        self.close_bars(screen);
        self.close(Spot::on(View::Icons, screen));
        self.uncover(screen);
        self.shell.forget_screen(screen);
        self.used = self.used.filter(|used| *used != screen);
        self.shell.stage = self.shell.stage.filter(|stage| *stage != screen);
        // The compositor says it too, but then nobody here knows any more which screen that was.
        self.windows.values_mut().for_each(|(_, window)| window.screens.retain(|known| *known != screen));
        self.space_groups.iter_mut().for_each(|group| group.screens.retain(|known| *known != screen));
        self.list_windows();
        self.list_spaces();
        self.measure();
    }

    /// Tells the shell how much room there is for what opens next.
    fn measure(&mut self) {
        let papers =
            self.panes.iter().filter(|pane| pane.spot.view == View::Wallpaper && pane.wallpaper.is_some());
        let used = |pane: &&Pane| Some(pane.spot.screen) == self.used;
        // The compositor chooses the screen if nobody here knows which one is used.
        let smallest = || papers.clone().min_by_key(|pane| pane.size.0 * pane.size.1);
        if let Some(pane) = papers.clone().find(used).or_else(smallest) {
            (self.shell.screen, self.shell.bars.used) = (pane.room(), pane.spot.screen);
        }
        self.shell.bars.sizes = papers.map(|pane| (pane.spot.screen, pane.room())).collect();
    }

    /// A screen has another size now: what is open would reach out of a smaller one. That the pointer goes to
    /// another screen changes nothing for what is open.
    fn follow_screen(&mut self) {
        let before = self.shell.screen;
        self.measure();
        if self.shell.screen == before {
            return;
        }
        self.fit_popups();
        let open = self.shell.open;
        self.panes.iter_mut().filter(|pane| Some(pane.spot.view) == open).for_each(|pane| {
            pane.due = Some(Instant::now());
        });
    }

    /// The person is at this view now.
    fn come(&mut self, spot: Option<Spot>) {
        if let Some(spot) = spot.filter(|spot| spot.screen != 0 && Some(spot.screen) != self.shell.stage) {
            self.shell.here = spot.screen;
            if spot.view == View::Bar {
                self.shell.bars.now = spot.edge;
            }
            if self.used != Some(spot.screen) {
                self.used = Some(spot.screen);
                self.measure();
            }
        }
    }

    /// Where something opens: on the screen that is used, but never on the stage.
    fn popup_screen(&self) -> Option<u32> {
        let stage = self.shell.stage;
        let other = || self.screens.iter().map(|(number, ..)| *number).find(|number| Some(*number) != stage);
        let used = self.used.filter(|used| Some(*used) != stage);
        if stage.is_some() { used.or_else(other) } else { used }
    }

    /// The stage keeps only its wallpaper, which then covers the icons too.
    fn set_stage(&mut self, handle: &QueueHandle<Self>) {
        let old = std::mem::replace(&mut self.staged, self.shell.stage);
        for screen in [old, self.shell.stage].into_iter().flatten() {
            if !self.screens.iter().any(|(known, ..)| *known == screen) {
                continue;
            }
            for view in ALWAYS {
                self.close(Spot::on(view, screen));
                if view == View::Wallpaper || self.shell.stage != Some(screen) {
                    self.open(Spot::on(view, screen), handle);
                }
            }
            // They come again above the new wallpaper.
            self.close(Spot::on(View::Icons, screen));
        }
        self.used = self.popup_screen();
        self.measure();
    }

    /// Makes the screen the way the shell wants it.
    fn follow(&mut self, handle: &QueueHandle<Self>) -> Result<(), Box<dyn Error>> {
        // Not while the events are read: when one screen takes the place of another, the old one can go first.
        let had_screens = std::mem::replace(&mut self.has_screens, !self.screens.is_empty());
        if had_screens && !self.has_screens {
            self.shell.last_screen_went();
        }
        if self.staged != self.shell.stage {
            self.set_stage(handle);
        }
        self.follow_letters(handle);
        self.show_papers(handle)?;
        self.follow_papers(handle)?;
        self.follow_icons(handle);
        self.hear_guest();
        self.hear_pasted();
        self.follow_errands(handle);
        self.shell.follow_extras();
        self.follow_things(handle);
        if self.shell.open != Some(View::Settings) {
            let is_seen = self.panes.iter().any(|pane| pane.spot.view == View::Settings);
            if is_seen { self.shell.rest_settings() } else { self.shell.end_settings() }
        }
        self.shell.rest_networks();
        self.shell.rest_meter();
        self.shell.forget_card();
        self.shell.follow_pages();
        self.shell.follow_leave();
        self.shell.forget_level();
        if std::mem::take(&mut self.shell.moved) {
            self.close(View::Choices.into());
            self.close(View::Extra.into());
        }
        self.follow_board(handle);
        self.follow_keeper(handle);
        self.follow_dim(handle)?;
        self.shell.follow_tray();
        self.open_bars(handle);
        self.follow_views(handle);
        self.follow_recorder(handle);
        self.follow_popups(handle);
        self.follow_retired();
        self.follow_reader();
        self.fit_panel();
        self.fit_page();
        self.fit_leave();
        self.move_clicks();
        self.fit_tray();
        self.ask_for_front(handle);
        self.fit_extra();
        self.follow_pointer();
        self.follow_clock();
        self.tuck_bars();
        self.lend_keys();
        self.take_pictures(handle);
        for wish in std::mem::take(&mut self.shell.wishes) {
            self.fulfil(wish);
        }
        Ok(())
    }

    /// Draws the wallpapers again that are no longer what the shell wants.
    fn follow_papers(&mut self, handle: &QueueHandle<Self>) -> Result<(), Box<dyn Error>> {
        let old = self.panes.iter().filter_map(|pane| Some((pane.spot, pane.wallpaper.as_ref()?)));
        let old = old.filter(|(spot, (_, paper))| *paper != self.shell.paper(spot.screen));
        let old = old.map(|(spot, (size, _))| (spot, *size));
        for (spot, size) in old.collect::<Vec<_>>() {
            self.paint(spot, size, handle)?;
        }
        Ok(())
    }

    /// Opens what the shell has opened, and lets go what it has closed.
    fn follow_views(&mut self, handle: &QueueHandle<Self>) {
        for view in [
            View::Start,
            View::Quick,
            View::Card,
            View::Page,
            View::Leave,
            View::Choices,
            View::Extra,
            View::Overview,
            View::Settings,
            View::Emoji,
            View::Sheet,
            View::Run,
            View::Clips,
            View::Board,
            View::Level,
            View::Tray,
            View::Clicks,
            View::Peek,
            View::Tip,
        ] {
            let pane = self.panes.iter().find(|pane| pane.spot.view == view);
            let mut leaving = pane.map(|pane| pane.leaving);
            let wanted = match view {
                View::Level => self.shell.level.is_some(),
                View::Board => self.shell.board.is_some(),
                View::Clicks => self.shell.access.hover,
                View::Peek => self.shell.peek.as_ref().is_some_and(|peek| peek.shown),
                View::Tip => self.shell.has_tip(),
                _ => self.shell.open == Some(view),
            };
            // A sign was used on another screen than the one before.
            if matches!(view, View::Tray | View::Tip | View::Peek)
                && wanted
                && pane.is_some_and(|pane| pane.screen != self.popup_screen())
                && (leaving == Some(true) || self.shell.tray.elsewhere)
            {
                self.close(view.into());
                leaving = None;
            }
            match (wanted, leaving) {
                (true, None) => {
                    self.open(view.into(), handle);
                    // What opens last is above the others, and this has to be reached beside all of them. It comes
                    // again below, as it is further on in the list.
                    if !matches!(view, View::Clicks | View::Peek | View::Tip | View::Level) {
                        self.close(View::Clicks.into());
                    }
                }
                (true, Some(true)) => self.leave(view, false, handle),
                (false, Some(false)) => self.leave(view, true, handle),
                _ => {}
            }
        }
        self.shell.tray.elsewhere = false;
    }

    /// The open panel becomes higher when something plays, and lower when that has ended.
    fn fit_panel(&mut self) {
        if !std::mem::take(&mut self.shell.media.resized) {
            return;
        }
        self.fit(View::Quick.into(), |_, _| ());
    }

    /// Each page is as high as what it shows, and one can follow another in the same place.
    fn fit_page(&mut self) {
        if !std::mem::take(&mut self.shell.page_moved) {
            return;
        }
        if self.is_open(View::Page) {
            self.fit(View::Page.into(), |desktop, pane| {
                pane.layer.set_keyboard_interactivity(desktop.keys_for(View::Page));
            });
        }
    }

    /// The menus of the signs follow each other in one place, and each is as high as its lines.
    fn fit_tray(&mut self) {
        if !std::mem::take(&mut self.shell.tray.moved) {
            return;
        }
        for view in [View::Tray, View::Tip] {
            if self.is_open(view) {
                self.fit(view.into(), |desktop, pane| desktop.stand(&pane.layer, view, pane.screen));
            }
        }
    }

    /// The question before the end names more or less than before.
    fn fit_leave(&mut self) {
        if !std::mem::take(&mut self.shell.leaving.resized) {
            return;
        }
        if self.is_open(View::Leave) {
            self.fit(View::Leave.into(), |_, _| ());
        }
    }

    /// Asks the compositor for something that the shell wants from it.
    fn fulfil(&self, wish: Wish) {
        let window = |number: u32| self.windows.get(&number).map(|(window, _)| window);
        match wish {
            Wish::Activate(number) => {
                if let (Some(window), Some(seat)) = (window(number), &self.seat) {
                    window.unset_minimized();
                    window.activate(seat);
                }
            }
            Wish::Minimize(number) => {
                if let Some(window) = window(number) {
                    window.set_minimized();
                }
            }
            Wish::Size(number, size) => {
                if let Some(window) = window(number) {
                    if size == shell::Size::Full {
                        window.set_fullscreen(None);
                    } else {
                        window.unset_fullscreen();
                    }
                    match size {
                        shell::Size::Maximized => window.set_maximized(),
                        shell::Size::Own => window.unset_maximized(),
                        shell::Size::Full => {}
                    }
                }
            }
            Wish::Close(number) => {
                if let Some(window) = window(number) {
                    window.close();
                }
            }
            Wish::Go(screen, number) => {
                let wanted = |space: &Space| space.number == number && space.screen == screen;
                let space = self.spaces.iter().find(|(_, space)| wanted(space));
                if let (Some((space, _)), Some(manager)) = (space, &self.space_manager) {
                    space.activate();
                    manager.commit();
                }
            }
            Wish::RemoveSpace(number) => {
                let same = self.spaces.iter().filter(|(_, space)| space.number == number);
                same.for_each(|(space, _)| space.remove());
                if let Some(manager) = &self.space_manager {
                    manager.commit();
                }
            }
        }
    }

    /// The picture of a window stands above the place on the bar where the pointer is.
    fn follow_pointer(&mut self) {
        let Some(window) = self.shell.peek.as_ref().filter(|peek| peek.shown).map(|peek| peek.window) else {
            return;
        };
        if self.peeked != Some(window) {
            self.peeked = Some(window);
            self.fit(View::Peek.into(), |desktop, pane| desktop.stand(&pane.layer, View::Peek, pane.screen));
        }
    }

    /// Watches the windows whose pictures are on the screen.
    fn take_pictures(&mut self, handle: &QueueHandle<Self>) {
        let Some(pictures) = &mut self.pictures else { return };
        let wanted: Vec<u32> = match &self.shell.peek {
            _ if self.shell.open == Some(View::Overview) => {
                self.shell.windows.iter().map(|window| window.number).collect()
            }
            Some(peek) => vec![peek.window],
            None => Vec::new(),
        };
        pictures.watch(&wanted, &self.shell.windows, handle);
    }

    fn draw(&mut self, handle: &QueueHandle<Self>) -> Result<(), Box<dyn Error>> {
        let now = Instant::now();
        let mut gone = Vec::new();
        let mut look = None;
        let mut copied = None;
        let popups = self.popup_screen().or(self.screens.first().map(|(number, ..)| *number)).unwrap_or(0);
        for pane in &mut self.panes {
            if pane.next().is_none_or(|due| due > Instant::now()) {
                continue;
            }
            let pixels = pane.pixels();
            let Some(canvas) = &mut pane.canvas else { continue };
            let gpu = self.gpu.as_ref().ok_or("no graphics card")?;
            let frame = match canvas.target.get_current_texture() {
                wgpu::CurrentSurfaceTexture::Success(frame)
                | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
                _ => {
                    canvas.target.configure(&gpu.device, &canvas.config);
                    // Also what waits for it, such as a key, does not make it come sooner.
                    pane.again = Some(now + Duration::from_millis(16));
                    pane.due = pane.due.or(pane.again);
                    continue;
                }
            };
            pane.again = None;
            let texture = frame.texture.create_view(&Default::default());
            let size = (canvas.config.width, canvas.config.height);
            self.shell.here = match pane.spot.screen {
                // One that is open keeps its screen, wherever the pointer goes.
                0 => pane.screen.unwrap_or(popups),
                screen => screen,
            };
            if pane.spot.view == View::Bar {
                self.shell.bars.now = pane.spot.edge;
            }
            let theme = shell::theme(&self.shell);
            let is_thing = things::is_thing(pane.spot.view);
            // A thing that somebody uses remembers what the hand does.
            let is_used = pane.spot.view == View::Icons || is_thing && !pane.events.is_empty();
            if let (true, None, Some((_, kind))) = (is_used, &canvas.ui, &self.usual) {
                let spare = self.spare.take_if(|(ready, _)| ready == kind).map(|(_, ui)| ui);
                canvas.ui = Some(spare.unwrap_or_else(|| interface(gpu, *kind)));
                // The next view needs a spare one.
                self.tidy.get_or_insert(now + TIDY);
            }
            let mut borrowed = None;
            let ui = match (&mut canvas.ui, self.usual.as_ref().map(|(_, kind)| *kind)) {
                (Some(ui), _) => ui,
                (None, Some(kind)) => {
                    let spare = self.spare.take_if(|(ready, _)| *ready == kind);
                    &mut borrowed.insert(spare.unwrap_or_else(|| (kind, interface(gpu, kind)))).1
                }
                (None, None) => continue,
            };
            ui.ctx.theme = theme;
            reader::prepare(&mut ui.ctx, &mut self.shell, pane.spot, pane.reading.as_ref(), pane.leaving);
            let mut program = Show {
                shell: &mut self.shell,
                view: pane.spot.view,
                leaving: pane.leaving,
                is_there: true,
                told: None,
            };
            let news = (std::mem::take(&mut pane.events), self.began.elapsed().as_secs_f64());
            let (repaint, cursor, text) = paint(ui, &texture, (size, pixels), news, &mut program);
            copied = text.or(copied);
            let Show { is_there, told, .. } = program;
            let read_again = told.and_then(|told| {
                let size = (size, pixels);
                reader::show(&mut pane.reading, pane.spot, &self.shell, told, size, self.reach.at)
            });
            if let Some((_, ui)) = &mut borrowed {
                shell::forget_thing(&mut ui.ctx);
                forget(ui, size, pixels);
                self.spare = borrowed;
            }
            if pane.spot.view == View::Icons {
                self.icons.rest_later(now);
            } else if is_thing && canvas.ui.is_some() {
                self.things.rest_later(now);
            }
            if self.pointed == Some(pane.spot) {
                look = Some(pointer_for(cursor));
            }
            if !is_there {
                gone.push(pane.spot);
            }
            // It says when this picture is on the screen, which is the time for the next one.
            pane.surface.frame(handle, pane.spot);
            gpu.queue.present(frame);
            pane.fit.sent();
            pane.drawn = Some((now, false));
            let own = match repaint {
                // What still moves in a borrowed interface belongs to another view.
                _ if canvas.ui.is_none() => None,
                Repaint::Now => Some(now),
                Repaint::After(wait) => Some(now + wait),
                Repaint::Wait => None,
            };
            let rest = match pane.spot.view {
                View::Clock => Some(Now::read().rest()),
                View::Thing(id) => self.shell.thing_rest(id),
                _ => None,
            };
            pane.due = [own, rest.map(|rest| now + rest), read_again.map(|wait| now + wait)]
                .into_iter()
                .flatten()
                .min();
        }
        if let Some(text) = copied {
            self.offer(Own::Text(text), handle);
        }
        if let Some(look) = look {
            self.look(look);
        }
        for spot in gone {
            self.close(spot);
        }
        // Also after a change that was made while nothing was drawn.
        let state = Some(self.shell.state());
        if self.state != state {
            self.state = state;
            self.refresh();
        }
        Ok(())
    }

    /// Draws some of the views again.
    pub fn redraw(&mut self, wanted: impl Fn(View) -> bool) {
        for pane in self.panes.iter_mut().filter(|pane| wanted(pane.spot.view)) {
            pane.due = Some(Instant::now());
        }
    }

    /// Draws everything again, because something that all views show has changed. The large clock
    /// has a look of its own, see `follow_clock`, and so have the icons.
    fn refresh(&mut self) {
        self.redraw(|view| !matches!(view, View::Clock | View::Icons | View::Thing(_)));
    }

    /// Draws the large clock again only when it would look different. While a view is open there is no
    /// spare interface, and to make one takes longer than everything else that a view needs to open.
    fn follow_clock(&mut self) {
        let face = Some(self.shell.face());
        if self.face != face {
            self.face = face;
            self.redraw(|view| view == View::Clock);
        }
    }
}

struct Show<'a> {
    shell: &'a mut Shell,
    view: View,
    leaving: bool,
    is_there: bool,
    /// For a screen reader, if there is one.
    told: Option<Told>,
}

impl Program for Show<'_> {
    fn ui(&mut self, ui: &mut Ui) {
        self.is_there = self.shell.show(self.view, ui, self.leaving);
        self.told = ui.ctx.accessibility().then(|| (shell::told::gather(ui), ui.ctx.focus()));
    }
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Desktop {
    fn event(
        desktop: &mut Self,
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
                desktop.add_screen(registry, name, handle);
                desktop.shell.screen_came();
            }
            wl_registry::Event::GlobalRemove { name } => desktop.remove_screen(name),
            _ => {}
        }
    }
}

impl Dispatch<wl_buffer::WlBuffer, ()> for Desktop {
    fn event(
        _: &mut Self,
        buffer: &wl_buffer::WlBuffer,
        event: wl_buffer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        // The compositor has another wallpaper now, or a copy of its own.
        if let wl_buffer::Event::Release = event {
            buffer.destroy();
        }
    }
}

delegate_noop!(Desktop: ignore wl_compositor::WlCompositor);
delegate_noop!(Desktop: ignore wl_region::WlRegion);
delegate_noop!(Desktop: ignore WpCursorShapeManagerV1);
delegate_noop!(Desktop: ignore WpCursorShapeDeviceV1);
delegate_noop!(Desktop: ignore wl_shm::WlShm);
delegate_noop!(Desktop: ignore wl_shm_pool::WlShmPool);
delegate_noop!(Desktop: ignore layer_shell::ZwlrLayerShellV1);

impl Dispatch<wl_output::WlOutput, ()> for Desktop {
    fn event(
        desktop: &mut Self,
        output: &wl_output::WlOutput,
        event: wl_output::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_output::Event::Name { name } = event
            && let Some((number, _, known)) = desktop.screens.iter_mut().find(|(_, known, _)| known == output)
        {
            desktop.shell.output(*number).name.clone_from(&name);
            *known = name;
        }
    }
}
