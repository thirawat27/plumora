//! The wallpaper: ours, a picture of the person, or one color.

use super::*;
use wayland_protocols::xdg::xdg_output::zv1::client::zxdg_output_v1;

/// A screen, and where it stands in the points of the desktop.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Output {
    pub number: u32,
    pub name: String,
    pub corner: [f64; 2],
    pub size: [f64; 2],
}

impl Output {
    /// Takes over what the compositor says about it, and tells whether that is new.
    pub fn learn(&mut self, event: zxdg_output_v1::Event) -> bool {
        let before = self.clone();
        match event {
            zxdg_output_v1::Event::LogicalPosition { x, y } => self.corner = [x, y].map(f64::from),
            zxdg_output_v1::Event::LogicalSize { width, height } => {
                self.size = [width, height].map(f64::from)
            }
            zxdg_output_v1::Event::Name { name } => self.name = name,
            _ => {}
        }
        *self != before
    }
}

/// What a wallpaper is drawn from. It is drawn again only when something of this changes.
#[derive(Clone, Debug, PartialEq)]
pub struct Paper {
    dark: bool,
    sky: Option<sky::Sky>,
    /// What the person has chosen for it.
    picture: Option<PathBuf>,
    ground: Option<u32>,
    /// The second color, and the way to it.
    gradient: Option<(u32, usize)>,
    dim: u32,
    fit: usize,
    /// Where the screen is among all of them, for a picture that goes across them.
    part: style::Part,
    /// Behind the login, as behind the lock: what is written there stands on it.
    soft: bool,
    /// How often the picture has changed: another one can be in the same file.
    turn: u32,
}

/// A wallpaper that is ready, for the screen with this number.
pub struct Painted {
    pub screen: u32,
    pub size: (u32, u32),
    pub paper: Paper,
    pub pixels: Option<Vec<u8>>,
}

impl Paper {
    /// Ours if there is something wrong with the picture of the person.
    pub fn draw(&self, size: (u32, u32)) -> Option<Vec<u8>> {
        let style = &Style { ground: self.ground, fit: self.fit, ..Style::default() };
        let own = self.picture.as_deref();
        let dark = self.dark;
        let mut pixels = match (own, self.ground, self.gradient) {
            (None, Some(color), None) => plain(color, size),
            (None, Some(color), Some((end, way))) => gradient(color, end, style::GRADIENTS[way].0, size),
            _ => own
                .and_then(|picture| draw_wallpaper(dark, None, Some((picture, style, self.part)), size))
                .or_else(|| draw_wallpaper(dark, self.sky, None, size))?,
        };
        if self.dim > 0 {
            pixels.iter_mut().for_each(|part| *part = (u32::from(*part) * (100 - self.dim) / 100) as u8);
        }
        Some(if self.soft { locked::soften(&pixels, size) } else { pixels })
    }

    /// What stands there until a picture is ready. Everything else is drawn in a moment.
    pub fn first(&self, size: (u32, u32)) -> Option<Vec<u8>> {
        if self.is_ours() {
            let [from, _, to] = self.sky.unwrap_or_else(|| sky::at(self.dark, 12 * 60));
            return Some(gradient(from, to, "corner", size));
        }
        self.picture.as_ref().map(|_| plain(self.ground.unwrap_or(0x2B2C35), size))
    }

    pub fn is_ours(&self) -> bool {
        self.picture.is_none() && self.ground.is_none()
    }
}

impl Shell {
    pub fn paper(&self, screen: u32) -> Paper {
        let style = &self.style;
        let own = self.outputs.iter().find(|output| output.number == screen);
        let own = own.and_then(|output| style.pictures.of(&output.name));
        let evening = style.picture_evening.as_ref().filter(|_| {
            // At the start nobody has looked at the time yet.
            self.evening.unwrap_or_else(|| is_evening(Now::read().minutes))
        });
        let (picture, ground) = match own {
            // Ours, whatever the others have.
            Some(path) if path.as_os_str().is_empty() => (None, None),
            Some(path) => (Some(path.to_path_buf()), style.ground),
            None => (evening.or(style.picture.as_ref()).cloned(), style.ground),
        };
        // Only ours has a sky. Without a time it is that of the day, as in the file.
        let is_ours = picture.is_none() && ground.is_none();
        let sky = self.sky.filter(|_| is_ours).map(|minute| sky::at(self.dark, minute));
        let is_across = picture.is_some() && own.is_none() && style::FITS[style.fit].0 == "across";
        Paper {
            dark: self.dark,
            sky,
            part: if is_across { part_of(&self.outputs, screen) } else { style::Part::default() },
            gradient: ground.filter(|_| style.gradient > 0).map(|_| (style.ground_end, style.gradient)),
            picture,
            ground,
            dim: style.dim,
            fit: style.fit,
            soft: self.login.is_some(),
            turn: self.turn_of_paper,
        }
    }

    /// All screens that there are, for the lock.
    pub fn set_outputs(&mut self, outputs: Vec<Output>) {
        self.outputs = outputs;
    }

    /// What is known about a screen.
    pub fn output(&mut self, number: u32) -> &mut Output {
        let place = self.outputs.iter().position(|output| output.number == number).unwrap_or_else(|| {
            self.outputs.push(Output { number, ..Default::default() });
            self.outputs.len() - 1
        });
        &mut self.outputs[place]
    }

    /// Draws a wallpaper while everything else goes on.
    pub fn draw_paper(&self, screen: u32, size: (u32, u32)) {
        let paper = self.paper(screen);
        let draw = move || {
            let pixels = paper.draw(size);
            Painted { screen, size, paper, pixels }
        };
        let tell = |shell: &mut Self, painted| shell.papers.push(painted);
        self.worker.ask(&format!("paper-{screen}"), draw, tell);
    }

    /// The person wants this picture on all screens, or on the one with this name.
    pub fn choose_picture(&mut self, path: &str, screen: &str) {
        if screen.is_empty() {
            self.style.pictures = Default::default();
            self.set_picture(path);
        } else if !path.contains(char::is_control) {
            self.style.pictures.set(screen, Some(Path::new(path)));
            self.style.keep();
            self.turn_of_paper += 1;
        }
    }

    pub fn set_picture(&mut self, path: &str) {
        // The rest of such a name would be other lines of the file with the style.
        if path.contains(char::is_control) {
            return eprintln!("the wallpaper cannot be {path:?}");
        }
        self.style.picture = Some(PathBuf::from(path)).filter(|path| path.is_absolute());
        self.style.keep();
        self.turn_of_paper += 1;
    }
}

/// The same behind the large clock, where the person has put it.
pub fn is_bright_behind(pixels: &[u8], (width, height): (u32, u32), scale: f32, place: Rect) -> bool {
    let at = |at: f32, most: u32| ((at.max(0.0) * scale) as u32).min(most);
    let first = (at(place.min.x, width), at(place.min.y, height));
    is_bright_at(pixels, width, first, (at(place.max.x, width), at(place.max.y, height)))
}

/// Whether a wallpaper is bright behind the large clock, which stands above the bar at the end.
pub fn is_bright(pixels: &[u8], (width, height): (u32, u32), scale: u32) -> bool {
    let bottom = height.saturating_sub(BAR_ZONE as u32 * scale);
    let (wide, high) = ((300 * scale).min(width), (112 * scale).min(bottom));
    is_bright_at(pixels, width, (width - wide, bottom - high), (width, bottom))
}

/// The same for the icons, which begin at the left.
pub fn is_bright_below_icons(pixels: &[u8], (width, height): (u32, u32), scale: u32) -> bool {
    is_bright_at(pixels, width, (0, 0), ((200 * scale).min(width), height))
}

pub(super) fn is_bright_at(
    pixels: &[u8],
    width: u32,
    (left, top): (u32, u32),
    (right, bottom): (u32, u32),
) -> bool {
    let (mut sum, mut count) = (0, 0);
    for y in (top..bottom).step_by(4) {
        for x in (left..right).step_by(4) {
            let at = (y as usize * width as usize + x as usize) * 4;
            let Some([blue, green, red]) = pixels.get(at..at + 3) else {
                continue;
            };
            sum += (u64::from(*red) * 299 + u64::from(*green) * 587 + u64::from(*blue) * 114) / 1000;
            count += 1;
        }
    }
    sum > count * 150
}

/// A wallpaper of one color.
pub(super) fn plain(color: u32, (width, height): (u32, u32)) -> Vec<u8> {
    let [_, red, green, blue] = color.to_be_bytes();
    [blue, green, red, 255].repeat(width as usize * height as usize)
}

/// From one color to another one: down, to the right, into the lower or the upper corner, or outwards.
fn gradient(from: u32, to: u32, way: &str, (width, height): (u32, u32)) -> Vec<u8> {
    let [from, to] = [from, to].map(|color| {
        let [_, red, green, blue] = color.to_be_bytes();
        [blue, green, red].map(f32::from)
    });
    let part = |at: u32, all: u32| (at as f32 + 0.5) / all.max(1) as f32;
    let mut pixels = Vec::with_capacity(width as usize * height as usize * 4);
    for y in 0..height {
        let down = part(y, height);
        for x in 0..width {
            let right = part(x, width);
            let along = match way {
                "down" => down,
                "right" => right,
                "corner" => (right + down) / 2.0,
                "up" => (right + 1.0 - down) / 2.0,
                _ => {
                    let from_middle = vec2((right - 0.5) * width as f32, (down - 0.5) * height as f32);
                    from_middle.length() * 2.0 / vec2(width as f32, height as f32).length()
                }
            };
            // Neighbours are rounded differently, so that nobody sees where one step ends.
            const ROUND: [f32; 4] = [0.125, 0.625, 0.875, 0.375];
            let round = ROUND[(y % 2 * 2 + x % 2) as usize];
            pixels.extend([0, 1, 2].map(|at| (from[at] + (to[at] - from[at]) * along + round) as u8));
            pixels.push(255);
        }
    }
    pixels
}

/// Where a screen is in the place that all of them take together.
fn part_of(outputs: &[Output], number: u32) -> style::Part {
    let known = || outputs.iter().filter(|output| output.size[0] > 0.0 && output.size[1] > 0.0);
    let Some(own) = known().find(|output| output.number == number) else { return style::Part::default() };
    let (mut corner, mut size) = ([0.0; 2], [0.0; 2]);
    for side in 0..2 {
        let start = known().map(|output| output.corner[side]).fold(f64::INFINITY, f64::min);
        let end = known().map(|output| output.corner[side] + output.size[side]).fold(start, f64::max);
        corner[side] = (own.corner[side] - start) / (end - start);
        size[side] = own.size[side] / (end - start);
    }
    style::Part { corner, size }
}

/// The drawing of the wallpaper as large as the screen and a little more on one side, of which
/// the middle is taken. The bytes of a pixel are blue, green, red and one that means nothing.
fn draw_wallpaper(
    dark: bool,
    sky: Option<sky::Sky>,
    picture: Option<(&Path, &Style, style::Part)>,
    (width, height): (u32, u32),
) -> Option<Vec<u8>> {
    let sides = |scale: f64| [2560.0, 1440.0].map(|side: f64| (side * scale).ceil().to_string());
    let file = format!("/usr/share/backgrounds/plumora/plumora-{}.svg", if dark { "dark" } else { "light" });
    let scale = (f64::from(width) / 2560.0).max(f64::from(height) / 1440.0);
    let sides = if picture.is_some() { [width, height].map(|side| side.to_string()) } else { sides(scale) };
    let words = ["--width", &sides[0], "--height", &sides[1]];
    let draw = || -> Result<_, Box<dyn std::error::Error>> {
        let drawing = match picture {
            Some((picture, style, part)) => style::frame(picture, (width, height), style, part)?,
            None => {
                let drawing = std::fs::read_to_string(&file)?;
                sky.map_or(drawing.clone(), |sky| sky::paint(&drawing, dark, sky))
            }
        };
        let mut program = std::process::Command::new("rsvg-convert");
        let picture = convert(program.arg("--unlimited").args(words), drawing.as_bytes())?;
        // Ours is a little larger than the screen, whatever its size is.
        decode_png(std::io::Cursor::new(picture), usize::MAX)
    };
    let drawn = draw();
    let (wide, high, pixels) = drawn.map_err(|error| eprintln!("the wallpaper: {error}")).ok()?;
    let (left, top) = (wide.checked_sub(width)? as usize / 2, high.checked_sub(height)? as usize / 2);
    let mut cut = Vec::with_capacity(width as usize * height as usize * 4);
    for row in pixels.chunks_exact(wide as usize * 4).skip(top).take(height as usize) {
        for &[red, green, blue, _] in &row.as_chunks::<4>().0[left..left + width as usize] {
            cut.extend([blue, green, red, 255]);
        }
    }
    Some(cut)
}

/// A picture of the person, cut so that it fills a frame of this size. 8 bit RGBA.
pub(super) fn photo(picture: &Path, size: (u32, u32)) -> Option<(u32, u32, Vec<u8>)> {
    let read = || -> Result<_, Box<dyn std::error::Error>> {
        let drawing = style::frame(picture, size, &Style::default(), style::Part::default())?;
        let picture =
            convert(std::process::Command::new("rsvg-convert").arg("--unlimited"), drawing.as_bytes())?;
        decode_png(std::io::Cursor::new(picture), 64 << 20)
    };
    read().map_err(|error| eprintln!("{}: {error}", picture.display())).ok()
}

/// The program that draws, for what a stranger has made: it may take neither more seconds than these nor all of the
/// memory.
pub fn careful_drawer(seconds: u32) -> std::process::Command {
    let mut program = std::process::Command::new("timeout");
    let words = ["sh", "-c", "ulimit -v 2097152; exec rsvg-convert \"$@\"", "sh"];
    program.arg("--signal=KILL").arg(seconds.to_string()).args(words);
    program
}

/// Gives a program its input, and waits for its end. It goes through the input because everybody can read the words of a
/// command.
pub fn feed(program: &mut std::process::Command, input: &[u8]) -> std::io::Result<std::process::ExitStatus> {
    let mut program = program.stdin(std::process::Stdio::piped()).spawn()?;
    let written = program.stdin.take().map_or(Ok(()), |mut to| std::io::Write::write_all(&mut to, input));
    // Also after a failure, as in `convert`.
    let status = program.wait()?;
    written.map(|()| status)
}

/// Puts a text into the clipboard. Whether it is there.
pub(super) fn copy_text(text: &str) -> bool {
    let mut program = std::process::Command::new("wl-copy");
    let done = feed(program.args(["--type", "text/plain;charset=utf-8"]), text.as_bytes());
    done.inspect_err(|error| eprintln!("wl-copy: {error}")).is_ok_and(|status| status.success())
}

/// What a program makes of its input. It has to read all of it before it writes anything.
pub fn convert(program: &mut std::process::Command, input: &[u8]) -> std::io::Result<Vec<u8>> {
    let pipe = std::process::Stdio::piped;
    let mut program = program.stdin(pipe()).stdout(pipe()).spawn()?;
    let written = program.stdin.take().map_or(Ok(()), |mut to| std::io::Write::write_all(&mut to, input));
    // Until somebody has asked how it ended, the kernel keeps it in its list.
    let output = program.wait_with_output()?;
    written.map(|()| output.stdout)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_that_does_not_read_is_waited_for() {
        let file = std::env::temp_dir().join(format!("undora-convert-{}", std::process::id()));
        let mut program = std::process::Command::new("sh");
        program.args(["-c", "echo $$ > \"$1\"", "sh"]).arg(&file);
        for is_fed in [false, true] {
            let input = vec![b'a'; 1 << 20];
            let has_failed = if is_fed {
                feed(&mut program, &input).is_err()
            } else {
                convert(&mut program, &input).is_err()
            };
            assert!(has_failed);
            let number = std::fs::read_to_string(&file).unwrap();
            std::fs::remove_file(&file).unwrap();
            // The kernel has forgotten it.
            assert!(!Path::new("/proc").join(number.trim()).exists());
        }
        assert_eq!(convert(&mut std::process::Command::new("cat"), b"a").unwrap(), b"a");
        let mut program = std::process::Command::new("grep");
        assert!(feed(program.args(["--quiet", "a"]), b"a").unwrap().success());
    }

    #[test]
    fn the_clock_knows_what_is_behind_it() {
        // The left half is white and the right half black.
        let size = (1000, 400);
        let pixels: Vec<u8> =
            (0..size.0 * size.1).flat_map(|at| [if at % size.0 < 500 { 255 } else { 0 }; 4]).collect();
        assert!(!is_bright(&pixels, size, 1));
        let turned: Vec<u8> = pixels.iter().map(|part| 255 - part).collect();
        assert!(is_bright(&turned, size, 1));
        // The icons stand at the other end.
        assert!(is_bright_below_icons(&pixels, size, 1) != is_bright_below_icons(&turned, size, 1));
        // A screen that is smaller than the clock, or none.
        assert!(!is_bright(&[255; 40 * 30 * 4], (40, 30), 2));
        assert!(!is_bright(&[], (0, 0), 1));
    }

    #[test]
    fn a_plain_wallpaper_has_one_color() {
        assert_eq!(plain(0x112233, (2, 1)), [0x33, 0x22, 0x11, 255, 0x33, 0x22, 0x11, 255]);
        let style = Style { ground: Some(0xFFFFFF), dim: 50, ..Style::default() };
        let shell = Shell { style, ..Default::default() };
        assert_eq!(shell.paper(0).draw((1, 1)).unwrap()[..3], [127; 3]);
    }

    #[test]
    fn one_color_goes_into_another() {
        let size = (64, 32);
        let at =
            |way: &str, x: usize, y: usize| gradient(0x000000, 0xFF0000, way, size)[(y * 64 + x) * 4 + 2];
        for (way, dark, bright) in [
            ("down", (0, 0), (0, 31)),
            ("right", (0, 31), (63, 0)),
            ("corner", (0, 0), (63, 31)),
            ("up", (0, 31), (63, 0)),
            ("round", (32, 16), (63, 31)),
        ] {
            assert!(at(way, dark.0, dark.1) < 12 && at(way, bright.0, bright.1) > 240, "{way}");
        }
        assert_eq!(gradient(0x112233, 0x112233, "down", (2, 1)), plain(0x112233, (2, 1)));
    }

    #[test]
    fn a_screen_has_its_own_picture() {
        let style = |text: &str| Style::default().with("pictures", text).unwrap();
        let mut shell = Shell { style: style("DP-1:/own.png//DP-3:"), ..Default::default() };
        shell.style.picture = Some("/all.png".into());
        for (number, name) in [(1, "DP-1"), (2, "DP-2"), (3, "DP-3")] {
            shell.output(number).name = name.to_string();
        }
        let picture = |shell: &Shell, screen: u32| shell.paper(screen).picture;
        assert_eq!(picture(&shell, 1), Some("/own.png".into()));
        assert_eq!(picture(&shell, 2), Some("/all.png".into()));
        assert!(shell.paper(3).is_ours());
        shell.style.picture_evening = Some("/night.png".into());
        shell.evening = Some(true);
        assert_eq!(
            (picture(&shell, 1), picture(&shell, 2)),
            (Some("/own.png".into()), Some("/night.png".into()))
        );
        shell.evening = Some(false);
        assert_eq!(picture(&shell, 2), Some("/all.png".into()));
    }

    #[test]
    fn a_picture_across_two_screens_knows_its_parts() {
        let screen = |number, x: f64, y: f64, width: f64, height: f64| Output {
            number,
            corner: [x, y],
            size: [width, height],
            ..Default::default()
        };
        // The second one stands higher, and a third one is not known yet.
        let screens = [
            screen(1, 0.0, 0.0, 1000.0, 1000.0),
            screen(2, 1000.0, -1000.0, 3000.0, 2000.0),
            Output::default(),
        ];
        assert_eq!(part_of(&screens, 1), style::Part { corner: [0.0, 0.5], size: [0.25, 0.5] });
        assert_eq!(part_of(&screens, 2), style::Part { corner: [0.25, 0.0], size: [0.75, 1.0] });
        assert_eq!(part_of(&screens, 0), style::Part::default());
        assert_eq!(part_of(&screens[..1], 1), style::Part::default());
    }

    #[test]
    fn the_name_of_a_picture_is_only_a_name() {
        let mut shell = Shell::default();
        shell.set_picture("/a.png\naccent=#000000");
        assert_eq!(shell.style, Style::default());
    }

    #[test]
    fn a_wallpaper_is_drawn_again_only_when_it_looks_different() {
        let mut shell = Shell::default();
        let mut paintings = |style: Style| {
            shell.style = style;
            let papers = (0..96).map(|quarter| {
                shell.sky = Some(quarter * 15);
                shell.paper(0)
            });
            let mut papers: Vec<Paper> = papers.collect();
            papers.dedup();
            papers.len()
        };
        assert!((20..40).contains(&paintings(Style::default())));
        assert_eq!(paintings(Style { picture: Some("/a.png".into()), ..Style::default() }), 1);
        assert_eq!(paintings(Style { ground: Some(0), ..Style::default() }), 1);
        // Text stands on that of the login.
        shell.login = Some(Default::default());
        assert!(shell.paper(0).soft);
        shell.login = None;
        // Another picture can have the name of the last one.
        let before = shell.paper(0);
        shell.turn_of_paper += 1;
        assert_ne!(shell.paper(0), before);
    }
}
