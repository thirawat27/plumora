//! Hands so many pictures in a second to GStreamer, whatever happens on the screen, so that the sound fits to them.

use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use plumora_base::complain;
use plumora_look::surface::CastPicture;
use rustix::pipe::fcntl_setpipe_size;
use rustix::process::{Pid, Signal, kill_process};

use crate::details::Details;
use crate::gear::{Gear, Shape, Sounds};

/// Until there is a picture. A window that is hidden gives none.
const FIRST: Duration = Duration::from_secs(5);
/// Until the file is whole. A long one on a slow disk takes its time.
const LAST: Duration = Duration::from_secs(60);
const PIPE: usize = 1 << 20;
/// So long it may show the same picture while it is too late.
const LONGEST: Duration = Duration::from_millis(100);

/// The last picture, in the size that the video has from its first one on.
#[derive(Default)]
pub struct Frame {
    shape: Option<Shape>,
    pixels: Vec<u8>,
}

impl Frame {
    /// `part` is from the left and the top, and how large.
    pub fn take(&mut self, picture: &CastPicture<'_>, part: Option<[u32; 4]>) {
        let (wide, high) = picture.size;
        let [left, top, part_wide, part_high] = part.unwrap_or([0, 0, wide, high]);
        let (left, top) = (left.min(wide), top.min(high));
        let (part_wide, part_high) = (part_wide.min(wide - left), part_high.min(high - top));
        // The usual formats have one color for two pixels beside and below each other.
        let own = Shape { size: (part_wide & !1, part_high & !1), blue_first: picture.blue_first };
        if own.size.0 == 0 || own.size.1 == 0 {
            return;
        }
        let shape = *self.shape.get_or_insert(own);
        let from = From { all: wide as usize, left: left as usize, top: top as usize, size: own.size };
        lay(picture.pixels, from, &mut self.pixels, shape.size);
        if own.blue_first != shape.blue_first {
            self.pixels.as_chunks_mut::<4>().0.iter_mut().for_each(|pixel| pixel.swap(0, 2));
        }
    }
}

/// A part of a picture whose rows are `all` pixels wide.
struct From {
    all: usize,
    left: usize,
    top: usize,
    size: (u32, u32),
}

/// A window that has another size now is made as large as fits, in the middle of black.
fn lay(pixels: &[u8], from: From, to: &mut Vec<u8>, size: (u32, u32)) {
    let (wide, high) = (size.0 as usize, size.1 as usize);
    let (old_wide, old_high) = (from.size.0 as usize, from.size.1 as usize);
    let row = |y: usize| &pixels[((from.top + y) * from.all + from.left) * 4..][..old_wide * 4];
    if from.size == size {
        to.clear();
        (0..high).for_each(|y| to.extend_from_slice(row(y)));
        return;
    }
    to.clear();
    to.resize(wide * high * 4, 0);
    let (seen_wide, seen_high) = if old_wide * high > old_high * wide {
        (wide, (old_high * wide / old_wide).max(1))
    } else {
        ((old_wide * high / old_high).max(1), high)
    };
    let (left, top) = ((wide - seen_wide) / 2, (high - seen_high) / 2);
    for y in 0..seen_high {
        let old = row(y * old_high / seen_high).as_chunks::<4>().0;
        let new = &mut to[((top + y) * wide + left) * 4..][..seen_wide * 4];
        for (x, pixel) in new.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            *pixel = old[x * old_wide / seen_wide];
        }
    }
}

/// It goes on until it is stopped.
pub struct Film(Arc<AtomicBool>);

impl Film {
    /// `done` hears from another thread when the file is whole, or why there is none.
    pub fn begin(
        frame: Arc<Mutex<Frame>>,
        (gear, details): (Gear, Details),
        sounds: Sounds,
        file: PathBuf,
        done: impl Fn(Result<(), String>) + Send + 'static,
    ) -> Self {
        let stops = Arc::new(AtomicBool::new(false));
        let own = Arc::clone(&stops);
        thread::spawn(move || done(make(&frame, (gear, details, sounds), &file, &own)));
        Self(stops)
    }

    pub fn stop(self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

fn make(
    frame: &Mutex<Frame>,
    (gear, details, sounds): (Gear, Details, Sounds),
    file: &std::path::Path,
    stops: &AtomicBool,
) -> Result<(), String> {
    let shape = first(frame, stops)?;
    let mut command = Command::new("gst-launch-1.0");
    command.args(gear.words(shape, details, sounds, file));
    command.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped());
    let mut child = command.spawn().map_err(|error| format!("gst-launch-1.0: {error}"))?;
    let (input, errors) = (child.stdin.take(), child.stderr.take());
    let errors = errors.map(|errors| {
        thread::spawn(move || {
            let mut text = String::new();
            // More of it would help nobody, and it may not be UTF-8.
            let _ = errors.take(16 << 10).read_to_string(&mut text);
            text
        })
    });
    let fed = input.map_or(Ok(()), |input| feed(input, (frame, details.rate.cast_unsigned() as u32), stops));
    // Then it writes the end of the file. Without this it would wait for more sound.
    let _ = kill_process(Pid::from_child(&child), Signal::INT);
    let ended = end(&mut child);
    let why = errors.and_then(|errors| errors.join().ok()).unwrap_or_default();
    match (fed, ended) {
        (Ok(()), Ok(true)) => Ok(()),
        (fed, ended) => {
            complain!("plumora-cast: GStreamer: {fed:?} {ended:?} {why}");
            let first = why.lines().find(|line| line.contains("ERROR")).unwrap_or("GStreamer has ended");
            Err(first.to_string())
        }
    }
}

fn first(frame: &Mutex<Frame>, stops: &AtomicBool) -> Result<Shape, String> {
    let end = Instant::now() + FIRST;
    while Instant::now() < end && !stops.load(Ordering::Relaxed) {
        if let Some(shape) = frame.lock().unwrap_or_else(PoisonError::into_inner).shape {
            return Ok(shape);
        }
        thread::sleep(Duration::from_millis(5));
    }
    Err("it gives no pictures".into())
}

fn feed(mut input: ChildStdin, (frame, rate): (&Mutex<Frame>, u32), stops: &AtomicBool) -> io::Result<()> {
    // Larger than usual, or each picture would go through it in many small parts. It works with less, too.
    let _ = fcntl_setpipe_size(&input, PIPE);
    let (began, mut count, mut pixels) = (Instant::now(), 0_u32, Vec::new());
    let mut taken = None;
    while !stops.load(Ordering::Relaxed) {
        let due = began + Duration::from_secs(1) * count / rate;
        let now = Instant::now();
        thread::sleep(due.saturating_duration_since(now));
        if takes_new(now.saturating_duration_since(due), taken.map(|taken: Instant| taken.elapsed())) {
            taken = Some(Instant::now());
            pixels.clone_from(&frame.lock().unwrap_or_else(PoisonError::into_inner).pixels);
        }
        input.write_all(&pixels)?;
        count = count.saturating_add(1);
    }
    Ok(())
}

/// One that comes too late takes the picture before it, which costs nearly nothing. But not for long, or the video would
/// stand still until a slow computer has caught up with everything.
fn takes_new(late: Duration, before: Option<Duration>) -> bool {
    late.is_zero() || before.is_none_or(|before| before >= LONGEST + late)
}

fn end(child: &mut Child) -> io::Result<bool> {
    let end = Instant::now() + LAST;
    while Instant::now() < end {
        if let Some(status) = child.try_wait()? {
            return Ok(status.success());
        }
        thread::sleep(Duration::from_millis(20));
    }
    child.kill()?;
    child.wait()?;
    Ok(false)
}

#[cfg(test)]
mod tests {
    use plumora_look::surface::CastPicture;

    use super::{Duration, Frame, LONGEST, takes_new};

    #[test]
    fn a_slow_computer_still_gets_new_pictures() {
        // For two seconds it is so busy that even the same picture again takes longer than it is seen.
        let (each, busy) = (Duration::from_millis(33), Duration::from_secs(2));
        let (mut now, mut taken, mut stood) = (Duration::ZERO, Duration::ZERO, Duration::ZERO);
        for count in 0..200 {
            let due = each * count;
            let late = now.saturating_sub(due);
            now = now.max(due);
            let is_new = takes_new(late, (count > 0).then(|| now - taken));
            if is_new {
                stood = stood.max(now - taken);
                taken = now;
            }
            now += if now < busy { each * if is_new { 15 } else { 11 } / 10 } else { each * 3 / 10 };
        }
        assert!(stood < Duration::from_millis(600), "{stood:?}");
        assert!(now < each * 201, "{now:?}");
        assert!(takes_new(Duration::ZERO, Some(Duration::ZERO)) && !takes_new(each, Some(LONGEST)));
    }

    fn take(frame: &mut Frame, size: (u32, u32), blue_first: bool, part: Option<[u32; 4]>) {
        let pixels: Vec<u8> = (0..size.0 * size.1).flat_map(|at| [at as u8, 100, 200, 255]).collect();
        frame.take(&CastPicture { pixels: &pixels, size, blue_first }, part);
    }

    fn first(frame: &Frame) -> Vec<u8> {
        frame.pixels.as_chunks::<4>().0.iter().map(|pixel| pixel[0]).collect()
    }

    #[test]
    fn a_part_has_the_size_that_it_has_at_first() {
        let mut frame = Frame::default();
        take(&mut frame, (5, 4), true, Some([1, 1, 3, 9]));
        assert_eq!(frame.shape.unwrap().size, (2, 2));
        assert_eq!(first(&frame), [6, 7, 11, 12]);
    }

    #[test]
    fn a_window_that_changes_stays_in_the_middle() {
        let mut frame = Frame::default();
        take(&mut frame, (4, 4), true, None);
        assert_eq!(frame.pixels.len(), 64);
        take(&mut frame, (4, 2), true, None);
        assert_eq!(first(&frame), [0, 0, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 0, 0, 0, 0]);
        // The colors stay what they are.
        take(&mut frame, (4, 4), false, None);
        assert_eq!(frame.pixels[..4], [200, 100, 0, 255]);
    }
}
