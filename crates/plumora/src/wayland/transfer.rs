//! The clipboard, and files that the hand carries between the icons and other programs.

use super::*;
use crate::desk::{address_of, path_of};
use crate::files::Way;
use crate::shell::{Clip, Errand, Over};
use std::io::{Read, Write};
use std::os::fd::{BorrowedFd, OwnedFd};
use std::path::PathBuf;
use std::sync::Mutex;
use wayland_client::protocol::wl_data_device::{self, WlDataDevice};
use wayland_client::protocol::wl_data_device_manager::{DndAction, WlDataDeviceManager};
use wayland_client::protocol::wl_data_offer::{self, WlDataOffer};
use wayland_client::protocol::wl_data_source::{self, WlDataSource};

/// A list of addresses, and the same with a first line that says whether the files are copied or moved.
const LIST: &str = "text/uri-list";
const COPIED: &str = "x-special/gnome-copied-files";
/// How the programs of KDE know that files were cut.
const CUT: &str = "application/x-kde-cutselection";
const PLAIN: [&str; 2] = ["text/plain;charset=utf-8", "UTF8_STRING"];

/// Text for a field, the best first. A field has one line, which nobody fills with a book.
const TEXTS: [&str; 3] = [PLAIN[0], PLAIN[1], "text/plain"];
const MOST_LETTERS: usize = 10_000;

/// So long a program may take to say what is in its clipboard, and so much it may say.
const PATIENCE: Duration = Duration::from_secs(5);
const MOST: usize = 16 << 20;

/// So many kinds of an offer are looked at, and none with a longer name.
const MOST_KINDS: usize = 200;
const LONGEST_KIND: usize = 200;

/// What an offer of a program can be read as.
#[derive(Default)]
pub(super) struct Kinds(Mutex<Vec<String>>);

impl Kinds {
    /// The best way in which it gives files.
    fn of_files(&self) -> Option<&'static str> {
        self.first_of(&[COPIED, LIST])
    }

    fn add(&self, kind: String) {
        let mut known = self.0.lock().unwrap_or_else(|error| error.into_inner());
        if known.len() < MOST_KINDS && kind.len() <= LONGEST_KIND {
            known.push(kind);
        }
    }

    fn first_of(&self, kinds: &[&'static str]) -> Option<&'static str> {
        let known = self.0.lock().unwrap_or_else(|error| error.into_inner());
        kinds.iter().copied().find(|kind| known.iter().any(|known| known == kind))
    }
}

/// What we have in the clipboard.
pub(super) enum Own {
    Files(Clip),
    Text(String),
}

/// What is dragged from here.
struct Drag {
    source: WlDataSource,
    picture: Option<wl_surface::WlSurface>,
    keys: Vec<String>,
    files: Vec<PathBuf>,
}

/// What is dragged over the icons.
struct Guest {
    offer: WlDataOffer,
    /// What the compositor says that would happen now.
    way: Option<Way>,
    /// What was told to it last, as the way that fits best.
    preferred: Option<Way>,
    /// Without an answer of the program it is not known yet what it is.
    has_answer: bool,
    /// It was let go before that answer came.
    is_dropped: bool,
    addresses: Vec<String>,
}

#[derive(Default)]
pub(super) struct Transfer {
    manager: Option<WlDataDeviceManager>,
    device: Option<WlDataDevice>,
    /// What another program has in the clipboard, and what we have there.
    clipboard: Option<WlDataOffer>,
    own: Option<(WlDataSource, Own)>,
    drag: Option<Drag>,
    guest: Option<Guest>,
    /// How often something came over the icons. An answer can come when it has gone.
    turn: u32,
    /// Where it is.
    surface: Option<wl_surface::WlSurface>,
    /// The number of the last thing that the person has done, and of the last press of a button.
    pub(super) serial: u32,
    pub(super) press: u32,
}

impl Transfer {
    pub(super) fn new(
        globals: &GlobalList,
        seat: Option<&wl_seat::WlSeat>,
        handle: &QueueHandle<Desktop>,
    ) -> Self {
        // Version 3 knows what happens to the files.
        let manager: Option<WlDataDeviceManager> = globals.bind(handle, 3..=3, ()).ok();
        let device =
            manager.as_ref().zip(seat).map(|(manager, seat)| manager.get_data_device(seat, handle, ()));
        Self { manager, device, ..Self::default() }
    }

    pub(super) fn can_drag(&self) -> bool {
        self.device.is_some()
    }
}

impl Desktop {
    /// Does what the shell wants from the clipboard and from the hand.
    pub(super) fn follow_errands(&mut self, handle: &QueueHandle<Self>) {
        for errand in std::mem::take(&mut self.shell.desk.errands) {
            match errand {
                Errand::Drag => self.begin_drag(handle),
                Errand::Offer(clip) => self.offer(Own::Files(clip), handle),
                Errand::Paste(folder) => self.paste(folder),
                Errand::Forget => self.clear_clipboard(),
            }
        }
    }

    // ---- The clipboard

    pub(super) fn offer(&mut self, new: Own, handle: &QueueHandle<Self>) {
        let own = &mut self.transfer;
        let (Some(manager), Some(device)) = (&own.manager, &own.device) else { return };
        let source = manager.create_data_source(handle, ());
        let is_text = matches!(new, Own::Text(_));
        let kinds: &[&str] = if is_text { &TEXTS } else { &[COPIED, LIST, CUT, PLAIN[0], PLAIN[1]] };
        kinds.iter().for_each(|kind| source.offer(kind.to_string()));
        device.set_selection(Some(&source), own.serial);
        let old = own.own.replace((source, new));
        if let Some((old, before)) = old {
            old.destroy();
            if is_text && matches!(before, Own::Files(_)) {
                self.forget_files();
            }
        }
    }

    /// Icons that were cut look like the others again.
    fn forget_files(&mut self) {
        self.shell.forget_clip();
        self.redraw(|view| view == View::Icons);
    }

    /// Asks for text for what is open. It comes later, see `hear_pasted`.
    pub(super) fn paste_text(&mut self) {
        let (Some(offer), Some(view)) = (self.transfer.clipboard.clone(), self.typed_view()) else { return };
        let Some(kind) = offer.data::<Kinds>().and_then(|kinds| kinds.first_of(&TEXTS)) else { return };
        self.receive(&offer, kind, move |shell, text| {
            let text = String::from_utf8_lossy(&text).chars().take(MOST_LETTERS).collect();
            shell.pasted = Some((view, text));
        });
    }

    /// The view that gets what is typed.
    fn typed_view(&self) -> Option<View> {
        if self.shell.popups.has_keys {
            return Some(View::Popups);
        }
        self.shell.open.or_else(|| self.typed_thing().map(|spot| spot.view))
    }

    pub(super) fn hear_pasted(&mut self) {
        // Whatever has opened since then did not ask for it.
        if let Some((view, text)) = self.shell.pasted.take()
            && self.typed_view() == Some(view)
        {
            self.tell_open(Event::Paste(text));
        }
    }

    /// What was cut is somewhere else now, also if another program had cut it.
    fn clear_clipboard(&mut self) {
        let own = &mut self.transfer;
        if let Some(device) = &own.device {
            device.set_selection(None, own.serial);
        }
        if let Some((old, _)) = own.own.take() {
            old.destroy();
        }
        self.shell.desk.can_paste = false;
    }

    fn paste(&mut self, folder: Option<PathBuf>) {
        let Some(offer) = self.transfer.clipboard.clone() else { return };
        let Some(kind) = offer.data::<Kinds>().and_then(Kinds::of_files) else { return };
        self.receive(&offer, kind, move |desktop, text| {
            let list = List::read(&text);
            desktop.take_clip(Clip { paths: list.files, is_cut: list.is_cut }, folder);
        });
    }

    /// Asks a program for what it offers, and waits for that in a thread.
    fn receive(
        &self,
        offer: &WlDataOffer,
        kind: &str,
        tell: impl FnOnce(&mut Shell, Vec<u8>) + Send + 'static,
    ) {
        let Ok((ours, theirs)) = std::io::pipe() else { return };
        offer.receive(kind.to_string(), theirs.as_fd());
        drop(theirs);
        let teller = self.shell.worker.teller();
        std::thread::spawn(move || {
            let text = read_all(ours.into()).unwrap_or_else(|error| {
                eprintln!("a program does not say what it offers: {error}");
                Vec::new()
            });
            teller.tell(move |shell| tell(shell, text));
        });
    }

    // ---- From here to others

    fn begin_drag(&mut self, handle: &QueueHandle<Self>) {
        let (keys, files) = self.shell.keys_to_carry();
        let Some(pane) = self.panes.iter_mut().find(|pane| pane.spot.view == View::Icons) else { return };
        let (Some(manager), Some(device)) = (&self.transfer.manager, &self.transfer.device) else { return };
        if files.is_empty() {
            return;
        }
        let source = manager.create_data_source(handle, ());
        [LIST, COPIED].into_iter().chain(PLAIN).for_each(|kind| source.offer(kind.to_string()));
        source.set_actions(DndAction::Copy | DndAction::Move);
        let picture = self.compositor.create_surface(handle, ());
        device.start_drag(Some(&source), &pane.surface, Some(&picture), self.transfer.press);
        // The compositor has the button from now on, and the view never hears that it was let go.
        pane.events.extend([Event::Focus(false), Event::PointerLeft, Event::Focus(true)]);
        if let Some((width, height, pixels)) = self.shell.picture_to_carry(&files, pane.scale as u32) {
            let scale = pane.scale;
            let (width, height) = (width as i32, height as i32);
            picture.set_buffer_scale(scale);
            let middle = (-width / scale / 2, -height / scale / 2);
            if let Some(buffer) = self.buffer(&pixels, (width, height), wl_shm::Format::Argb8888, handle) {
                if picture.version() >= 5 {
                    picture.attach(Some(&buffer), 0, 0);
                    picture.offset(middle.0, middle.1);
                } else {
                    picture.attach(Some(&buffer), middle.0, middle.1);
                }
                picture.damage_buffer(0, 0, width, height);
            }
            picture.commit();
        }
        self.forget_drag();
        self.transfer.drag = Some(Drag { source, picture: Some(picture), keys, files });
    }

    /// Memory with a picture that the compositor can read.
    pub(super) fn buffer(
        &self,
        pixels: &[u8],
        (width, height): (i32, i32),
        format: wl_shm::Format,
        handle: &QueueHandle<Self>,
    ) -> Option<wl_buffer::WlBuffer> {
        let file = std::fs::File::from(memfd_create("plumora-picture", MemfdFlags::CLOEXEC).ok()?);
        file.write_all_at(pixels, 0).ok()?;
        let pool = self.memory.create_pool(file.as_fd(), width * height * 4, handle, ());
        let buffer = pool.create_buffer(0, width, height, width * 4, format, handle, ());
        pool.destroy();
        Some(buffer)
    }

    fn end_drag(&mut self) {
        self.forget_drag();
        self.carry(None);
    }

    fn forget_drag(&mut self) {
        if let Some(drag) = self.transfer.drag.take() {
            drag.source.destroy();
            _ = drag.picture.map(|picture| picture.destroy());
        }
    }

    // ---- From others to here

    /// Where something is that is dragged over a surface, as long as the icons are there.
    fn place_on_icons(&self, surface: &wl_surface::WlSurface, at: Vec2) -> Option<Vec2> {
        let (spot, at) = self.on_icons(surface.data::<Spot>().copied(), at / self.shell.zoom);
        spot.filter(|spot| spot.view == View::Icons).map(|_| self.shell.in_room(at, self.icons_width()))
    }

    fn carry(&mut self, over: Option<Over>) {
        self.shell.carry(over);
        self.redraw(|view| view == View::Icons);
    }

    fn guest_came(&mut self, offer: WlDataOffer, serial: u32, at: Vec2) {
        self.transfer.turn += 1;
        let turn = self.transfer.turn;
        let kind = offer.data::<Kinds>().and_then(Kinds::of_files);
        let own = self.transfer.drag.as_ref().map(|drag| (drag.keys.clone(), drag.files.clone()));
        let (has_answer, (keys, files)) = (own.is_some(), own.unwrap_or_default());
        let guest = Guest {
            offer: offer.clone(),
            way: None,
            preferred: None,
            has_answer,
            is_dropped: false,
            addresses: Vec::new(),
        };
        // One that was let go can still wait for an answer that is not wanted any more.
        let before = self.transfer.guest.replace(guest).map(|before| before.offer);
        if let Some(before) = before.filter(|before| *before != offer) {
            before.destroy();
        }
        let Some(kind) = kind else { return offer.accept(serial, None) };
        offer.accept(serial, Some(kind.to_string()));
        self.carry(Some(Over { at, files, keys }));
        self.tell_way();
        if !has_answer {
            self.receive(&offer, kind, move |shell, text| shell.desk.answer = Some((turn, text)));
        }
    }

    /// The program that is dragged from has said what it is.
    pub(super) fn hear_guest(&mut self) {
        if std::mem::take(&mut self.shell.desk.has_new_way) {
            self.tell_way();
        }
        let Some((turn, text)) = self.shell.desk.answer.take() else { return };
        let Some(guest) = self.transfer.guest.as_mut().filter(|_| self.transfer.turn == turn) else { return };
        let list = List::read(&text);
        guest.has_answer = true;
        guest.addresses = list.addresses;
        if let Some(over) = &mut self.shell.desk.over {
            over.files = list.files;
        }
        self.tell_way();
        if self.transfer.guest.as_ref().is_some_and(|guest| guest.is_dropped) {
            self.take_guest();
        }
    }

    fn guest_moved(&mut self, at: Option<Vec2>) {
        if self.shell.carry_to(at) {
            self.redraw(|view| view == View::Icons);
            self.tell_way();
        }
    }

    /// Tells the compositor what fits best where the files are now. The keys of the person come before that.
    fn tell_way(&mut self) {
        let way = self.shell.way_of_drop();
        let Some(guest) = self.transfer.guest.as_mut().filter(|guest| guest.preferred != Some(way)) else {
            return;
        };
        guest.preferred = Some(way);
        let action = if way == Way::Copy { DndAction::Copy } else { DndAction::Move };
        guest.offer.set_actions(DndAction::Copy | DndAction::Move, action);
    }

    fn guest_left(&mut self) {
        if self.transfer.guest.as_ref().is_some_and(|guest| guest.is_dropped) {
            return;
        }
        if let Some(guest) = self.transfer.guest.take() {
            guest.offer.destroy();
        }
        self.carry(None);
    }

    fn take_guest(&mut self) {
        let Some(guest) = &mut self.transfer.guest else { return };
        guest.is_dropped = true;
        if !guest.has_answer {
            return;
        }
        let Some(guest) = self.transfer.guest.take() else { return };
        let way = guest.way;
        let files = self.shell.desk.over.as_ref().is_some_and(|over| !over.files.is_empty());
        // It ends well only if it was taken. After an answer that never came nothing was.
        if way.is_some() && (files || !guest.addresses.is_empty()) {
            guest.offer.finish();
        }
        guest.offer.destroy();
        let at = self.shell.desk.over.as_ref().map(|over| over.at);
        if way.is_none() {
            return self.carry(None);
        }
        self.shell.drop_carried(way);
        if let Some(at) = at.filter(|_| !guest.addresses.is_empty()) {
            self.shell.take_addresses(guest.addresses, at);
        }
        self.carry(None);
    }
}

/// What a program has said about files.
#[derive(Debug, Default, PartialEq)]
struct List {
    files: Vec<PathBuf>,
    /// Those in the web.
    addresses: Vec<String>,
    is_cut: bool,
}

impl List {
    fn read(text: &[u8]) -> Self {
        let text = String::from_utf8_lossy(text);
        let mut list = Self::default();
        for line in text.split(['\n', '\r', '\0']).map(str::trim).filter(|line| !line.is_empty()) {
            match path_of(line) {
                // Without a `/` at its end: with it a link would be the folder to which it leads.
                Some(path) if path.is_absolute() => list.files.push(path.components().collect()),
                _ if line == "cut" => list.is_cut = true,
                _ if line.starts_with("https://") || line.starts_with("http://") => {
                    list.addresses.push(line.to_string());
                }
                _ => {}
            }
        }
        list
    }
}

/// Files in the way that another program wants to read them.
fn write_list(files: &[PathBuf], is_cut: bool, kind: &str) -> Vec<u8> {
    use std::os::unix::ffi::OsStrExt;
    let addresses = || files.iter().map(|file| address_of(file));
    match kind {
        COPIED => {
            let first = if is_cut { "cut" } else { "copy" }.to_string();
            std::iter::once(first).chain(addresses()).collect::<Vec<_>>().join("\n").into_bytes()
        }
        LIST => addresses().map(|address| address + "\r\n").collect::<String>().into_bytes(),
        CUT => if is_cut { "1" } else { "0" }.into(),
        _ => files.iter().map(|file| file.as_os_str().as_bytes()).collect::<Vec<_>>().join(&b"\n"[..]),
    }
}

fn wait_for(file: BorrowedFd, what: PollFlags, until: Instant) -> std::io::Result<()> {
    let left = until.saturating_duration_since(Instant::now());
    let time = Timespec { tv_sec: left.as_secs() as _, tv_nsec: left.subsec_nanos() as _ };
    match poll(&mut [PollFd::from_borrowed_fd(file, what)], Some(&time))? {
        0 => Err(std::io::ErrorKind::TimedOut.into()),
        _ => Ok(()),
    }
}

fn read_all(file: OwnedFd) -> std::io::Result<Vec<u8>> {
    let (mut file, until) = (std::fs::File::from(file), Instant::now() + PATIENCE);
    let (mut all, mut part) = (Vec::new(), [0; 1 << 14]);
    loop {
        wait_for(file.as_fd(), PollFlags::IN, until)?;
        match file.read(&mut part)? {
            0 => return Ok(all),
            _ if all.len() > MOST => return Err(std::io::ErrorKind::FileTooLarge.into()),
            length => all.extend(&part[..length]),
        }
    }
}

/// In a thread: a program can be slow to read, or never do it.
fn send(file: OwnedFd, text: Vec<u8>) {
    std::thread::spawn(move || {
        let (mut file, until) = (std::fs::File::from(file), Instant::now() + PATIENCE);
        // A part that finds no room must not wait longer than the rest.
        _ = rustix::fs::fcntl_getfl(&file)
            .and_then(|flags| rustix::fs::fcntl_setfl(&file, flags | rustix::fs::OFlags::NONBLOCK));
        let mut rest = &text[..];
        while !rest.is_empty() && wait_for(file.as_fd(), PollFlags::OUT, until).is_ok() {
            match file.write(rest) {
                Ok(length) => rest = &rest[length..],
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(_) => return,
            }
        }
    });
}

delegate_noop!(Desktop: ignore WlDataDeviceManager);

impl Dispatch<WlDataDevice, ()> for Desktop {
    fn event(
        desktop: &mut Self,
        _: &WlDataDevice,
        event: wl_data_device::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_data_device::Event::Selection { id } => {
                let can_paste = id.as_ref().and_then(|offer| offer.data::<Kinds>()?.of_files()).is_some();
                if let Some(old) = std::mem::replace(&mut desktop.transfer.clipboard, id) {
                    old.destroy();
                }
                if desktop.shell.desk.can_paste != can_paste {
                    desktop.shell.desk.can_paste = can_paste;
                    desktop.redraw(|view| view == View::Choices);
                }
            }
            wl_data_device::Event::Enter { serial, surface, x, y, id: Some(offer) } => {
                let at = vec2(x as f32, y as f32);
                match desktop.place_on_icons(&surface, at) {
                    Some(at) => desktop.guest_came(offer, serial, at),
                    None => {
                        offer.accept(serial, None);
                        offer.destroy();
                    }
                }
                desktop.transfer.surface = Some(surface);
            }
            wl_data_device::Event::Motion { x, y, .. } => {
                let surface = desktop.transfer.surface.clone();
                let at =
                    surface.and_then(|surface| desktop.place_on_icons(&surface, vec2(x as f32, y as f32)));
                if desktop.transfer.guest.is_some() {
                    desktop.guest_moved(at);
                }
            }
            wl_data_device::Event::Leave => desktop.guest_left(),
            wl_data_device::Event::Drop => desktop.take_guest(),
            _ => {}
        }
    }

    event_created_child!(Desktop, WlDataDevice, [
        wl_data_device::EVT_DATA_OFFER_OPCODE => (WlDataOffer, Kinds::default()),
    ]);
}

impl Dispatch<WlDataOffer, Kinds> for Desktop {
    fn event(
        desktop: &mut Self,
        offer: &WlDataOffer,
        event: wl_data_offer::Event,
        kinds: &Kinds,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_data_offer::Event::Offer { mime_type } => kinds.add(mime_type),
            wl_data_offer::Event::Action { dnd_action: WEnum::Value(action) } => {
                let guest = desktop.transfer.guest.as_mut().filter(|guest| guest.offer == *offer);
                if let Some(guest) = guest {
                    guest.way = match action {
                        DndAction::Copy => Some(Way::Copy),
                        DndAction::Move => Some(Way::Move),
                        _ => None,
                    };
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<WlDataSource, ()> for Desktop {
    fn event(
        desktop: &mut Self,
        source: &WlDataSource,
        event: wl_data_source::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let is_dragged = desktop.transfer.drag.as_ref().is_some_and(|drag| drag.source == *source);
        match event {
            wl_data_source::Event::Send { mime_type, fd } => {
                let text = match (&desktop.transfer.drag, &desktop.transfer.own) {
                    (Some(drag), _) if is_dragged => write_list(&drag.files, false, &mime_type),
                    (_, Some((own, Own::Files(clip)))) if own == source => {
                        write_list(&clip.paths, clip.is_cut, &mime_type)
                    }
                    (_, Some((own, Own::Text(text)))) if own == source => text.clone().into_bytes(),
                    _ => return,
                };
                send(fd, text);
            }
            wl_data_source::Event::Cancelled if is_dragged => desktop.end_drag(),
            wl_data_source::Event::DndFinished => desktop.end_drag(),
            // Something else was copied.
            wl_data_source::Event::Cancelled => {
                let own = desktop.transfer.own.take_if(|(own, _)| own == source);
                if own.is_some_and(|(_, own)| matches!(own, Own::Files(_))) {
                    desktop.forget_files();
                }
                source.destroy();
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_go_to_other_programs_and_come_back() {
        let files = [PathBuf::from("/home/a/b c.txt"), PathBuf::from("/home/a/ก\n%.txt")];
        for (kind, is_cut) in [(COPIED, false), (COPIED, true), (LIST, false)] {
            let list = List::read(&write_list(&files, is_cut, kind));
            assert_eq!((list.files, list.is_cut), (files.to_vec(), is_cut), "{kind}");
        }
        let text = String::from_utf8(write_list(&files[..1], true, COPIED)).unwrap();
        assert_eq!(text, "cut\nfile:///home/a/b%20c.txt");
        assert_eq!(write_list(&files[..1], false, LIST), b"file:///home/a/b%20c.txt\r\n");
        assert_eq!(write_list(&files[..1], true, CUT), b"1");
        assert_eq!(write_list(&files[..1], true, PLAIN[0]), b"/home/a/b c.txt");
    }

    #[test]
    fn what_a_program_says_is_not_trusted() {
        let list = List::read(
            b"# a note\r\nfile:///a\r\nhttps://undora.org/x\r\nfile://b\r\njavascript:1\r\n\xff\0",
        );
        assert_eq!(list.files, [PathBuf::from("/a")]);
        assert_eq!(list.addresses, ["https://undora.org/x"]);
        assert!(!list.is_cut);
        assert_eq!(List::read(b""), List::default());
    }

    #[test]
    fn a_link_with_a_line_behind_it_is_still_a_link() {
        // With a `/` at its end the system would take the folder to which it leads.
        for text in ["file:///home/a/link/", "file:///home/a/link//", "file:///home/a/link/."] {
            assert_eq!(List::read(text.as_bytes()).files[0].as_os_str(), "/home/a/link", "{text}");
        }
        assert_eq!(List::read(b"file:///").files[0].as_os_str(), "/");
    }

    #[test]
    fn nobody_waits_for_ever() {
        let (ours, theirs) = std::io::pipe().unwrap();
        send(theirs.into(), vec![7; 1 << 20]);
        assert_eq!(read_all(ours.into()).unwrap().len(), 1 << 20);
        let (ours, theirs) = std::io::pipe().unwrap();
        let soon = Instant::now() + Duration::from_millis(20);
        assert!(wait_for(ours.as_fd(), PollFlags::IN, soon).is_err());
        drop(theirs);
    }
}
