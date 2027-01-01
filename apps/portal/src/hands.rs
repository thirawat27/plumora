//! What somebody does from far away through libei: the program gets one end of a socket, and sends everything over it
//! instead of over the bus.

use std::io::{self, Write};
use std::net::Shutdown;
use std::os::fd::{AsFd, OwnedFd};
use std::os::unix::net::UnixStream;
use std::sync::Arc;
use std::thread;

use plumora_base::complain;
use plumora_link::{Began, CastAsked, CastDoes, Stream};
use reis::PendingRequestResult as Read;
use reis::eis::button::ButtonState;
use reis::eis::device::DeviceType;
use reis::eis::keyboard::{KeyState, KeymapType};
use reis::eis::{self, Context};
use reis::enumflags2::BitFlags;
use reis::handshake::EisHandshaker;
use reis::request::{Connection, Device, DeviceCapability as Can, EisRequest, EisRequestConverter, Seat};
use rustix::event::{PollFd, PollFlags, poll};
use rustix::fs::{MemfdFlags, SealFlags, fcntl_add_seals, memfd_create};

/// The steps of a wheel are counted in parts, as some wheels have smaller ones.
const STEP: i32 = 120;

/// Ends when it is dropped, and the program hears that.
pub struct Hands(UnixStream);

impl Drop for Hands {
    fn drop(&mut self) {
        // The program has gone already if this does not work.
        let _ = self.0.shutdown(Shutdown::Both);
    }
}

impl Hands {
    /// The second one is for the program.
    pub fn new(asked: Arc<CastAsked>, began: Began) -> io::Result<(Self, OwnedFd)> {
        let (own, other) = UnixStream::pair()?;
        let (context, held) = (Context::new(own.try_clone()?)?, Self(own));
        thread::spawn(move || {
            if let Err(why) = listen(&context, &asked, &began) {
                complain!("plumora-portal: a program uses the computer in a wrong way: {why}");
            }
        });
        Ok((held, other.into()))
    }
}

/// Until one of both sides ends it.
fn listen(context: &Context, asked: &CastAsked, began: &Began) -> Result<(), String> {
    let mut shakes = Some(EisHandshaker::new(context, 1));
    let mut talks: Option<(EisRequestConverter, Used)> = None;
    loop {
        // Only what is read wakes it. Nothing has to be looked at otherwise.
        match poll(&mut [PollFd::new(context, PollFlags::IN)], None) {
            Ok(_) | Err(rustix::io::Errno::INTR) => {}
            Err(error) => return Err(error.to_string()),
        }
        if context.read().is_err() {
            return Ok(());
        }
        while let Some(read) = context.pending_request() {
            let request = match read {
                Read::Request(request) => request,
                Read::ParseError(error) => return Err(error.to_string()),
                // It did not know yet that this has gone.
                Read::InvalidObject(_) => continue,
            };
            if let Some((talk, used)) = &mut talks {
                talk.handle_request(request).map_err(|error| error.to_string())?;
                while let Some(request) = talk.next_request() {
                    if matches!(request, EisRequest::Disconnect) || !used.hear(talk.handle(), &request, asked) {
                        return Ok(());
                    }
                }
            } else if let Some(shake) = &mut shakes
                && let Some(done) = shake.handle_request(request).map_err(|error| error.to_string())?
            {
                let talk = EisRequestConverter::new(context, done, 1);
                let used = Used::new(talk.handle(), began);
                (shakes, talks) = (None, Some((talk, used)));
            }
        }
        // It has gone if this does not work, which the next turn sees.
        let _ = context.flush();
    }
}

/// A screen, and where it lies among those that the program may use.
struct Ground {
    stream: u32,
    place: (u32, u32),
    size: (u32, u32),
}

/// None of them lies to the left of the first or above it: the numbers have no sign.
fn grounds(streams: &[Stream]) -> Vec<Ground> {
    let places = || streams.iter().filter_map(|stream| stream.place);
    let left = places().map(|(x, _)| x).min().unwrap_or(0);
    let top = places().map(|(_, y)| y).min().unwrap_or(0);
    let ground = |stream: &Stream| {
        let (x, y) = stream.place?;
        Some(Ground { stream: stream.number, place: (x.abs_diff(left), y.abs_diff(top)), size: stream.size })
    };
    streams.iter().filter_map(ground).collect()
}

/// Nothing if no screen is there.
fn point(grounds: &[Ground], (x, y): (f32, f32)) -> Option<CastDoes> {
    let within = |at: f32, from: u32, long: u32| {
        let at = f64::from(at) - f64::from(from);
        (0.0..f64::from(long)).contains(&at).then_some(at)
    };
    grounds.iter().find_map(|ground| {
        let x = within(x, ground.place.0, ground.size.0)?;
        Some(CastDoes::MoveTo { stream: ground.stream, x, y: within(y, ground.place.1, ground.size.1)? })
    })
}

/// What the program uses.
struct Used {
    _seat: Seat,
    grounds: Vec<Ground>,
    keys: String,
    /// The pointer that moves from where it is, the one that goes to a place, and the keyboard.
    devices: [Option<Device>; 3],
    /// Less than a step of the wheel, across and down.
    rest: [i32; 2],
}

impl Used {
    fn new(talk: &Connection, began: &Began) -> Self {
        let mut can = BitFlags::empty();
        if began.uses.pointer {
            can |= Can::Pointer | Can::Scroll | Can::Button;
        }
        let grounds = if began.uses.pointer { grounds(&began.streams) } else { Vec::new() };
        if !grounds.is_empty() {
            can |= Can::PointerAbsolute;
        }
        if began.uses.keys {
            can |= Can::Keyboard;
        }
        let seat = talk.add_seat(Some("plumora"), can);
        Self { _seat: seat, grounds, keys: began.keys.clone(), devices: [None, None, None], rest: [0; 2] }
    }

    /// Says whether it goes on.
    fn hear(&mut self, talk: &Connection, request: &EisRequest, asked: &CastAsked) -> bool {
        let does = match request {
            EisRequest::Bind(bind) => {
                let wants = bind.capabilities;
                let kinds = [(0, Can::Pointer), (1, Can::PointerAbsolute), (2, Can::Keyboard)];
                for (place, can) in kinds {
                    if wants.contains(can) && self.devices[place].is_none() {
                        self.devices[place] = Some(self.give(&bind.seat, can));
                    } else if !wants.contains(can)
                        && let Some(device) = self.devices[place].take()
                    {
                        device.remove();
                    }
                }
                let _ = talk.flush();
                return true;
            }
            EisRequest::DeviceClosed(closed) => {
                for device in &mut self.devices {
                    device.take_if(|device| *device == closed.device).iter().for_each(Device::remove);
                }
                return true;
            }
            EisRequest::PointerMotion(to) => vec![CastDoes::Move(to.dx.into(), to.dy.into())],
            EisRequest::PointerMotionAbsolute(to) => {
                point(&self.grounds, (to.dx_absolute, to.dy_absolute)).into_iter().collect()
            }
            EisRequest::Button(it) => {
                vec![CastDoes::Button { button: it.button, is_down: it.state == ButtonState::Press }]
            }
            EisRequest::ScrollDelta(by) => {
                vec![CastDoes::Scroll { x: by.dx.into(), y: by.dy.into(), is_over: false }]
            }
            EisRequest::ScrollStop(_) | EisRequest::ScrollCancel(_) => {
                vec![CastDoes::Scroll { x: 0.0, y: 0.0, is_over: true }]
            }
            EisRequest::ScrollDiscrete(by) => self.turn([by.discrete_dx, by.discrete_dy]),
            EisRequest::KeyboardKey(it) => {
                vec![CastDoes::Key { key: it.key, is_down: it.state == KeyState::Press }]
            }
            _ => Vec::new(),
        };
        // When nobody hears it any more it is over.
        does.iter().all(|does| asked.does(does).is_ok())
    }

    fn turn(&mut self, by: [i32; 2]) -> Vec<CastDoes> {
        let mut all = Vec::new();
        for ((rest, by), is_across) in self.rest.iter_mut().zip(by).zip([true, false]) {
            *rest = rest.saturating_add(by);
            let steps = *rest / STEP;
            *rest %= STEP;
            if steps != 0 {
                all.push(CastDoes::Turn { is_across, steps });
            }
        }
        all
    }

    fn give(&self, seat: &Seat, can: Can) -> Device {
        let (name, all) = match can {
            Can::Keyboard => ("Plumora keyboard", Can::Keyboard.into()),
            _ => ("Plumora pointer", can | Can::Button | Can::Scroll),
        };
        let device = seat.add_device(Some(name), DeviceType::Virtual, all, |device| {
            if let Some(keyboard) = device.interface::<eis::Keyboard>()
                && let Err(error) = show_keys(&keyboard, &self.keys)
            {
                // Then the program takes those that it knows itself.
                complain!("plumora-portal: a program does not know the keys: {error}");
            }
            if can == Can::PointerAbsolute {
                let can_name = device.device().version() >= 2;
                for ground in &self.grounds {
                    if can_name {
                        device.device().region_mapping_id(&ground.stream.to_string());
                    }
                    let ((x, y), (wide, high)) = (ground.place, ground.size);
                    device.device().region(x, y, wide, high, 1.0);
                }
            }
        });
        device.resumed();
        device
    }
}

fn show_keys(keyboard: &eis::Keyboard, keys: &str) -> io::Result<()> {
    if keys.is_empty() {
        return Ok(());
    }
    let mut file = std::fs::File::from(memfd_create("plumora-keys", MemfdFlags::CLOEXEC | MemfdFlags::ALLOW_SEALING)?);
    file.write_all(keys.as_bytes())?;
    file.write_all(&[0])?;
    fcntl_add_seals(&file, SealFlags::SHRINK | SealFlags::GROW | SealFlags::WRITE | SealFlags::SEAL)?;
    let size = u32::try_from(keys.len() + 1).map_err(io::Error::other)?;
    keyboard.keymap(KeymapType::Xkb, size, file.as_fd());
    Ok(())
}

#[cfg(test)]
#[path = "hands_tests.rs"]
pub mod tests;
