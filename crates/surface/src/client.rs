//! The connection with the window manager, and waiting for what it tells.

use std::os::fd::{AsFd, BorrowedFd};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use plumora_base::Area;
use wayland_client::globals::{GlobalList, registry_queue_init};
use wayland_client::protocol::wl_output::WlOutput;
use wayland_client::protocol::wl_seat::WlSeat;
use wayland_client::{Connection, EventQueue, Proxy};
use wayland_protocols::ext::session_lock::v1::client::ext_session_lock_v1::ExtSessionLockV1;

use crate::board::{Board, Stroke};
use crate::captures::{Captures, WindowPicture};
use crate::carrying::{Brought, Carried, Carrying};
use crate::clipboard::Clipboard;
use crate::combination::Claim;
use crate::contents::Contents;
use crate::error::Error;
use crate::gestures::Swipe;
use crate::globals::Globals;
use crate::going::Going;
use crate::keyboard::{KeyAgain, Keyboard, Typing};
use crate::layer::{Depth, Keys, Layer, LayerId, Layers, Look};
use crate::lock;
use crate::method::Method;
use crate::own::{self, Deed, OwnWindow};
use crate::passes;
use crate::pointer::{Pointer, Shape};
use crate::popup::{self, Popup};
use crate::screens::{Screen, ScreenId, Screens};
use crate::shots::{self, ScreenPicture};
use crate::spaces::{Space, SpaceId, Spaces};
use crate::state::{Event, Stand, State};
use crate::target::Target;
use crate::times::{ScreenTimes, Times};
use crate::touch::Touch;
use crate::waiting::wait;
use crate::windows::{Choosing, Window, WindowId, Windows, Wish};
use crate::writer::Writer;

/// Nobody notices a picture that takes longer as the one of now.
const GLANCE: Duration = Duration::from_millis(300);

#[derive(Debug)]
pub struct Client {
    connection: Connection,
    offered: GlobalList,
    queue: EventQueue<State>,
    state: State,
    seat: Option<WlSeat>,
    lock: Option<ExtSessionLockV1>,
}

impl Client {
    pub fn connect() -> Result<Self, Error> {
        Self::begin(Connection::connect_to_env()?)
    }

    /// Not with the window manager of this session, but with the one behind this socket.
    pub fn over(socket: UnixStream) -> Result<Self, Error> {
        Self::begin(Connection::from_socket(socket)?)
    }

    fn begin(connection: Connection) -> Result<Self, Error> {
        let (list, mut queue) = registry_queue_init::<State>(&connection)?;
        let handle = queue.handle();
        let mut state = State {
            globals: Globals::bind(&list, &handle)?,
            screens: Screens::default(),
            layers: Layers::default(),
            going: Going::default(),
            pointer: Pointer::default(),
            swipe: Swipe::default(),
            keyboard: Keyboard::default(),
            touch: Touch::default(),
            method: Method::default(),
            writer: Writer::default(),
            windows: Windows::default(),
            times: Times::default(),
            spaces: Spaces::default(),
            captures: Captures::default(),
            clipboard: Clipboard::default(),
            carrying: Carrying::new(&list, &handle),
            last: None,
            can_blur: false,
            lock: Stand::default(),
            pass: None,
            events: Vec::new(),
        };
        for global in list.contents().clone_list() {
            if global.interface == WlOutput::interface().name {
                let sizes = state.globals.sizes.as_ref();
                state.screens.add(list.registry(), global.name, sizes, &handle);
            }
        }
        // Without one there is nothing to point with, and no keyboard.
        let seat: Option<WlSeat> = list.bind(&handle, 5..=9, ()).ok();
        state.clipboard = Clipboard::new(&list, seat.as_ref(), &handle);
        state.method = Method::new(&list, seat.as_ref(), &handle);
        // The names of the screens, what the seat has, and whether there is blur.
        queue.roundtrip(&mut state)?;
        Ok(Self { connection, offered: list, queue, state, seat, lock: None })
    }

    pub fn screens(&self) -> Vec<Screen> {
        self.state.screens.known().cloned().collect()
    }

    /// From now on [`Event::Windows`] and [`Event::Spaces`] come. Only the programs of the desktop hear of windows.
    pub fn follow_windows(&mut self) {
        let handle = self.queue.handle();
        self.state.windows.follow(&self.offered, &handle);
        self.state.spaces.follow(&self.offered, &handle);
        self.state.captures.follow(&self.offered, &handle);
    }

    /// In the order in which they came.
    pub fn windows(&self) -> Vec<Window> {
        self.state.windows.all().collect()
    }

    pub fn wish(&self, window: WindowId, wish: Wish) {
        let screen = match wish {
            Wish::ToScreen(id) => self.state.screens.known().find(|screen| screen.id == id),
            _ => None,
        };
        self.state.windows.wish(window, wish, screen.map(|screen| screen.name.as_str()));
    }

    /// How long the window manager needs for its pictures: [`Event::Times`] comes, if it can tell. Only after
    /// [`follow_windows`](Self::follow_windows).
    pub fn ask_for_times(&self) {
        self.state.windows.ask_for_times();
    }

    /// The last answer.
    pub fn times(&self) -> &[ScreenTimes] {
        self.state.times.known()
    }

    /// What somebody chooses from while Alt is held.
    pub fn choosing(&self) -> Option<&Choosing> {
        self.state.windows.choosing()
    }

    /// From now on there are pictures of these windows, and of no others. With each is how large it is shown, in pixels.
    /// [`Event::Picture`] says when there is one, and the next comes only after [`go_on`](Self::go_on).
    pub fn watch(&mut self, windows: &[(WindowId, (u32, u32))]) {
        let State { windows: known, captures, .. } = &mut self.state;
        captures.keep(&windows.iter().map(|(id, _)| *id).collect::<Vec<_>>());
        for (id, shown) in windows {
            if let Some(listed) = known.listed(*id) {
                captures.watch(*id, listed, *shown, &self.queue.handle());
            }
        }
    }

    pub fn picture(&self, window: WindowId) -> Option<&WindowPicture> {
        self.state.captures.picture(window)
    }

    /// The next picture comes as soon as the window looks different.
    pub fn go_on(&mut self, window: WindowId) {
        self.state.captures.go_on(window, &self.queue.handle());
    }

    /// Waits until everything has come that the window manager knows now, such as the windows after
    /// [`follow_windows`](Self::follow_windows).
    pub fn settle(&mut self) -> Result<(), Error> {
        // The first answers bring things that tell the rest.
        for _ in 0..2 {
            self.queue.roundtrip(&mut self.state)?;
        }
        Ok(())
    }

    /// How all screens look now, with every pixel, and with the pointer if somebody wants that. It waits for them. Before
    /// it, everything is known that the window manager has told.
    pub fn shoot(&mut self, with_pointer: bool) -> Result<Vec<ScreenPicture>, Error> {
        // What this program has just closed must not be in it.
        self.state.going.end();
        self.queue.roundtrip(&mut self.state)?;
        let screens = &self.state.screens;
        let outputs: Vec<_> = screens.known().filter_map(|it| Some((it.id, screens.output(it.id)?))).collect();
        let wanted = ((u32::MAX, u32::MAX), shots::PATIENCE);
        shots::shoot(&self.connection, &self.offered, &outputs, with_pointer, wanted)
    }

    /// The same of one screen, for somebody who waits for it: only so many times smaller, and nothing if that takes long.
    pub fn glance(&mut self, screen: ScreenId, smaller: u32) -> Option<WindowPicture> {
        self.state.going.end();
        let (width, height) = self.state.screens.known().find(|it| it.id == screen)?.size?;
        let outputs = [(screen, self.state.screens.output(screen)?)];
        let wanted = ((width / smaller, height / smaller), GLANCE);
        let shots = shots::shoot(&self.connection, &self.offered, &outputs, false, wanted);
        shots.ok()?.pop().map(|shot| shot.picture)
    }

    /// One screen after the other, and there from the first to the last.
    pub fn spaces(&self) -> Vec<Space> {
        self.state.spaces.all()
    }

    pub fn go_to(&self, space: SpaceId) {
        self.state.spaces.go_to(space);
    }

    pub fn add_space(&self, screen: ScreenId) {
        self.state.spaces.add(screen);
    }

    pub fn remove_space(&self, space: SpaceId) {
        self.state.spaces.remove(space);
    }

    /// Whether what is behind a layer can be blurred. [`Event::Blur`] says when that changes.
    pub fn can_blur(&self) -> bool {
        self.state.can_blur
    }

    /// Its first [`Event::Resized`] says that it can be drawn.
    pub fn open(&mut self, layer: &Layer) -> LayerId {
        let State { globals, screens, layers, .. } = &mut self.state;
        // On a screen that has just gone the window manager closes it at once, and says so.
        let output = screens.output(layer.screen);
        if layer.depth == Depth::Lock {
            return match self.lock.as_ref().zip(output) {
                Some((lock, output)) => {
                    lock::open(layers, &self.connection, &self.queue.handle(), globals, lock, output)
                }
                None => layers.next(),
            };
        }
        layers.open(&self.connection, &self.queue.handle(), globals, output, layer)
    }

    /// Locks the screens. [`Event::Locked`] or [`Event::Refused`] says how it went.
    pub fn lock(&mut self) -> Result<(), Error> {
        self.lock = Some(lock::begin(&self.offered, &self.queue.handle())?);
        Ok(())
    }

    /// Shows everything again, and waits until the window manager has heard it. Without this they stay locked, whatever
    /// becomes of this program.
    pub fn unlock(&mut self) -> Result<(), Error> {
        while self.lock.is_some() && self.state.lock == Stand::Waits {
            self.queue.blocking_dispatch(&mut self.state)?;
        }
        if let Some(lock) = self.lock.take().filter(|_| self.state.lock == Stand::Locked) {
            lock.unlock_and_destroy();
            self.queue.roundtrip(&mut self.state)?;
        }
        Ok(())
    }

    /// Its first [`Event::Resized`] says that it can be drawn. [`Event::Closed`] says that somebody wants to close it, and
    /// it stays until it is closed.
    pub fn open_window(&mut self, window: &OwnWindow) -> Option<LayerId> {
        let State { globals, layers, .. } = &mut self.state;
        own::open(layers, &self.connection, &self.queue.handle(), globals, window)
    }

    pub fn set_title(&mut self, id: LayerId, title: &str) {
        own::set_title(&self.state.layers, id, title);
    }

    /// Its first [`Event::Resized`] says that it can be drawn. There is none if its layer has gone.
    pub fn open_popup(&mut self, popup: &Popup) -> Option<LayerId> {
        let State { globals, layers, last, .. } = &mut self.state;
        let click = self.seat.as_ref().zip(*last);
        popup::open(layers, &self.connection, &self.queue.handle(), globals, popup, click)
    }

    /// Says whether it could be moved. Otherwise it has to be closed and opened again.
    pub fn change_popup(&mut self, id: LayerId, popup: &Popup) -> bool {
        popup::change(&self.state.layers, &self.state.globals, &self.queue.handle(), id, popup)
    }

    /// Moving and pulling need the button of the pointer to be down.
    pub fn act(&self, id: LayerId, deed: Deed) {
        own::act(&self.state.layers, id, deed, self.seat.as_ref().zip(self.state.pointer.click));
    }

    /// Whether a window is as large as the screen, and has no shadow.
    pub fn fills(&self, id: LayerId) -> bool {
        self.state.layers.fills(id)
    }

    /// A word for another program, with which its window may come to the front after the last click. Nothing if the window
    /// manager has none.
    pub fn pass(&mut self) -> Option<String> {
        let State { globals, pointer, pass, .. } = &mut self.state;
        *pass = None;
        let (passes, click) = globals.passes.as_ref().zip(self.seat.as_ref().zip(pointer.click))?;
        let asked = passes::ask(passes, click, &self.queue.handle());
        let answered = self.queue.roundtrip(&mut self.state);
        asked.destroy();
        answered.ok()?;
        self.state.pass.take()
    }

    /// From now on a layer gets the keyboard like this.
    pub fn set_keys(&mut self, id: LayerId, keys: Keys) {
        self.state.layers.set_keys(id, keys);
    }

    /// The popups of a layer have to be closed before it, and whoever draws into it has to be gone. Otherwise the keyboard
    /// does not come back from a popup.
    pub fn close(&mut self, id: LayerId) {
        self.state.layers.remove(id);
    }

    /// The same for a layer that is seen to go.
    pub fn fade(&mut self, id: LayerId) {
        let State { globals, layers, going, .. } = &mut self.state;
        if let Some(objects) = layers.remove(id) {
            going.add(objects, globals, &self.queue.handle());
        }
    }

    pub fn target(&self, id: LayerId) -> Option<Target> {
        self.state.layers.target(id)
    }

    /// The size of a layer in points, and how many pixels belong to a point.
    pub fn size(&self, id: LayerId) -> Option<((u32, u32), f32)> {
        self.state.layers.size(id)
    }

    pub fn set_look(&mut self, id: LayerId, look: Look) {
        let State { globals, layers, .. } = &mut self.state;
        layers.set_look(id, look, &globals.compositor, &self.queue.handle());
    }

    /// Has to come before the picture is shown.
    pub fn ask_for_frame(&self, id: LayerId) {
        self.state.layers.ask_for_frame(id, &self.queue.handle());
    }

    /// As long as this is so, the window gets the keys of the window manager too.
    pub fn claim_keys(&mut self, id: LayerId, is: bool) {
        let State { globals, layers, keyboard, .. } = &mut self.state;
        if keyboard.claim.as_ref().is_some_and(|(claimed, _)| *claimed == id) == is {
            return;
        }
        let parts = globals.claims.as_ref().zip(layers.surface(id)).zip(self.seat.as_ref());
        keyboard.claim = parts
            .filter(|_| is)
            .map(|((claims, surface), seat)| (id, Claim::new(claims, surface, seat, &self.queue.handle())));
    }

    /// How the keyboard writes now. Another one comes with [`KeyEvent::Held`](crate::KeyEvent).
    pub fn typing(&self) -> Typing {
        self.state.keyboard.typing()
    }

    /// The keys that were pressed last, such as `super+shift+left`. Nothing if they only count together with others.
    pub fn combination(&self) -> Option<&str> {
        self.state.keyboard.last()
    }

    /// For every program, until somebody copies something else or this program ends. Only after a click or a key.
    pub fn copy(&mut self, text: &str) {
        self.copy_contents(Contents::Text(text.into()));
    }

    /// The same with files. Another program can put copies of them somewhere.
    pub fn copy_files(&mut self, files: Vec<PathBuf>) {
        self.copy_contents(Contents::Files(files.into(), false));
    }

    /// Whoever pastes them takes them from where they are.
    pub fn cut_files(&mut self, files: Vec<PathBuf>) {
        self.copy_contents(Contents::Files(files.into(), true));
    }

    /// Those that were cut here are somewhere else now.
    pub fn end_cut(&mut self) {
        let State { clipboard, last, .. } = &mut self.state;
        clipboard.clear(*last);
    }

    /// From now on other programs can let go files over its layers and windows, and [`Event::Brought`] comes.
    pub fn take_files(&mut self) {
        self.state.carrying.takes = true;
    }

    pub fn brought(&mut self) -> Option<Brought> {
        self.state.carrying.take()
    }

    /// Whether files are copied or cut, here or in another program.
    pub fn has_files(&self) -> bool {
        self.state.clipboard.has_files()
    }

    /// Asks for them. [`Event::PastedFiles`] says that they are there.
    pub fn paste_files(&mut self, to: LayerId) {
        if self.state.clipboard.paste_files(to) {
            self.state.events.push(Event::PastedFiles(to));
        }
    }

    /// With whether they were cut.
    pub fn pasted_files(&mut self) -> Option<(Vec<PathBuf>, bool)> {
        self.state.clipboard.take_files()
    }

    fn copy_contents(&mut self, contents: Contents) {
        let State { clipboard, last, .. } = &mut self.state;
        clipboard.copy(contents, *last, &self.queue.handle());
    }

    /// Files follow the pointer or the finger that is down on this layer, until somebody lets go. From now on the layer
    /// hears nothing of that button or finger, but [`Event::Carried`] comes. Says whether it goes.
    pub fn carry(&mut self, from: LayerId, carried: Carried) -> bool {
        let State { globals, layers, clipboard, carrying, pointer, touch, .. } = &mut self.state;
        let (Some(devices), Some(surface), Some(press)) = (clipboard.device(), layers.surface(from), pointer.click)
        else {
            return false;
        };
        carrying.begin(devices, globals, (from, surface, press), carried, &self.queue.handle());
        touch.let_go();
        true
    }

    /// Where somebody writes on a layer, for the input method and its list of words. Nothing when nobody does any more.
    pub fn write_at(&mut self, id: LayerId, caret: Option<Area>) {
        self.state.method.write_at(id, caret);
    }

    /// From now on [`press`](Self::press) presses the keys of this board for whoever has the keyboard, and the next finger
    /// may come down before the last is lifted. Without a board nobody does. Only the programs of the desktop may do it.
    pub fn take_board(&mut self, board: Option<&Board>) -> Result<(), Error> {
        let State { writer, touch, .. } = &mut self.state;
        touch.roll(board.is_some());
        let Some(board) = board else {
            writer.let_go();
            return Ok(());
        };
        let seat = self.seat.as_ref().ok_or_else(|| Error::Unable("wl_seat".into()))?;
        writer.take(board, (&self.offered, seat), &self.queue.handle())
    }

    pub fn press(&mut self, stroke: Stroke, down: bool) {
        self.state.writer.press(stroke, down);
    }

    /// Whether [`Event::Writes`] comes.
    pub fn follow_writing(&mut self, is: bool) {
        if let Some(seat) = &self.seat {
            self.state.writer.follow(is, (&self.offered, seat), &self.queue.handle());
        }
    }

    /// Whether others can still have what was copied here.
    pub fn has_copied(&self) -> bool {
        self.state.clipboard.is_own()
    }

    /// Asks for the text that was copied last. [`Event::Pasted`] says that it is there.
    pub fn paste(&mut self, to: LayerId) {
        if self.state.clipboard.paste(to) {
            self.state.events.push(Event::Pasted(to));
        }
    }

    pub fn pasted(&mut self) -> Option<String> {
        self.state.clipboard.take()
    }

    /// Of the pointer, while it is on a layer of this program.
    pub fn set_shape(&mut self, shape: Shape) {
        self.state.pointer.set_shape(shape);
    }

    /// Waits until something happens, but not longer than `until`, and not when one of the files has something to
    /// read. Then there may be no events.
    pub fn wait(&mut self, until: Option<Instant>, files: &[BorrowedFd<'_>]) -> Result<Vec<Event>, Error> {
        let State { keyboard, clipboard, carrying, going, .. } = &self.state;
        let until = [until, going.due(), keyboard.due(), clipboard.due(), carrying.due()].into_iter().flatten().min();
        // Of its own, as the state changes while this waits.
        let pipes = [clipboard.pipe(), carrying.pipe()];
        let pipes = pipes.map(|pipe| pipe.and_then(|pipe| pipe.try_clone_to_owned().ok()));
        let files: Vec<_> = files.iter().copied().chain(pipes.iter().flatten().map(AsFd::as_fd)).collect();
        let mut events =
            wait(&self.connection, &mut self.queue, &mut self.state, |state| &mut state.events, until, &files)?;
        self.state.going.go_on(Instant::now());
        let read = self.state.clipboard.read(Instant::now());
        events.extend(read.map(|(id, files)| if files { Event::PastedFiles(id) } else { Event::Pasted(id) }));
        events.extend(self.state.carrying.read(Instant::now()).map(Event::Brought));
        if self.state.keyboard.asks(Instant::now()) {
            self.connection.display().sync(&self.queue.handle(), KeyAgain::First);
        }
        Ok(events)
    }
}
