//! How busy the computer is: the processor, the memory and the network.

use super::*;

/// Between two looks. Nobody sees them while a window covers the thing, and then there are none.
pub(super) const PAUSE: Duration = Duration::from_secs(4);

#[derive(Default)]
pub(super) struct Meter {
    before: Option<(Instant, Counts)>,
    /// The part of the processor, and how many bytes came and went in a second.
    now: (f32, [f32; 2]),
}

/// The ticks in which the processor worked, and all of them; and what the network has carried so far.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
struct Counts {
    ticks: [u64; 2],
    bytes: [u64; 2],
}

fn read() -> Counts {
    let file = |name: &str| std::fs::read_to_string(name).unwrap_or_default();
    Counts { ticks: ticks(&file("/proc/stat")), bytes: bytes(&file("/proc/net/dev")) }
}

fn ticks(stat: &str) -> [u64; 2] {
    let line = stat.lines().next().and_then(|line| line.strip_prefix("cpu ")).unwrap_or_default();
    // What a guest does is counted among the first of them already.
    let all: Vec<u64> = line.split_whitespace().take(8).filter_map(|number| number.parse().ok()).collect();
    let sum: u64 = all.iter().sum();
    let idle = all.get(3).unwrap_or(&0) + all.get(4).unwrap_or(&0);
    [sum - idle, sum]
}

/// Of what is really a way out of the computer, and not of bridges and tunnels, which count twice.
fn bytes(dev: &str) -> [u64; 2] {
    let mut sum = [0, 0];
    for (name, rest) in dev.lines().filter_map(|line| line.split_once(':')) {
        if !name.trim().starts_with(['e', 'w']) {
            continue;
        }
        let numbers: Vec<u64> = rest.split_whitespace().filter_map(|number| number.parse().ok()).collect();
        if let (Some(came), Some(went)) = (numbers.first(), numbers.get(8)) {
            sum = [sum[0] + came, sum[1] + went];
        }
    }
    sum
}

impl Meter {
    fn follow(&mut self) {
        // Drawn twice in a moment, the difference would say nothing.
        if self.before.as_ref().is_some_and(|(then, _)| then.elapsed() < PAUSE / 2) {
            return;
        }
        let (now, counts) = (Instant::now(), read());
        if let Some((then, old)) = self.before {
            let seconds = now.duration_since(then).as_secs_f32();
            let more = |at: usize| counts.ticks[at].saturating_sub(old.ticks[at]) as f32;
            let speed = |at: usize| counts.bytes[at].saturating_sub(old.bytes[at]) as f32 / seconds;
            self.now = ((more(0) / more(1).max(1.0)).clamp(0.0, 1.0), [speed(0), speed(1)]);
        }
        self.before = Some((now, counts));
    }
}

fn speed(bytes: f32) -> String {
    match bytes {
        ..1_000.0 => "0 kB/s".to_string(),
        ..1_000_000.0 => format!("{:.0} kB/s", bytes / 1_000.0),
        _ => format!("{:.1} MB/s", bytes / 1_000_000.0),
    }
}

impl Shell {
    pub(super) fn draw_resources(&mut self, ui: &mut Ui, area: Rect) {
        self.things.meter.follow();
        let (processor, [came, went]) = self.things.meter.now;
        let (used, all) = crate::resources::memory().unwrap_or((0, 1));
        let memory = used as f32 / all.max(1) as f32;
        let gigabytes = |bytes: u64| bytes as f64 / 1_073_741_824.0;
        let high = area.height() / 3.0;
        let lines = [
            (Word::Processor, icons::GAUGE, format!("{:.0} %", processor * 100.0), Some(processor)),
            (
                Word::Memory,
                icons::MEMORY,
                format!("{:.1} / {:.0} GB", gigabytes(used), gigabytes(all).ceil()),
                Some(memory),
            ),
            (Word::Network, icons::GLOBE, format!("↓ {}  ↑ {}", speed(came), speed(went)), None),
        ];
        let (color, quiet, accent) = (ui.surface.text(), ui.surface.secondary(), ui.ctx.theme.accent);
        let style = TextStyle::new(13.0).max_lines(1);
        for (index, (word, icon, state, part)) in lines.into_iter().enumerate() {
            let row = rect(area.min.x, area.min.y + high * index as f32, area.width(), high);
            let name = Id::new(("line", index));
            told(ui, name, Role::Label, row, &format!("{} {state}", self.say(word)));
            let sign = self.turn(row, rect(row.min.x, row.center().y - 10.0, 20.0, 20.0));
            ui.painter().icon(sign.center(), 19.0, icon, accent);
            let line = rect(row.min.x + 32.0, row.min.y + 6.0, row.width() - 32.0, 20.0);
            let side = if self.language.starts_right() { 0.0 } else { 1.0 };
            if let Some(part) = part {
                let wide = width_of(ui, &state, &style, line.width() * 0.6);
                let name = rect(line.min.x, line.min.y, line.width() - wide - 8.0, 20.0);
                self.label(ui, self.turn(row, name), self.say(word), style, color);
                write(ui, self.turn(row, line), &state, style, quiet, side);
                let bar = self.turn(row, rect(line.min.x, line.max.y + 5.0, line.width(), 7.0));
                let ground = ui.surface.strong_fill();
                ui.painter().fill(bar, 3.5, ground);
                let full = rect(bar.min.x, bar.min.y, (bar.width() * part).max(7.0), 7.0);
                ui.painter().fill(self.turn(bar, full), 3.5, accent);
            } else {
                self.label(ui, self.turn(row, line), self.say(word), style, color);
                let line = rect(line.min.x, line.max.y, line.width(), 18.0);
                self.write(ui, self.turn(row, line), &state, TextStyle::new(12.0).max_lines(1), quiet);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_numbers_of_the_kernel_are_read() {
        assert_eq!(ticks("cpu  100 0 50 800 50 0 0 0 30 0\ncpu0 1 2 3 4\n"), [150, 1000]);
        let dev = "Inter-|   Receive\n face |bytes\n    lo: 500 1 0 0 0 0 0 0 500 1\n\
                   enp3s0: 1000 9 0 0 0 0 0 0 200 3 0\n docker0: 7 1 0 0 0 0 0 0 7 1\n wlan0: 1 0 0 0 0 0 0 0 2 0\n";
        assert_eq!(bytes(dev), [1001, 202]);
        for broken in ["", "cpu", "cpu x y", "eth0", "eth0: "] {
            assert_eq!((ticks(broken), bytes(broken)), ([0, 0], [0, 0]));
        }
        assert_eq!([speed(12.0), speed(52_300.0), speed(3_400_000.0)], ["0 kB/s", "52 kB/s", "3.4 MB/s"]);
    }
}
