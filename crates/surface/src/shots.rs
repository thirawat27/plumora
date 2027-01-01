//! Pictures of whole screens, all from the same moment, with every pixel that they have. Only the programs of the desktop
//! are allowed to have them.

use std::time::{Duration, Instant};

use wayland_client::globals::GlobalList;
use wayland_client::protocol::wl_buffer::WlBuffer;
use wayland_client::protocol::wl_output::{Transform, WlOutput};
use wayland_client::protocol::wl_shm::{Format, WlShm};
use wayland_client::protocol::wl_shm_pool::WlShmPool;
use wayland_client::{Connection, Dispatch, QueueHandle, WEnum, delegate_noop};
use wayland_protocols::ext::image_capture_source::v1::client::ext_image_capture_source_v1::ExtImageCaptureSourceV1 as Source;
use wayland_protocols::ext::image_capture_source::v1::client::ext_output_image_capture_source_manager_v1::ExtOutputImageCaptureSourceManagerV1 as Outputs;
use wayland_protocols::ext::image_copy_capture::v1::client::ext_image_copy_capture_frame_v1::{
    self as frame, ExtImageCopyCaptureFrameV1 as Frame,
};
use wayland_protocols::ext::image_copy_capture::v1::client::ext_image_copy_capture_manager_v1::{
    ExtImageCopyCaptureManagerV1 as Copies, Options,
};
use wayland_protocols::ext::image_copy_capture::v1::client::ext_image_copy_capture_session_v1::{
    self as session, ExtImageCopyCaptureSessionV1 as Session,
};

use crate::captures::{Memory, Order, WindowPicture};
use crate::error::Error;
use crate::screens::ScreenId;
use crate::waiting::wait;

/// A screen that is off gives none.
pub(crate) const PATIENCE: Duration = Duration::from_secs(4);

/// How a screen looks now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScreenPicture {
    pub screen: ScreenId,
    pub picture: WindowPicture,
}

#[derive(Default)]
struct Shots {
    shm: Option<WlShm>,
    all: Vec<Shot>,
    /// One for each that is ready or never will be.
    events: Vec<()>,
}

struct Shot {
    session: Session,
    size: (u32, u32),
    format: Option<Format>,
    memory: Option<Memory>,
    frame: Option<Frame>,
    turn: Transform,
    end: End,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum End {
    Waits,
    Ready,
    Failed,
}

impl Drop for Shot {
    fn drop(&mut self) {
        self.frame.iter().for_each(Frame::destroy);
        self.session.destroy();
    }
}

/// Smaller ones come where not more than `shown` is needed. The screens have to be known. It goes past everything else that the window manager tells meanwhile.
pub(crate) fn shoot(
    connection: &Connection,
    list: &GlobalList,
    outputs: &[(ScreenId, &WlOutput)],
    with_pointer: bool,
    (shown, patience): ((u32, u32), Duration),
) -> Result<Vec<ScreenPicture>, Error> {
    let mut queue = connection.new_event_queue::<Shots>();
    let handle = queue.handle();
    let unable = |error: wayland_client::globals::BindError| Error::Unable(format!("no pictures of screens: {error}"));
    let sources: Outputs = list.bind(&handle, 1..=1, ()).map_err(unable)?;
    let copies: Copies = list.bind(&handle, 1..=1, ()).map_err(unable)?;
    let mut shots = Shots { shm: Some(list.bind(&handle, 1..=1, ()).map_err(unable)?), ..Shots::default() };
    let options = if with_pointer { Options::PaintCursors } else { Options::empty() };
    for (at, (_, output)) in outputs.iter().enumerate() {
        let source = sources.create_source(output, &handle, ());
        let session = copies.create_session(&source, options, &handle, at);
        source.destroy();
        let (size, format, memory, frame) = ((0, 0), None, None, None);
        shots.all.push(Shot { session, size, format, memory, frame, turn: Transform::Normal, end: End::Waits });
    }
    let until = Instant::now() + patience;
    while shots.all.iter().any(|shot| shot.end == End::Waits) && Instant::now() < until {
        wait(connection, &mut queue, &mut shots, |shots| &mut shots.events, Some(until), &[])?;
    }
    let pictures = shots.all.iter().zip(outputs).filter(|(shot, _)| shot.end == End::Ready);
    let pictures = pictures.filter_map(|(shot, (screen, _))| {
        let picture = shot.memory.as_ref()?.read(shown).ok()?;
        Some(ScreenPicture { screen: *screen, picture: upright(picture, shot.turn) })
    });
    let pictures: Vec<_> = pictures.collect();
    drop(shots);
    sources.destroy();
    copies.destroy();
    connection.flush()?;
    if pictures.is_empty() {
        return Err(Error::Unable("the screens give no picture, such as while they are off".into()));
    }
    Ok(pictures)
}

/// The size as people see it.
pub(crate) fn seen(size: (u32, u32), turn: Transform) -> (u32, u32) {
    match turn {
        Transform::_90 | Transform::_270 | Transform::Flipped90 | Transform::Flipped270 => (size.1, size.0),
        _ => size,
    }
}

/// Where the pixel is that is to be seen here, in a picture of this size.
pub(crate) fn from((wide, high): (usize, usize), turn: Transform, (x, y): (usize, usize)) -> (usize, usize) {
    match turn {
        Transform::_90 => (wide - 1 - y, x),
        Transform::_180 => (wide - 1 - x, high - 1 - y),
        Transform::_270 => (y, high - 1 - x),
        Transform::Flipped => (wide - 1 - x, y),
        Transform::Flipped90 => (y, x),
        Transform::Flipped180 => (x, high - 1 - y),
        Transform::Flipped270 => (wide - 1 - y, high - 1 - x),
        _ => (x, y),
    }
}

/// A screen that somebody has turned gives its picture as its own rows lie.
fn upright(picture: WindowPicture, turn: Transform) -> WindowPicture {
    let (wide, high) = (picture.size.0 as usize, picture.size.1 as usize);
    let lies = matches!(turn, Transform::_90 | Transform::_270 | Transform::Flipped90 | Transform::Flipped270);
    let size = if lies { (high, wide) } else { (wide, high) };
    if from((wide, high), turn, (0, 0)) == (0, 0) && !lies {
        return picture;
    }
    let (old, _) = picture.pixels.as_chunks::<4>();
    let mut pixels = Vec::with_capacity(picture.pixels.len());
    for y in 0..size.1 {
        for x in 0..size.0 {
            let (x, y) = from((wide, high), turn, (x, y));
            pixels.extend(old[y * wide + x]);
        }
    }
    let size = (size.0 as u32, size.1 as u32);
    WindowPicture { size, whole: size, pixels }
}

impl Dispatch<Session, usize> for Shots {
    fn event(
        shots: &mut Self,
        _: &Session,
        event: session::Event,
        at: &usize,
        _: &Connection,
        handle: &QueueHandle<Self>,
    ) {
        let Some(shot) = shots.all.get_mut(*at) else { return };
        match event {
            session::Event::BufferSize { width, height } => (shot.size, shot.format) = ((width, height), None),
            session::Event::ShmFormat { format: WEnum::Value(format) }
                if shot.format.is_none() && Order::of(format).is_some() =>
            {
                shot.format = Some(format);
            }
            session::Event::Done if shot.end == End::Waits => {
                shot.frame.take().iter().for_each(Frame::destroy);
                let wanted = shots.shm.as_ref().zip(shot.format);
                shot.memory = wanted.and_then(|(shm, format)| Memory::new(shm, shot.size, format, handle));
                match &shot.memory {
                    Some(memory) => shot.frame = Some(memory.take(&shot.session, *at, handle)),
                    None => shot.end = End::Failed,
                }
            }
            session::Event::Stopped if shot.end == End::Waits => shot.end = End::Failed,
            _ => return,
        }
        if shot.end == End::Failed {
            shots.events.push(());
        }
    }
}

impl Dispatch<Frame, usize> for Shots {
    fn event(shots: &mut Self, frame: &Frame, event: frame::Event, at: &usize, _: &Connection, _: &QueueHandle<Self>) {
        let Some(shot) = shots.all.get_mut(*at).filter(|shot| shot.frame.as_ref() == Some(frame)) else { return };
        match event {
            frame::Event::Transform { transform: WEnum::Value(turn) } => shot.turn = turn,
            frame::Event::Ready => shot.end = End::Ready,
            // With another size than before the session tells it, and it begins anew.
            frame::Event::Failed { reason: WEnum::Value(frame::FailureReason::BufferConstraints) } => {}
            frame::Event::Failed { .. } => shot.end = End::Failed,
            _ => {}
        }
        if shot.end != End::Waits {
            shots.events.push(());
        }
    }
}

delegate_noop!(Shots: Outputs);
delegate_noop!(Shots: Source);
delegate_noop!(Shots: Copies);
delegate_noop!(Shots: ignore WlShm);
delegate_noop!(Shots: WlShmPool);
delegate_noop!(Shots: ignore WlBuffer);

#[cfg(test)]
mod tests {
    use wayland_client::protocol::wl_output::Transform;

    use super::upright;
    use crate::captures::WindowPicture;

    /// A letter for each pixel, and a line for each row.
    fn turned(rows: &str, turn: Transform) -> String {
        let lines: Vec<&str> = rows.split(' ').collect();
        let pixels = lines.concat().bytes().flat_map(|letter| [letter, 0, 0, 255]).collect();
        let size = (lines[0].len() as u32, lines.len() as u32);
        let WindowPicture { size, pixels, .. } = upright(WindowPicture { size, whole: size, pixels }, turn);
        let letters: Vec<u8> = pixels.chunks(4).map(|pixel| pixel[0]).collect();
        let rows = letters.chunks(size.0 as usize).map(|row| String::from_utf8(row.to_vec()).unwrap());
        rows.collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn a_picture_of_a_turned_screen_is_upright() {
        for (turn, seen) in [
            (Transform::Normal, "abc def"),
            (Transform::_180, "fed cba"),
            (Transform::Flipped, "cba fed"),
            (Transform::Flipped180, "def abc"),
            (Transform::_90, "cf be ad"),
            (Transform::_270, "da eb fc"),
            (Transform::Flipped90, "ad be cf"),
            (Transform::Flipped270, "fc eb da"),
        ] {
            assert_eq!(turned("abc def", turn), seen, "{turn:?}");
        }
    }
}
