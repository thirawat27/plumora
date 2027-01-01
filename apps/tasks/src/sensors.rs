//! How warm the computer is, how fast its fans turn and how many watts it needs, as far as it tells.

use alovira::input::Key;
use alovira::{Color, Rect, TextStyle, Ui, Weight, rect, vec2};
use plumora_busy::{Fan, Flow, Heat, Place, Sensed, Watts};
use plumora_look::words::{Words, to_say};
use plumora_look::{Desktop, ground, layout, layout_line, rolls, told_heading, told_text};

use crate::list::BESIDE;

const HEADING: TextStyle = TextStyle::new(13.5).weight(Weight::Semibold).max_lines(1);
const NAME: TextStyle = TextStyle::new(14.0).max_lines(1);
const NOTE: TextStyle = TextStyle::new(12.0).max_lines(1);
const SAID: TextStyle = TextStyle::new(13.0).max_lines(4);
const VALUE: TextStyle = TextStyle::new(15.0).weight(Weight::Semibold).max_lines(1);
const HIGH: f32 = 46.0;
const HIGH_HEADING: f32 = 30.0;
const PADDING: f32 = 14.0;
const BETWEEN: f32 = 14.0;
/// So close to what is too much it is shown in another color.
const NEARLY: f32 = 8.0;

struct Line {
    name: String,
    note: String,
    value: String,
    is_much: bool,
}

/// How far the keys want to move it.
pub fn moved(ui: &mut Ui) -> f32 {
    let keys = [(Key::Up, -HIGH), (Key::Down, HIGH), (Key::PageUp, -4.0 * HIGH), (Key::PageDown, 4.0 * HIGH)];
    keys.into_iter().filter_map(|(key, by)| ui.ctx.input.take_key(key).then_some(by)).sum()
}

/// Nothing yet, as long as nobody has looked.
pub fn show(ui: &mut Ui, sensed: Option<&Sensed>, by: f32, desktop: &Desktop) {
    let words = &desktop.words;
    let Some(sensed) = sensed else { return };
    if sensed.is_empty() {
        let said = words.say(if sensed.is_closed {
            to_say("This computer tells only administrators how much it needs, and nothing of temperatures and fans.")
        } else {
            to_say("This computer tells nothing of temperatures, fans and watts. A virtual machine mostly does not.")
        });
        let place = ui.area();
        let text = layout(ui, said, &TextStyle::new(14.0).max_lines(4), Some(place.width().min(440.0)));
        let at = place.center() - vec2(0.5 * text.size.x, 0.5 * text.size.y + 30.0);
        let ink = ui.surface.secondary();
        ui.painter().text(at, &text, ink);
        told_text(ui, "nothing", Rect::from_min_size(at, text.size), said);
        return;
    }
    let heats: Vec<Line> = sensed.heats.iter().map(|heat| of_heat(heat, words)).collect();
    let fans: Vec<Line> = sensed.fans.iter().map(|fan| of_fan(fan, words)).collect();
    let watts: Vec<Line> = sensed.watts.iter().map(|watts| of_watts(watts, words)).collect();
    let closed = if sensed.is_closed {
        words.say("How much the processor needs is told only to administrators.")
    } else if sensed.watts.is_empty() {
        words.say("This computer does not tell how much it needs.")
    } else {
        ""
    };
    let no_heats = if heats.is_empty() { words.say("This computer does not tell how warm it is.") } else { "" };
    let no_fans = if fans.is_empty() { words.say("This computer tells of no fan.") } else { "" };
    let groups = [
        (words.say("Temperatures"), heats, no_heats),
        (words.say("Fans"), fans, no_fans),
        (words.say("Watts"), watts, closed),
    ];
    let (area, scroll) = rolls(ui.area(), BESIDE);
    let name = ui.name("groups");
    ui.at(name, area, |ui| {
        if by != 0.0 {
            let now = scroll.offset(ui);
            scroll.scroll_to(ui, now + vec2(0.0, by));
        }
        scroll.show(ui, |ui| {
            let top = ui.cursor();
            let wide = 0.5 * (ui.available_width() - BETWEEN);
            let [first, second, third] = groups;
            let (one, other) = if words.is_from_right() { (wide + BETWEEN, 0.0) } else { (0.0, wide + BETWEEN) };
            let left = group(ui, rect(top.x + one, top.y, wide, 0.0), &first, words);
            let middle = group(ui, rect(top.x + other, top.y, wide, 0.0), &second, words);
            let right = group(ui, rect(top.x + other, middle + BETWEEN, wide, 0.0), &third, words);
            ui.allocate(vec2(2.0 * wide + BETWEEN, left.max(right) - top.y + BETWEEN));
        });
    });
}

/// Says where it ends.
fn group(ui: &mut Ui, place: Rect, (title, lines, said): &(&str, Vec<Line>, &str), words: &Words) -> f32 {
    let is_mirrored = words.is_from_right();
    let wide = place.width() - 2.0 * PADDING;
    let begin = |wide: f32| if is_mirrored { place.max.x - PADDING - wide } else { place.min.x + PADDING };
    let text = layout(ui, title, &HEADING, Some(wide));
    let ink = ui.surface.secondary();
    let heading = Rect::from_min_size(vec2(begin(text.size.x), place.min.y + 5.0), text.size);
    ui.painter().text(heading.min, &text, ink);
    told_heading(ui, ("group", *title), heading, title);
    let top = place.min.y + HIGH_HEADING;
    let said = (!said.is_empty()).then(|| (layout(ui, said, &SAID, Some(wide)), *said));
    let high_said = said.as_ref().map_or(0.0, |(text, _)| text.size.y + 20.0);
    let card = rect(place.min.x, top, place.width(), lines.len() as f32 * HIGH + high_said);
    ground(ui, card);
    for (number, line) in lines.iter().enumerate() {
        let row = rect(card.min.x + PADDING, top + number as f32 * HIGH, wide, HIGH);
        if number > 0 {
            let color = ui.surface.separator();
            ui.painter().fill(rect(row.min.x, row.min.y, wide, 1.0), 0.0, color);
        }
        let value = layout_line(ui, &line.value, &VALUE, 0.6 * wide);
        let left = if is_mirrored { row.min.x } else { row.max.x - value.size.x };
        let ink = if line.is_much { hot(ui) } else { ui.surface.text() };
        ui.painter().text(vec2(left, row.center().y - 0.5 * value.size.y), &value, ink);
        let room = Some(wide - value.size.x - 10.0);
        let mut texts = vec![(layout(ui, &line.name, &NAME, room), ui.surface.text())];
        if !line.note.is_empty() {
            texts.push((layout(ui, &line.note, &NOTE, room), ui.surface.secondary()));
        }
        let mut top = row.center().y - 0.5 * texts.iter().map(|(text, _)| text.size.y).sum::<f32>();
        for (text, ink) in &texts {
            ui.painter().text(vec2(begin(text.size.x), top), text, *ink);
            top += text.size.y;
        }
        let all = [&line.name, &line.note, &line.value].map(String::as_str);
        let told = all.into_iter().filter(|text| !text.is_empty()).collect::<Vec<_>>().join(", ");
        told_text(ui, ("line", *title, number), row, &told);
    }
    if let Some((text, said)) = said {
        let at = vec2(begin(text.size.x), card.max.y - high_said + 10.0);
        let ink = ui.surface.secondary();
        ui.painter().text(at, &text, ink);
        told_text(ui, ("said", *title), Rect::from_min_size(at, text.size), said);
    }
    card.max.y
}

fn hot(ui: &Ui) -> Color {
    Color::hex(if ui.ctx.theme.dark { 0xFF_8A_7A } else { 0xC2_2F_2F })
}

const fn called(place: Place) -> &'static str {
    match place {
        Place::Processor => to_say("Processor"),
        Place::Graphics => to_say("Graphics"),
        Place::Disk => to_say("Disk"),
        Place::Wireless => to_say("Wi-Fi"),
        Place::Battery => to_say("Battery"),
        Place::Board => to_say("Mainboard"),
        Place::Other => to_say("Something else"),
    }
}

fn of_heat(heat: &Heat, words: &Words) -> Line {
    let degrees = |degrees: f32| format!("{degrees:.0} °C");
    let note = match heat.most {
        Some(most) => {
            let most = words.fill("too much from {degrees} on", &[("degrees", &degrees(most))]);
            format!("{} · {most}", heat.name)
        }
        None => heat.name.clone(),
    };
    let is_much = heat.most.is_some_and(|most| heat.degrees >= most - NEARLY);
    Line { name: words.say(called(heat.place)).into(), note, value: degrees(heat.degrees), is_much }
}

fn of_fan(fan: &Fan, words: &Words) -> Line {
    let value = match fan.turns {
        0 => words.say("stands still").into(),
        turns => words.fill("{count} a minute", &[("count", &turns.to_string())]),
    };
    Line { name: words.say(called(fan.place)).into(), note: fan.name.clone(), value, is_much: false }
}

fn of_watts(watts: &Watts, words: &Words) -> Line {
    let (name, note) = match watts.flow {
        Flow::Of(place) => (called(place), watts.name.as_str()),
        Flow::FromBattery => (to_say("The whole computer"), words.say("out of the battery")),
        Flow::IntoBattery => (to_say("Battery"), words.say("is charged with it")),
    };
    Line { name: words.say(name).into(), note: note.into(), value: format!("{:.1} W", watts.watts), is_much: false }
}
