//! The sound in the hands of the person: what PipeWire tells is kept here, and what a hand changes goes back
//! to it.

use super::*;
use crate::system::pipes::{self, Ear, LOUDEST, Program, Sounds, Way, as_loud};
use crate::system::plugged;
use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::time::Instant;

/// While a hand is on a slider, what PipeWire says about it is a little behind.
const REST: Duration = Duration::from_millis(300);
/// So near to 100 % a hand means exactly that.
const NEAR: f32 = 0.02;

#[derive(Default)]
pub struct Sound {
    pub(super) now: Sounds,
    /// What came while a hand was changing something.
    waiting: Option<Sounds>,
    touched: Option<Instant>,
    /// Whether PipeWire was heard of at all, or its absence.
    pub(super) is_known: bool,
    meter: Option<Arc<Meter>>,
    /// What it has shown last, and when it is looked at again.
    heard: (usize, Duration),
}

impl Sound {
    /// Where everything plays, or what the computer hears with.
    pub(super) fn way(&self, is_input: bool) -> Option<&Way> {
        let ways = if is_input { &self.now.inputs } else { &self.now.outputs };
        ways.iter().find(|way| way.chosen)
    }

    fn way_mut(&mut self, is_input: bool) -> Option<&mut Way> {
        let ways = if is_input { &mut self.now.inputs } else { &mut self.now.outputs };
        ways.iter_mut().find(|way| way.chosen)
    }

    pub(super) fn program(&self, number: u32) -> Option<&Program> {
        self.now.programs.iter().find(|program| program.number == number)
    }

    /// Programs that use the microphone or the camera.
    pub(super) fn ears(&self) -> &[Ear] {
        &self.now.ears
    }

    fn touch(&mut self) {
        (self.touched, self.waiting) = (Some(Instant::now()), None);
    }
}

impl Shell {
    /// Hears of everything about the sound from now on.
    pub(super) fn follow_sounds(&self) {
        let line = self.worker.line();
        std::thread::spawn(move || {
            pipes::follow(|sounds| line.tell(|shell| shell.hear_sounds(sounds)));
        });
    }

    /// A sound for each device that comes or goes.
    pub(super) fn follow_plugs(&self) {
        let line = self.worker.line();
        std::thread::spawn(move || {
            let tell = |is_new| {
                run(&["undora", "sound", if is_new { "device-added" } else { "device-removed" }]);
                line.tell(|_| {})
            };
            // A computer without USB has no such folder.
            _ = plugged::follow(Path::new(plugged::FOLDER), tell);
        });
    }

    fn hear_sounds(&mut self, sounds: Sounds) {
        let rest = self.sound.touched.and_then(|touched| REST.checked_sub(touched.elapsed()));
        if let Some(rest) = rest {
            // The last one counts, and it is taken once.
            if self.sound.waiting.replace(sounds).is_some() {
                return;
            }
            let wait = move || std::thread::sleep(rest);
            return self.worker.ask("sound rests", wait, |shell, ()| {
                if let Some(sounds) = shell.sound.waiting.take() {
                    shell.hear_sounds(sounds);
                }
            });
        }
        (self.sound.now, self.sound.is_known) = (sounds, true);
        self.show_sound();
        self.sounds_changed();
    }

    /// What the bar and the panel show of it.
    fn show_sound(&mut self) {
        if let Some(way) = self.sound.way(false) {
            (self.volume, self.muted) = (way.volume(), way.muted);
        }
    }

    /// How loud it can become.
    pub(super) fn loudest(&self) -> f32 {
        if self.style.louder { LOUDEST } else { 1.0 }
    }

    pub(super) fn set_volume(&mut self, level: f32) {
        self.volume = level;
        self.set_way_volume(false, level);
    }

    pub(super) fn set_way_volume(&mut self, is_input: bool, level: f32) {
        let Some(way) = self.sound.way_mut(is_input) else { return };
        way.volumes = as_loud(&way.volumes, level);
        self.tell_way(is_input);
    }

    pub(super) fn set_balance(&mut self, balance: f32) {
        let Some(way) = self.sound.way_mut(false) else { return };
        way.volumes = way.balanced(balance);
        self.tell_way(false);
    }

    fn tell_way(&mut self, is_input: bool) {
        self.sound.touch();
        let Some(way) = self.sound.way(is_input).cloned() else { return };
        let lane = if is_input { "hearing" } else { "sound" };
        self.worker.tell(lane, move || _ = way.set_volumes(&way.volumes));
    }

    pub(super) fn mute_way(&mut self, is_input: bool) {
        let Some(way) = self.sound.way_mut(is_input) else { return };
        way.muted = !way.muted;
        let (number, muted) = (way.number, way.muted);
        self.sound.touch();
        self.show_sound();
        self.worker.tell(if is_input { "mute hearing" } else { "mute" }, move || {
            _ = pipes::set_muted(number, muted);
        });
    }

    pub(super) fn set_program_volume(&mut self, number: u32, level: f32) {
        let mut programs = self.sound.now.programs.iter_mut();
        let Some(program) = programs.find(|program| program.number == number) else { return };
        program.volumes = as_loud(&program.volumes, level);
        let volumes = program.volumes.clone();
        self.sound.touch();
        self.worker.tell("sound of a program", move || {
            _ = pipes::set_volumes_of_program(number, &volumes);
        });
    }

    pub(super) fn mute_program(&mut self, number: u32) {
        let mut programs = self.sound.now.programs.iter_mut();
        let Some(program) = programs.find(|program| program.number == number) else { return };
        program.muted = !program.muted;
        let muted = program.muted;
        self.sound.touch();
        self.worker.tell("mute a program", move || _ = pipes::set_muted(number, muted));
    }

    /// The program on the computer that calls itself so, with its icon.
    pub(super) fn app_with_sound(&self, name: &str, file: &str) -> Option<&App> {
        let is_it = |app: &&App| {
            let is_named = |known: &str| !known.is_empty() && known.eq_ignore_ascii_case(name);
            let command = app.command.first().and_then(|command| command.rsplit('/').next());
            app.owns(file) && !file.is_empty()
                || is_named(&app.name)
                || is_named(&app.english)
                || command.is_some_and(|command| !file.is_empty() && command == file)
        };
        self.apps.iter().find(is_it)
    }

    // ---- A slider for something loud

    /// A slider with a mark where it is as loud as what was recorded. Returns where the hand has put it.
    pub(super) fn slide_sound(
        &self,
        ui: &mut Ui,
        place: Rect,
        name: impl std::hash::Hash,
        (label, value): (&str, f32),
    ) -> Option<f32> {
        /// The middle of the knob stays so far from both ends of the slider.
        const KNOB: f32 = 18.5;
        let most = self.loudest();
        let before = value.clamp(0.0, most);
        let mut now = before;
        if most > 1.0 {
            let x = place.min.x + KNOB + (place.width() - 2.0 * KNOB) / most;
            let color = ui.surface.secondary();
            let (above, below) = (place.center().y - 9.0, place.center().y + 9.0);
            for (from, to) in [(above - 4.0, above), (below, below + 4.0)] {
                ui.painter().line(vec2(x, from), vec2(x, to), 1.5, color);
            }
        }
        ui.at(Id::new(name), place, |ui| {
            ui.add(Slider::new(label, &mut now, 0.0..=most).width(place.width()));
        });
        let now = if (now - 1.0).abs() < NEAR && most > 1.0 { 1.0 } else { now };
        (now != before).then_some(now)
    }

    /// The sign of a volume, which a click silences.
    pub(super) fn sound_sign(volume: f32, muted: bool, hears: bool) -> Icon {
        match (hears, muted || volume == 0.0) {
            (true, true) => icons::MICROPHONE_OFF,
            (true, false) => icons::MICROPHONE,
            (false, true) => icons::SPEAKER_MUTE,
            (false, false) if volume < 0.34 => icons::SPEAKER_LOW,
            (false, false) => icons::SPEAKER,
        }
    }

    // ---- The test of the speakers

    /// Plays a few soft notes on one channel only.
    pub(super) fn test_speaker(&self, channel: &str) {
        let Some(way) = self.sound.way(false) else { return };
        // It becomes a word of a command.
        if channel.is_empty() || !channel.bytes().all(|c| c.is_ascii_alphanumeric()) {
            return;
        }
        let (target, channel) = (way.serial.to_string(), channel.to_string());
        self.worker.tell("speakers", move || {
            let words = ["--playback", "--raw", "--format", "s16", "--rate", "48000", "--channels", "1"];
            let child = Command::new("pw-cat")
                .args(words)
                .args(["--media-role", "Notification", "--channel-map", &channel, "--target", &target, "-"])
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .spawn();
            let done = child.and_then(|mut child| {
                if let Some(mut to) = child.stdin.take() {
                    to.write_all(&notes(channel == "LFE"))?;
                }
                child.wait()
            });
            if let Err(error) = done {
                eprintln!("the speakers cannot be tested: pw-cat: {error}");
            }
        });
    }

    // ---- What the microphone hears

    /// How loud it is there now, in so many parts. It listens for as long as somebody asks.
    pub(super) fn heard(&mut self, ui: &mut Ui, parts: usize) -> usize {
        const OFTEN: Duration = Duration::from_millis(60);
        /// While nothing changes, there is less to draw.
        const SELDOM: Duration = Duration::from_millis(300);
        let Some(way) = self.sound.way(true) else { return 0 };
        let serial = way.serial;
        let is_right = |meter: &Arc<Meter>| meter.serial == serial && meter.is_listening();
        if !self.sound.meter.as_ref().is_some_and(is_right) {
            self.sound.meter = Some(Meter::start(serial));
        }
        let level = self.sound.meter.as_ref().map_or(0.0, |meter| meter.read());
        let level = (level * parts as f32).round() as usize;
        let (before, pause) = self.sound.heard;
        let pause = if before == level { (pause * 2).clamp(OFTEN, SELDOM) } else { OFTEN };
        self.sound.heard = (level, pause);
        ui.ctx.request_repaint_after(pause);
        level
    }
}

/// Listens to a microphone while a page shows how loud it is.
struct Meter {
    serial: u64,
    began: Instant,
    /// How loud it was in the last moment, from 0 to `i16::MAX`.
    level: AtomicU32,
    /// When somebody has asked last, in milliseconds since it began. At the end it is `ENDED`.
    asked: AtomicU64,
}

const ENDED: u64 = u64::MAX;

impl Meter {
    fn start(serial: u64) -> Arc<Self> {
        let (level, asked) = (AtomicU32::new(0), AtomicU64::new(0));
        let meter = Arc::new(Self { serial, began: Instant::now(), level, asked });
        let own = meter.clone();
        std::thread::spawn(move || {
            if let Err(error) = own.listen() {
                eprintln!("nobody sees how loud the microphone is: pw-record: {error}");
                // It is not tried again at every picture.
                std::thread::sleep(Duration::from_secs(5));
            }
            own.asked.store(ENDED, Ordering::Relaxed);
        });
        meter
    }

    fn is_listening(&self) -> bool {
        self.asked.load(Ordering::Relaxed) != ENDED
    }

    fn read(&self) -> f32 {
        let now = self.began.elapsed().as_millis() as u64;
        // One that has just ended stays so.
        let before = self.asked.load(Ordering::Relaxed);
        if before != ENDED {
            _ = self.asked.compare_exchange(before, now, Ordering::Relaxed, Ordering::Relaxed);
        }
        shown_level(self.level.load(Ordering::Relaxed))
    }

    fn is_wanted(&self) -> bool {
        const PATIENCE: u64 = 1500;
        let asked = self.asked.load(Ordering::Relaxed);
        self.began.elapsed().as_millis() as u64 <= asked.saturating_add(PATIENCE)
    }

    fn listen(&self) -> std::io::Result<()> {
        use rustix::event::{PollFd, PollFlags, Timespec, poll};
        const A_LITTLE: Timespec = Timespec { tv_sec: 0, tv_nsec: 200_000_000 };
        // With this mark nobody takes it for a program that uses the microphone, and a headset does not
        // leave the music for it.
        let mut child = Command::new("pw-record")
            .args(["--raw", "--format", "s16", "--rate", "8000", "--channels", "1", "--latency", "50ms"])
            .args(["-P", "{ stream.monitor=true node.name=plumora-meter }"])
            .args(["--target", &self.serial.to_string(), "-"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let mut stream = child.stdout.take();
        let mut place = [0; 1024];
        while let Some(from) = stream.as_mut().filter(|_| self.is_wanted()) {
            let mut wait = [PollFd::new(&*from, PollFlags::IN)];
            if poll(&mut wait, Some(&A_LITTLE))? == 0 {
                self.level.store(0, Ordering::Relaxed);
                continue;
            }
            let count = from.read(&mut place)?;
            if count == 0 {
                break;
            }
            self.level.store(peak(&place[..count]), Ordering::Relaxed);
        }
        _ = child.kill();
        child.wait()?;
        Ok(())
    }
}

/// The loudest of these samples.
fn peak(bytes: &[u8]) -> u32 {
    let samples = bytes.as_chunks().0.iter().map(|&sample| i16::from_ne_bytes(sample).unsigned_abs());
    samples.max().map_or(0, u32::from)
}

/// People hear in steps of which each is a part of the last one: -60 dB is nothing, 0 dB is all.
fn shown_level(peak: u32) -> f32 {
    if peak == 0 {
        return 0.0;
    }
    (1.0 + (peak as f32 / f32::from(i16::MAX)).log10() / 3.0).clamp(0.0, 1.0)
}

/// Three rising notes that swell and fade, low ones for a speaker that knows nothing else.
fn notes(is_low: bool) -> Vec<u8> {
    const RATE: f32 = 48_000.0;
    const LENGTH: f32 = 0.22;
    let pitches: [f32; 3] = if is_low { [55.0, 65.4, 82.4] } else { [440.0, 554.4, 659.3] };
    let mut sound = Vec::new();
    for pitch in pitches {
        for index in 0..(RATE * LENGTH) as u32 {
            let time = index as f32 / RATE;
            let swell = (std::f32::consts::PI * time / LENGTH).sin();
            let wave = (std::f32::consts::TAU * pitch * time).sin();
            sound.extend_from_slice(&((wave * swell * 9000.0) as i16).to_ne_bytes());
        }
    }
    sound
}

#[cfg(test)]
mod tests {
    use super::*;

    fn way(volumes: &[f32]) -> Way {
        let channels = ["FL", "FR"].map(str::to_string).to_vec();
        let mut way = Way::default();
        (way.chosen, way.volumes, way.channels) = (true, volumes.to_vec(), channels);
        way
    }

    fn sounds(volume: f32) -> Sounds {
        Sounds { there: true, outputs: vec![way(&[volume, volume])], ..Default::default() }
    }

    #[test]
    fn a_hand_on_the_slider_is_not_disturbed() {
        let mut shell = Shell::default();
        shell.hear_sounds(sounds(0.5));
        assert_eq!(shell.volume, 0.5);
        shell.sound.touch();
        shell.volume = 0.8;
        shell.hear_sounds(sounds(0.6));
        shell.hear_sounds(sounds(0.7));
        assert_eq!(shell.volume, 0.8);
        // The last one counts when the hand rests.
        std::thread::sleep(REST + Duration::from_millis(200));
        shell.hear();
        assert_eq!(shell.volume, 0.7);
    }

    #[test]
    fn without_pipewire_nothing_can_be_changed_and_nothing_fails() {
        let mut shell = Shell::default();
        shell.hear_sounds(Sounds::default());
        shell.set_volume(0.4);
        shell.set_balance(1.0);
        shell.mute_way(true);
        shell.set_program_volume(7, 1.0);
        shell.mute_program(7);
        shell.test_speaker("FL");
        assert!(!shell.worker.is_busy("sound") && !shell.worker.is_busy("speakers"));
    }

    #[test]
    fn a_level_is_shown_as_people_hear() {
        assert_eq!(peak(&[]), 0);
        assert_eq!(peak(&[1, 0, 0, 0x80, 5]), 32768);
        assert_eq!((shown_level(0), shown_level(32768)), (0.0, 1.0));
        assert!((shown_level(3277) - 2.0 / 3.0).abs() < 0.01 && shown_level(20) == 0.0);
    }

    #[test]
    fn a_meter_that_nobody_reads_ends() {
        let meter = |asked: u64| Meter {
            serial: 1,
            began: Instant::now() - Duration::from_secs(10),
            level: AtomicU32::new(0),
            asked: AtomicU64::new(asked),
        };
        assert!(!meter(8_000).is_wanted() && meter(9_990).is_wanted());
        let ended = meter(ENDED);
        ended.read();
        assert!(!ended.is_listening());
    }

    #[test]
    fn the_notes_begin_and_end_softly() {
        let notes = notes(false);
        assert_eq!(notes.len(), 3 * 10_560 * 2);
        assert!(peak(&notes[..40]) < 400 && peak(&notes[notes.len() - 40..]) < 400 && peak(&notes) > 8000);
    }
}
