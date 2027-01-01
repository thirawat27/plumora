//! What GStreamer can do on this computer, and the words for it.

use std::ffi::OsString;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use plumora_look::settings::{Files, Quality};
use plumora_look::words::to_say;

use crate::details::Details;

/// What makes the pictures small, and what makes the sound small, and the file for both.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gear {
    pub ending: &'static str,
    image: &'static str,
    sound: Option<&'static str>,
    file: &'static str,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sounds {
    /// What it plays.
    pub computer: bool,
    pub microphone: bool,
}

const COMPUTER: &str = "@DEFAULT_MONITOR@";
const MICROPHONE: &str = "@DEFAULT_SOURCE@";
/// Until a device has given the first sound.
const PATIENCE: Duration = Duration::from_secs(2);

impl Sounds {
    /// Only those that are really there. One that is not would end the whole video.
    pub fn that_are_there(self) -> Self {
        let computer = self.computer.then(|| try_out(COMPUTER));
        let microphone = self.microphone.then(|| try_out(MICROPHONE));
        let end = Instant::now() + PATIENCE;
        let gives = |child: Option<Option<Child>>| child.flatten().is_some_and(|child| does_end(child, end));
        Self { computer: gives(computer), microphone: gives(microphone) }
    }
}

fn try_out(device: &str) -> Option<Child> {
    let mut command = Command::new("gst-launch-1.0");
    command.args([
        "-q",
        "pulsesrc",
        "client-name=Plumora",
        "num-buffers=1",
        &format!("device={device}"),
        "!",
        "fakesink",
    ]);
    command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().ok()
}

fn does_end(mut child: Child, end: Instant) -> bool {
    while Instant::now() < end {
        match child.try_wait() {
            Ok(None) => thread::sleep(Duration::from_millis(10)),
            done => return done.is_ok_and(|status| status.is_some_and(|status| status.success())),
        }
    }
    // It has given nothing, and nobody waits for it any more.
    let _ = child.kill();
    let _ = child.wait();
    false
}

/// How the pictures come.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shape {
    pub size: (u32, u32),
    /// The first byte of a pixel is blue, and not red.
    pub blue_first: bool,
}

const MISSING: &str = to_say("This needs GStreamer with its good plugins. Install them, and try again.");

const OTHER: &str = to_say("This computer cannot make files of this kind. Choose another one.");

/// The best of what is there. H.264 plays nearly everywhere, and VP8 is there nearly everywhere.
pub fn find(files: Files) -> Result<Gear, String> {
    let has = |name: &str| {
        let mut asked = Command::new("gst-inspect-1.0");
        asked.args(["--exists", name]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        asked.status().is_ok_and(|done| done.success())
    };
    match of(&has, files) {
        Some(gear) => Ok(gear),
        None if files != Files::Any && of(&has, Files::Any).is_some() => Err(OTHER.to_string()),
        None => Err(MISSING.to_string()),
    }
}

fn of(has: &dyn Fn(&str) -> bool, files: Files) -> Option<Gear> {
    let first = |all: &[&'static str]| all.iter().copied().find(|name| has(name));
    if !["fdsrc", "rawvideoparse", "videoconvert", "videoscale"].into_iter().all(has) {
        return None;
    }
    if files != Files::Webm
        && has("mp4mux")
        && has("h264parse")
        && let Some(image) = first(&["x264enc", "openh264enc"])
    {
        let sound = first(&["fdkaacenc", "avenc_aac", "voaacenc", "opusenc"]);
        return Some(Gear { ending: "mp4", image, sound, file: "mp4mux" });
    }
    let image = first(&["vp8enc"]).filter(|_| has("webmmux") && files != Files::Mp4)?;
    Some(Gear { ending: "webm", image, sound: first(&["opusenc", "vorbisenc"]), file: "webmmux" })
}

impl Gear {
    /// For `gst-launch-1.0`.
    pub fn words(self, shape: Shape, details: Details, sounds: Sounds, file: &Path) -> Vec<OsString> {
        let (wide, high) = shape.size;
        let (seen_wide, seen_high) = details.fitting(shape.size);
        let rate = details.rate;
        let format = if shape.blue_first { "bgrx" } else { "rgbx" };
        // The smaller the first one, the better the pictures.
        let (step, part) = match details.quality {
            Quality::Best => (16, 4),
            Quality::Usual => (21, 8),
            Quality::Small => (28, 24),
        };
        // So many bits for each pixel let letters stay sharp.
        let bits = (u64::from(seen_wide) * u64::from(seen_high) * u64::from(rate) / part).clamp(1_000_000, 60_000_000);
        let image = match self.image {
            "x264enc" => {
                format!(
                    "x264enc speed-preset=superfast pass=qual quantizer={step} key-int-max=150 bframes=0 ! h264parse"
                )
            }
            "openh264enc" => format!("openh264enc complexity=low gop-size=150 bitrate={bits} ! h264parse"),
            _ => format!(
                "vp8enc deadline=1 cpu-used=8 threads=4 keyframe-max-dist=150 end-usage=vbr target-bitrate={bits}"
            ),
        };
        let mut text = format!(
            "-e -q {} name=file ! filesink name=place fdsrc fd=0 blocksize={} ! rawvideoparse width={wide} \
             height={high} format={format} framerate={rate}/1 ! queue max-size-buffers=4 max-size-bytes=0 \
             max-size-time=0 ! videoscale n-threads=2 ! videoconvert n-threads=2 ! \
             video/x-raw,format=I420,width={seen_wide},height={seen_high} ! {image} ! queue ! file.",
            self.file,
            wide * high * 4
        );
        let all = [(sounds.computer, COMPUTER), (sounds.microphone, MICROPHONE)];
        let all: Vec<&str> = all.into_iter().filter(|(is, _)| *is).map(|(_, device)| device).collect();
        if let Some(sound) = self.sound.filter(|_| !all.is_empty()) {
            let clean = "audioconvert ! audioresample ! audio/x-raw,rate=48000,channels=2";
            let queue = "queue max-size-time=3000000000 max-size-buffers=0 max-size-bytes=0";
            for device in &all {
                text += &format!(" pulsesrc client-name=Plumora device={device} ! {clean} ! {queue} ! mix.");
            }
            text += &format!(" audiomixer name=mix ! audioconvert ! {sound} ! {queue} ! file.");
        }
        let mut words: Vec<OsString> = text.split_whitespace().map(OsString::from).collect();
        // The name may have spaces in it, and is a word of its own.
        let at = words.iter().position(|word| word == "name=place").map_or(words.len(), |at| at + 1);
        let mut place = OsString::from("location=");
        place.push(file);
        words.insert(at, place);
        words
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use plumora_look::settings::{Files, Quality};

    use super::{Shape, Sounds, of};
    use crate::details::Details;

    const BASE: [&str; 4] = ["fdsrc", "rawvideoparse", "videoconvert", "videoscale"];

    fn with(more: &[&'static str]) -> Option<(&'static str, &'static str, Option<&'static str>)> {
        let has = |name: &str| BASE.contains(&name) || more.contains(&name);
        of(&has, Files::Any).map(|gear| (gear.ending, gear.image, gear.sound))
    }

    #[test]
    fn it_takes_the_best_that_is_there() {
        let all = ["mp4mux", "webmmux", "h264parse", "x264enc", "openh264enc", "vp8enc", "voaacenc", "opusenc"];
        assert_eq!(with(&all), Some(("mp4", "x264enc", Some("voaacenc"))));
        assert_eq!(with(&["webmmux", "vp8enc", "mp4mux", "x264enc"]), Some(("webm", "vp8enc", None)));
        assert_eq!(with(&["webmmux"]), None);
        assert_eq!(of(&|name| name == "vp8enc", Files::Any), None);
        let ending = |files| of(&|_| true, files).map(|gear| gear.ending);
        assert_eq!([Files::Any, Files::Mp4, Files::Webm].map(ending), [Some("mp4"), Some("mp4"), Some("webm")]);
        assert_eq!(of(&|name| name != "mp4mux", Files::Mp4), None);
    }

    #[test]
    fn each_sound_can_be_in_it_or_not() {
        let gear = of(&|_| true, Files::Any).unwrap();
        let details = Details { size: Some(16), quality: Quality::Best, ..Details::default() };
        let shape = Shape { size: (64, 32), blue_first: true };
        let words = |computer, microphone| {
            let words = gear.words(shape, details, Sounds { computer, microphone }, Path::new("/a b/c.mp4"));
            words.into_iter().map(|word| word.into_string().unwrap()).collect::<Vec<_>>()
        };
        let count = |words: &[String], what: &str| words.iter().filter(|word| word.contains(what)).count();
        let (none, both, one) = (words(false, false), words(true, true), words(false, true));
        assert!(none.contains(&"video/x-raw,format=I420,width=32,height=16".to_string()));
        assert!(none.contains(&"quantizer=16".to_string()));
        assert!(none.contains(&"location=/a b/c.mp4".to_string()));
        assert_eq!((count(&none, "pulsesrc"), count(&none, "audiomixer")), (0, 0));
        assert_eq!((count(&both, "MONITOR"), count(&both, "DEFAULT_SOURCE")), (1, 1));
        assert_eq!((count(&one, "MONITOR"), count(&one, "DEFAULT_SOURCE")), (0, 1));
    }
}
