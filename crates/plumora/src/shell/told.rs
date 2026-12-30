//! What the views tell a screen reader, and how the arrow keys go from one part to the next. A view says
//! nothing of what is written on a button: that is found by its place. Without a screen reader nothing here
//! is kept.

use super::*;
use alovira::access::{AccessNode, AccessRequest};
use alovira::input::Key;
use std::collections::HashSet;
use std::hash::Hash;

/// What Alovira does not keep of the parts of a view.
#[derive(Default)]
struct Notes {
    /// What has the keyboard only for a screen reader.
    stops: Vec<Id>,
    /// The part of the view in which something can be seen: what is rolled away can lie below something else.
    clips: Vec<(Id, Rect)>,
    /// The places that the arrow keys can reach.
    spots: Vec<(Id, Rect)>,
    /// What the sliders at these places give at their two ends.
    ends: Vec<(Rect, Ends)>,
    /// What the keys go through is here now, while the keyboard itself stays in the field for the search.
    at: Option<Id>,
}

/// What a slider gives at its two ends. By itself it only knows a place between zero and one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ends(pub f64, pub f64);

impl Ends {
    /// Where on the slider something is that a screen reader has said.
    pub fn place(self, number: f64) -> f64 {
        (number - self.0) / (self.1 - self.0)
    }

    fn number(self, place: f64) -> f64 {
        // The places are not exact, and all the digits would be read out.
        ((self.0 + place * (self.1 - self.0)) * 100.0).round() / 100.0
    }
}

/// Something of a view, as a screen reader gets it.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub node: AccessNode,
    /// The group in which it is, by its place in the list.
    pub group: Option<usize>,
    /// Whether it is read out by itself when it comes or changes.
    pub is_news: bool,
    pub can_focus: bool,
    /// Whether the keys of the view have marked it.
    pub is_at: bool,
    /// What the number of a slider was made of.
    pub ends: Option<Ends>,
}

/// Where the search of a view is, which has the arrow keys for itself.
#[derive(Clone, Copy, PartialEq)]
struct Search(Id, Rect);

/// The way that an arrow key wants to go.
#[derive(Clone, Copy)]
struct Way(Vec2);

/// What gets the keyboard with the next picture.
#[derive(Clone, Copy)]
struct Next(Id);

/// Whether the key for what a program offers was pressed.
#[derive(Clone, Copy)]
struct Menu;

const NOTES: &str = "told";
const NEWS: &str = "news";
const ARROWS: [(Key, Vec2); 4] = [
    (Key::Up, vec2(0.0, -1.0)),
    (Key::Down, vec2(0.0, 1.0)),
    (Key::Left, vec2(-1.0, 0.0)),
    (Key::Right, vec2(1.0, 0.0)),
];

fn note(ui: &mut Ui, work: impl FnOnce(&mut Notes)) {
    let id = Id::new(NOTES);
    let mut notes = ui.ctx.take::<Notes>(id).unwrap_or_default();
    work(&mut notes);
    ui.ctx.set(id, notes);
}

/// Whether somebody hears what is here. What nobody can use, such as a bar in small in the settings, is a picture.
fn hears(ui: &Ui) -> bool {
    ui.ctx.accessibility() && ui.is_enabled()
}

/// Says what something is. What is said of the same thing later counts more, and a name that is empty is
/// that of the texts on it.
pub fn tell(
    ui: &mut Ui,
    (id, place): (Id, Rect),
    role: Role,
    name: &str,
    more: impl FnOnce(AccessNode) -> AccessNode,
) {
    if !hears(ui) {
        return;
    }
    let clip = ui.clip();
    note(ui, |notes| notes.clips.push((id, clip)));
    ui.describe(|| more(AccessNode::new(id, role, place, name)));
}

/// The name of a button that has only a picture.
pub fn named(ui: &mut Ui, r: &Response, name: &str) {
    tell(ui, (r.id, r.rect), Role::Button, name, |node| node);
}

/// What a button is that is more than that, such as one of several.
pub(super) fn is_a(ui: &mut Ui, r: &Response, role: Role, more: impl FnOnce(AccessNode) -> AccessNode) {
    tell(ui, (r.id, r.rect), role, "", more);
}

/// The keys of the view have marked this, which does not have the keyboard itself.
pub(super) fn is_at(ui: &mut Ui, id: Id) {
    if hears(ui) {
        note(ui, |notes| notes.at = Some(id));
    }
}

/// Parts that belong together have one name, such as the ways of a setting.
pub(super) fn group(ui: &mut Ui, place: Rect, name: &str) {
    if hears(ui) {
        let id = ui.id().with(("group", name, place.min.y as i32));
        tell(ui, (id, place), Role::Group, name, |node| node);
    }
}

/// Texts that belong together and that nobody can click. The Tab key stops there only for those who hear them.
pub(super) fn passage(ui: &mut Ui, name: impl Hash, place: Rect) {
    passage_of(ui, name, place, "");
}

/// The same with words of its own, where those on the screen make sense only to the eye.
pub(super) fn passage_of(ui: &mut Ui, name: impl Hash, place: Rect, words: &str) {
    if !hears(ui) {
        return;
    }
    let id = ui.id().with(("passage", name));
    // The pointer still finds what lies below: a thing on the desktop is held by its texts.
    ui.ctx.focusable(id, place);
    ui.focus_ring(id, place, 12.0);
    note(ui, |notes| notes.spots.push((id, place)));
    tell(ui, (id, place), Role::ListItem, words, |node| node);
}

/// Lets the arrow keys go through many small things that belong together, for those who hear them. They begin
/// at `first` of `count`, with so many in a line, and go on to that side. Returns where they are while the keyboard is there.
pub(super) fn walk(
    ui: &mut Ui,
    name: &str,
    place: Rect,
    (first, count, line): (usize, usize, usize),
    onward: Key,
) -> Option<usize> {
    if !hears(ui) {
        return None;
    }
    let id = ui.id().with(("walk", name));
    let r = ui.interact(id, place, Sense::Hover);
    ui.focusable(&r);
    ui.focus_ring(id, place, 12.0);
    note(ui, |notes| {
        notes.spots.push((id, place));
        notes.stops.push(id);
    });
    tell(ui, (id, place), Role::Group, name, |node| node);
    let place = id.with("now");
    if ui.ctx.focus() != Some(id) {
        ui.ctx.set(place, None::<usize>);
        return None;
    }
    let mut now = ui.ctx.try_get::<Option<usize>>(place).flatten().unwrap_or(first).min(count - 1);
    // Beyond the first and the last line the keys lead out of it.
    if now >= line && ui.ctx.input.take_key(Key::Up) {
        now -= line;
    }
    if now + line < count && ui.ctx.input.take_key(Key::Down) {
        now += line;
    }
    for key in [Key::Left, Key::Right] {
        if ui.ctx.input.take_key(key) {
            now = if key == onward { (now + 1).min(count - 1) } else { now.saturating_sub(1) };
        }
    }
    ui.ctx.set(place, Some(now));
    Some(now)
}

/// Reads this out when it is new.
pub fn announce(ui: &mut Ui, text: &str) {
    if !text.is_empty() {
        tell(ui, (Id::new(NEWS), Rect::ZERO), Role::Label, text, |node| node);
    }
}

/// A line that stands somewhere. Large ones are headings.
pub(super) fn tell_text(ui: &mut Ui, place: Rect, text: &str, style: &TextStyle) {
    if hears(ui) && !text.trim().is_empty() {
        let role =
            if style.size >= 16.0 && style.weight == Weight::Bold { Role::Heading } else { Role::Label };
        let id = ui.id().with(("text", text, place.min.x as i32, place.min.y as i32));
        tell(ui, (id, place), role, text, |node| node);
    }
}

/// Every place that can be clicked is told, and the arrow keys can go there.
pub(super) fn tell_spot(ui: &mut Ui, r: &mut Response) {
    if !ui.is_enabled() {
        return;
    }
    if ui.ctx.shows_focus(r.id) && ui.ctx.take::<Menu>(Id::new(NOTES)).is_some() {
        r.secondary_clicked = true;
    }
    if ARROWS.iter().any(|(key, _)| ui.ctx.input.key(*key)) || ui.ctx.try_get::<Way>(Id::new(NOTES)).is_some()
    {
        let spot = (r.id, r.rect);
        note(ui, |notes| notes.spots.push(spot));
    }
    tell(ui, (r.id, r.rect), Role::Button, "", |node| node);
}

/// The search of a view keeps the keyboard, but the arrows up and down lead out of it.
pub(super) fn is_search(ui: &mut Ui, field: &Response) {
    ui.ctx.set(Id::new(NOTES), Search(field.id, field.rect));
}

/// Before a view is drawn.
pub(super) fn begin(ui: &mut Ui) {
    let id = Id::new(NOTES);
    _ = ui.ctx.take::<Notes>(id);
    if let Some(Search(field, _)) = ui.ctx.try_get(id)
        && ui.ctx.focus() == Some(field)
    {
        for (key, way) in &ARROWS[..2] {
            if ui.ctx.input.take_key(*key) {
                ui.ctx.set(id, Way(*way));
            }
        }
    }
}

/// After it: an arrow key that nothing has used goes to what stands there.
pub(super) fn end(ui: &mut Ui) {
    let id = Id::new(NOTES);
    let mut way = ui.ctx.take::<Way>(id).map(|Way(way)| way);
    for (key, by) in ARROWS {
        if ui.ctx.input.take_key(key) {
            way = Some(by);
        }
    }
    let Some(way) = way else { return };
    let Some(notes) = ui.ctx.take::<Notes>(id) else { return };
    let focus = ui.ctx.focus();
    let search = ui.ctx.try_get::<Search>(id).filter(|Search(field, _)| Some(*field) == focus);
    let from = notes.spots.iter().find(|(id, _)| Some(*id) == focus).map(|(_, place)| *place);
    let from = from.or(search.map(|Search(_, place)| place));
    if focus.is_some() && from.is_none() {
        // Something of Alovira has it, and that knows its own keys.
        return ui.ctx.set(id, notes);
    }
    let next = from.map_or(notes.spots.first().copied(), |from| nearest(from, way, &notes.spots));
    if let Some((next, _)) = next {
        ui.ctx.set(id, Next(next));
        ui.ctx.request_repaint();
    }
    ui.ctx.set(id, notes);
}

/// The key for what a program offers was pressed.
pub fn press_menu(ctx: &mut Context) {
    ctx.set(Id::new(NOTES), Menu);
}

/// Before the next picture: what an arrow key has reached gets the keyboard.
pub fn hand_over(ctx: &mut Context) {
    if let Some(Next(next)) = ctx.take(Id::new(NOTES)) {
        ctx.access_request(next, AccessRequest::Focus);
    }
}

/// The place that is nearest in this direction. What stands right there counts more than what is beside it.
fn nearest(from: Rect, way: Vec2, spots: &[(Id, Rect)]) -> Option<(Id, Rect)> {
    let far = |place: Rect| {
        let by = place.center() - from.center();
        let along = by.x * way.x + by.y * way.y;
        // How much there is between the two beside the way.
        let gap = |a: (f32, f32), b: (f32, f32)| (b.0 - a.1).max(a.0 - b.1).max(0.0);
        let beside = if way.x == 0.0 {
            gap((from.min.x, from.max.x), (place.min.x, place.max.x))
        } else {
            gap((from.min.y, from.max.y), (place.min.y, place.max.y))
        };
        let off = (by.x * way.y - by.y * way.x).abs();
        (along > 2.0).then_some(along + beside * 4.0 + off * 0.1)
    };
    let all = spots.iter().filter_map(|spot| Some((far(spot.1)?, *spot)));
    all.min_by(|one, other| one.0.total_cmp(&other.0)).map(|(_, spot)| spot)
}

/// Whether something is done with it, so that it needs a name.
pub fn is_control(role: Role) -> bool {
    !matches!(role, Role::Label | Role::Heading | Role::Group | Role::Image | Role::Progress | Role::Meter)
}

/// Whether the texts on it are its name.
fn takes_texts(role: Role) -> bool {
    use Role::*;
    matches!(role, Button | Link | Switch | CheckBox | Radio | Tab | MenuItem | ListItem | Progress | Meter)
}

/// The next slider at this place gives numbers from one to the other.
pub(super) fn measure(ui: &mut Ui, place: Rect, (least, most): (f32, f32)) {
    if least != most {
        note(ui, |notes| notes.ends.push((place, Ends(least.into(), most.into()))));
    }
}

/// Gives a slider the numbers that people know: those of its setting, or else percents.
fn count(node: &mut AccessNode, ends: &[(Rect, Ends)]) -> Option<Ends> {
    let number = node.number.as_mut().filter(|number| number.min >= 0.0 && number.max <= 1.0)?;
    let known = ends.iter().find(|(place, _)| place.contains(node.rect.center()));
    let ends = known.map_or(Ends(0.0, 100.0), |(_, ends)| *ends);
    number.step *= (ends.1 - ends.0).abs();
    for place in [&mut number.now, &mut number.min, &mut number.max] {
        *place = ends.number(*place);
    }
    Some(ends)
}

/// Something that is said once, for `Shell::say_aloud`.
pub fn news(number: u64, text: &str) -> Part {
    let node = AccessNode::new(Id::new((NEWS, number)), Role::Label, Rect::ZERO, text);
    Part { node, group: None, is_news: true, can_focus: false, is_at: false, ends: None }
}

/// What the view that was just drawn has told.
pub fn gather(ui: &mut Ui) -> Vec<Part> {
    let id = Id::new(NOTES);
    let notes = ui.ctx.take::<Notes>(id).unwrap_or_default();
    let clips: HashMap<Id, Rect> = notes.clips.iter().copied().collect();
    let mut parts = sort(ui.ctx.access_nodes(), |id| clips.get(&id).copied(), &notes.stops);
    for part in parts.iter_mut().filter(|part| part.node.role == Role::Slider) {
        part.ends = count(&mut part.node, &notes.ends);
    }
    for part in &mut parts {
        part.is_at = notes.at == Some(part.node.id);
    }
    ui.ctx.set(id, notes);
    parts
}

/// Puts together what was said of the same thing, gives the texts to the buttons on which they stand, and
/// everything to its group.
fn sort(nodes: &[AccessNode], clip: impl Fn(Id) -> Option<Rect>, stops: &[Id]) -> Vec<Part> {
    let mut all: Vec<AccessNode> = Vec::with_capacity(nodes.len());
    let mut places: HashMap<Id, usize> = HashMap::with_capacity(nodes.len());
    for node in nodes {
        match places.get(&node.id) {
            Some(index) => join(&mut all[*index], node),
            None => {
                places.insert(node.id, all.len());
                all.push(node.clone());
            }
        }
    }
    let is_on = |below: &AccessNode, node: &AccessNode| {
        below.layer == node.layer && below.rect.contains(node.rect.center())
    };
    let news = Id::new(NEWS);
    let is_text = |node: &AccessNode| matches!(node.role, Role::Label | Role::Heading) && node.id != news;
    // On the last button that was there before it. The texts on it come right after a button.
    let mut texts: HashMap<usize, Vec<String>> = HashMap::new();
    let mut is_used = vec![false; all.len()];
    for index in (0..all.len()).filter(|index| is_text(&all[*index])) {
        let node = &all[index];
        let is_below = |below: &usize| {
            let button = &all[*below];
            takes_texts(button.role) && is_on(button, node) && clip(button.id) == clip(node.id)
        };
        if let Some(button) = (0..index).rev().find(is_below) {
            texts.entry(button).or_default().push(node.name.clone());
            is_used[index] = true;
        }
    }
    for (index, texts) in texts {
        if all[index].name.is_empty() {
            all[index].name = texts.join(", ");
        }
    }
    // A text that is the name of something else would be read twice.
    let names: HashSet<String> = (all.iter())
        .filter(|node| !is_text(node) && !takes_texts(node.role))
        .map(|node| node.name.clone())
        .collect();
    let fields: Vec<&AccessNode> = all.iter().filter(|node| node.role == Role::SearchInput).collect();
    for (index, node) in all.iter().enumerate() {
        is_used[index] |= is_text(node) && names.contains(&node.name);
        // The cross in a search is only for the pointer, and has an English name.
        let is_ours = clip(node.id).is_some();
        is_used[index] |=
            !is_ours && node.role == Role::Button && fields.iter().any(|field| is_on(field, node));
    }
    let mut parts: Vec<Part> = Vec::with_capacity(all.len());
    for (node, _) in all.into_iter().zip(is_used).filter(|(_, is_used)| !is_used) {
        let group = parts.iter().rposition(|part| {
            part.node.role == Role::Group && is_on(&part.node, &node) && clip(part.node.id) == clip(node.id)
        });
        parts.push(Part {
            is_news: node.id == news,
            can_focus: is_control(node.role) || stops.contains(&node.id),
            group,
            node,
            is_at: false,
            ends: None,
        });
    }
    parts
}

fn join(known: &mut AccessNode, more: &AccessNode) {
    known.role = more.role;
    known.rect = more.rect;
    if !more.name.is_empty() {
        known.name.clone_from(&more.name);
    }
    known.value = more.value.clone().or(known.value.take());
    known.number = more.number.or(known.number);
    known.toggled = more.toggled.or(known.toggled);
    known.selected = more.selected.or(known.selected);
    known.expanded = more.expanded.or(known.expanded);
    known.disabled |= more.disabled;
}

/// What the screen reader is at: what has the keyboard, or what the arrows have marked in a list that has all
/// keys for itself.
pub fn focus_of(parts: &[Part], focus: Option<Id>, view: View) -> Option<Id> {
    let is_free = |part: &Part| {
        !is_control(part.node.role) || matches!(part.node.role, Role::SearchInput | Role::TextInput)
    };
    // The search keeps the keyboard while the arrows go through what was found.
    if let Some(marked) = parts.iter().find(|part| part.is_at)
        && focus.is_none_or(|focus| parts.iter().any(|part| part.node.id == focus && is_free(part)))
    {
        return Some(marked.node.id);
    }
    // The month has the keyboard as a whole, and the reader follows the day.
    if let Some(group) =
        parts.iter().position(|part| Some(part.node.id) == focus && part.node.role == Role::Group)
    {
        let is_now = |part: &&Part| part.group == Some(group) && part.node.selected == Some(true);
        return parts.iter().find(is_now).map(|part| part.node.id).or(focus);
    }
    let role = match view {
        View::Emoji | View::Icons => Role::ListItem,
        View::Page => Role::Radio,
        _ => return focus,
    };
    let marked = |part: &&Part| part.node.role == role && part.node.selected == Some(true);
    focus.or_else(|| parts.iter().find(marked).map(|part| part.node.id))
}

impl Shell {
    /// How a view is called.
    pub fn name_of_view(&self, view: View) -> String {
        let word = match view {
            View::Bar => Word::BarPage,
            View::Start => Word::StartMenu,
            View::Quick => Word::QuickPanel,
            View::Overview => Word::AllWindows,
            View::Settings => Word::Settings,
            View::Emoji => Word::Emoji,
            View::Sheet => Word::KeysPage,
            View::Login => Word::LogIn,
            View::Icons => Word::DesktopPage,
            View::Level => Word::Volume,
            View::Popups => Word::Messages,
            View::Run => Word::RunCommand,
            View::Clips => Word::Copied,
            View::Tray => Word::Tray,
            View::Clicks => Word::HoverClick,
            View::Choices => return self.name_of_choices(),
            View::Extra => return self.name_of_popup(),
            View::Thing(id) => {
                return self.name_of_thing(id);
            }
            View::Page => return self.name_of_page(),
            View::Leave => return self.name_of_leave(),
            View::Card => return self.card.as_ref().map_or(String::new(), |(_, text)| first_line(text)),
            View::Wallpaper | View::Clock | View::Peek | View::Board | View::Tip => return String::new(),
        };
        self.say(word).to_string()
    }
}

/// Whether a view is there for a screen reader. The others show only what can be found elsewhere too, and the
/// keyboard on the screen is for a finger that sees its keys.
pub fn is_told(view: View) -> bool {
    !matches!(view, View::Wallpaper | View::Clock | View::Peek | View::Board | View::Tip)
}

fn first_line(text: &str) -> String {
    text.lines().next().unwrap_or_default().to_string()
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::shell::choices::Choices;
    use crate::shell::leave::End;
    use alovira::context::Viewport;
    use alovira::input::Event;
    use std::collections::HashSet;

    /// Draws a view while a screen reader is there, and gives what it has told and what has the keyboard.
    fn hear(shell: &mut Shell, ctx: &mut Context, view: View, events: Vec<Event>) -> (Vec<Part>, Option<Id>) {
        hear_while(shell, ctx, view, events, false)
    }

    /// The names of all that a view shows, also while it goes.
    pub fn names_in(shell: &mut Shell, ctx: &mut Context, view: View, leaving: bool) -> Vec<String> {
        let (parts, _) = hear_while(shell, ctx, view, Vec::new(), leaving);
        parts.into_iter().map(|part| part.node.name).collect()
    }

    fn hear_while(
        shell: &mut Shell,
        ctx: &mut Context,
        view: View,
        events: Vec<Event>,
        leaving: bool,
    ) -> (Vec<Part>, Option<Id>) {
        let (width, height) = match shell.size(view) {
            (0, height) => (1280, height.max(76)),
            // A bar at the side is as high as the screen.
            (width, 0) => (width, 720),
            size => size,
        };
        ctx.theme = theme(shell);
        ctx.set_accessibility(true);
        hand_over(ctx);
        let size = Viewport::new(vec2(width as f32, height as f32), 1.0);
        let mut parts = Vec::new();
        let output = ctx.run(size, 0.0, events, |ctx| {
            Ui::root(ctx, |ui| {
                _ = shell.show(view, ui, leaving);
                parts = gather(ui);
            })
        });
        (parts, output.focus)
    }

    /// Goes through everything with the Tab key as a person does. Whatever can be used has a name, and the
    /// keyboard comes to it. Gives everything that was there on the way.
    pub fn go_through(shell: &mut Shell, view: View) -> Vec<Part> {
        shell.still = true;
        let mut ctx = Context::default();
        for _ in 0..3 {
            hear(shell, &mut ctx, view, Vec::new());
        }
        let mut all: Vec<Part> = Vec::new();
        let mut reached = HashSet::new();
        let mut rounds = 0;
        for _ in 0..400 {
            let (_, focus) = hear(shell, &mut ctx, view, vec![Event::Key(Key::Tab)]);
            // What was rolled away comes into view with the next picture.
            let (parts, now) = hear(shell, &mut ctx, view, Vec::new());
            let here = focus_of(&parts, now, view);
            let is_told = here.is_some_and(|here| parts.iter().any(|part| part.node.id == here));
            assert!(
                is_told || view == View::Level,
                "{view:?}: the Tab key leads to nothing that is told, after {} parts",
                reached.len()
            );
            for part in parts {
                if !all.iter().any(|known| known.node.id == part.node.id) {
                    all.push(part);
                }
            }
            let Some(focus) = focus else { continue };
            rounds += usize::from(!reached.insert(focus));
            if rounds > 2 {
                break;
            }
        }
        for part in all.iter().filter(|part| is_control(part.node.role) && !part.node.disabled) {
            let node = &part.node;
            assert!(!node.name.trim().is_empty(), "{view:?}: something without a name: {node:?}");
            // The arrow keys go through these.
            let is_walked = node.role == Role::ListItem
                && (part.group.is_some() || matches!(view, View::Emoji | View::Icons));
            assert!(is_walked || reached.contains(&node.id), "{view:?}: no key reaches {node:?}");
        }
        assert!(
            all.iter().any(|part| is_control(part.node.role)) || view == View::Level,
            "{view:?} says nothing"
        );
        all
    }

    pub fn has(parts: &[Part], role: Role, name: &str) -> bool {
        parts.iter().any(|part| part.node.role == role && part.node.name == name)
    }

    pub fn slider(parts: &[Part], name: &str) -> (f64, Ends) {
        let slider = parts.iter().find(|part| part.node.name == name && part.node.role == Role::Slider);
        let part = slider.unwrap_or_else(|| {
            let known = parts.iter().map(|part| (part.node.role, &part.node.name));
            panic!("{name} is missing in {:?}", known.collect::<Vec<_>>())
        });
        (part.node.number.unwrap().now, part.ends.unwrap())
    }

    fn app(id: &str, name: &str) -> App {
        let mut app = App::unknown(id, name, None);
        app.command = vec!["true".to_string()];
        app
    }

    /// The window that is put away, as the bar says it.
    fn letter() -> String {
        format!("Letter.txt, Mousepad, {}", Language::new(0).say(Word::IsPutAway))
    }

    pub fn desktop() -> Shell {
        let window = |number, app: &str, title: &str| Window {
            number,
            app: app.to_string(),
            title: title.to_string(),
            active: number == 1,
            hidden: number == 2,
            ..Default::default()
        };
        let mut spaces = Vec::new();
        for number in 1..=3 {
            spaces.push(Space {
                number,
                name: number.to_string(),
                active: number == 1,
                ..Default::default()
            });
        }
        Shell {
            language: Language::new(0),
            screen: (1366, 768),
            apps: vec![app("foot", "Terminal"), app("thunar", "Files"), app("mousepad", "Mousepad")],
            pins: vec!["thunar".to_string()],
            windows: vec![window(1, "foot", "Terminal"), window(2, "mousepad", "Letter.txt")],
            battery: Some((80, false)),
            can_type: true,
            has_touch: true,
            spaces,
            ..Default::default()
        }
    }

    #[test]
    fn the_settings_look_as_they_were_while_they_go() {
        let (mut shell, mut ctx) = (desktop(), Context::default());
        shell.open = Some(View::Settings);
        shell.turn_to(Page::Bar);
        names_in(&mut shell, &mut ctx, View::Settings, false);
        let before = names_in(&mut shell, &mut ctx, View::Settings, false);
        shell.open = None;
        shell.rest_settings();
        assert_eq!(names_in(&mut shell, &mut ctx, View::Settings, true), before);
    }

    #[test]
    fn the_question_before_the_end_looks_as_it_was_while_it_goes() {
        let (mut shell, mut ctx) = (desktop(), Context::default());
        // Without the seconds that are left, which go on.
        shell.leave(End::Restart, true);
        let before = names_in(&mut shell, &mut ctx, View::Leave, false);
        assert!(before.len() > 1);
        shell.open = None;
        shell.follow_leave();
        assert!(!shell.is_leaving());
        assert_eq!(names_in(&mut shell, &mut ctx, View::Leave, true), before);
        // An answer that comes too late changes nothing.
        hear(&mut shell, &mut ctx, View::Leave, vec![Event::Key(Key::Tab)]);
        hear(&mut shell, &mut ctx, View::Leave, vec![Event::Key(Key::Enter)]);
        assert_eq!(names_in(&mut shell, &mut ctx, View::Leave, true), before);
    }

    #[test]
    fn a_menu_looks_as_it_was_while_it_goes() {
        let (mut shell, mut ctx) = (desktop(), Context::default());
        shell.show_these(Choices::App { app: app("foot", "Terminal"), windows: vec![1], middle: 0.0 });
        let before = names_in(&mut shell, &mut ctx, View::Choices, false);
        hear(&mut shell, &mut ctx, View::Choices, vec![Event::Key(Key::End)]);
        hear(&mut shell, &mut ctx, View::Choices, vec![Event::Key(Key::Enter)]);
        assert!(matches!(shell.wishes[..], [Wish::Close(1)]) && shell.open.is_none());
        assert_eq!(names_in(&mut shell, &mut ctx, View::Choices, true), before);
        // What was chosen can change what a menu would offer, and it is not chosen twice.
        shell.pins.push("foot".to_string());
        assert_eq!(names_in(&mut shell, &mut ctx, View::Choices, true), before);
        hear(&mut shell, &mut ctx, View::Choices, vec![Event::Key(Key::Enter)]);
        assert_eq!(shell.wishes.len(), 1);
    }

    #[test]
    fn everything_on_the_bar_has_a_name_and_a_state() {
        let parts = go_through(&mut desktop(), View::Bar);
        assert!(has(&parts, Role::Button, "Start menu"));
        assert!(has(&parts, Role::Button, &letter()));
        let window = parts.iter().find(|part| part.node.name == "Terminal").unwrap();
        assert_eq!(window.node.selected, Some(true));
    }

    #[test]
    fn the_start_menu_can_be_heard() {
        let mut shell = desktop();
        let parts = go_through(&mut shell, View::Start);
        assert!(has(&parts, Role::Button, "Settings") && has(&parts, Role::Button, "Shut down"));
        shell.search = "mouse".to_string();
        let parts = go_through(&mut shell, View::Start);
        let news = parts.iter().find(|part| part.is_news).unwrap();
        assert!(news.node.name.starts_with("Mousepad. Results: "), "{}", news.node.name);
        shell.search = "no such thing at all".to_string();
        assert!(go_through(&mut shell, View::Start).iter().any(|part| part.is_news));
        shell.search.clear();
        shell.ending = true;
        go_through(&mut shell, View::Start);
    }

    #[test]
    fn the_other_views_can_be_heard() {
        let mut shell = desktop();
        let parts = go_through(&mut shell, View::Quick);
        assert!(has(&parts, Role::Switch, "Do not disturb"));
        let parts = go_through(&mut shell, View::Overview);
        assert!(has(&parts, Role::Button, "Close: Letter.txt, Mousepad"));
        go_through(&mut shell, View::Emoji);
        let parts = go_through(&mut shell, View::Sheet);
        assert!(has(&parts, Role::ListItem, "All windows: Super Tab"));
        let app = shell.apps[2].clone();
        shell.offer(&app, None, 100.0);
        let parts = go_through(&mut shell, View::Choices);
        assert!(parts.iter().any(|part| part.node.role == Role::MenuItem));
        shell.show_card("/nowhere.png", "Undora\nScan this");
        let parts = go_through(&mut shell, View::Card);
        assert!(parts.iter().any(|part| part.is_news && part.node.name == "Undora. Scan this"));
        shell.show_level("sound", "40", "no");
        go_through(&mut shell, View::Level);
    }

    #[test]
    fn every_part_of_every_bar_can_be_heard() {
        use crate::bars::{Edge, Parts};
        use crate::system::pipes::{Ear, Sounds};
        let ear = |camera| Ear { name: "Call".into(), file: "call".into(), camera };
        let sounds = || Sounds { there: true, ears: vec![ear(false), ear(true)], ..Default::default() };
        for edge in Edge::ALL {
            for parts in ["start,overview,programs/workspaces,desktop/doing,signs,clock", "/programs/clock"] {
                let mut shell = desktop();
                (shell.style.bar_above, shell.style.bar_parts) = (edge as usize, Parts::read(parts));
                (shell.bars.now, shell.sound.now) = (edge, sounds());
                let parts = go_through(&mut shell, View::Bar);
                if !shell.style.bar_parts.0[0].is_empty() {
                    let both = "Call uses the microphone, Call uses the camera";
                    for name in ["All windows", "Show the desktop", "Workspaces 2", both] {
                        assert!(has(&parts, Role::Button, name), "{edge:?} without {name}: {parts:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_end_and_what_the_panel_opens_can_be_heard() {
        let mut shell = desktop();
        for word in ["log-out", "restart", "shut-down"] {
            shell.leave_by_word(word);
            go_through(&mut shell, View::Leave);
        }
        shell.plans.day = Some(crate::agenda::day_of(2026, 12, 24));
        go_through(&mut shell, View::Quick);
        shell.plans.day = None;
        shell.networks.is_open = true;
        go_through(&mut shell, View::Quick);
    }

    #[test]
    fn the_bars_in_small_say_nothing() {
        let mut shell = desktop();
        shell.show_settings(super::super::settings::Page::BarParts);
        let parts = go_through(&mut shell, View::Settings);
        assert!(!has(&parts, Role::Button, &letter()), "{parts:?}");
        assert!(!has(&parts, Role::Button, "Terminal"), "{parts:?}");
    }

    #[test]
    fn a_slider_says_percents() {
        let mut shell = desktop();
        shell.volume = 0.4;
        let parts = go_through(&mut shell, View::Quick);
        assert_eq!(slider(&parts, "Volume"), (40.0, Ends(0.0, 100.0)));
    }

    #[test]
    fn nothing_is_told_while_nobody_listens() {
        let mut shell = desktop();
        let mut ctx = Context::default();
        for view in [View::Bar, View::Start, View::Quick, View::Settings] {
            let output = crate::shell::tests::frame(&mut shell, &mut ctx, view, Vec::new());
            assert!(output.access.is_none(), "{view:?}");
        }
    }

    #[test]
    fn the_arrow_keys_go_from_the_search_to_the_programs_and_on() {
        let mut shell = Shell { shelf: super::super::start::Shelf::All, ..desktop() };
        let mut ctx = Context::default();
        for _ in 0..3 {
            hear(&mut shell, &mut ctx, View::Start, Vec::new());
        }
        let mut press = |key: Key| {
            hear(&mut shell, &mut ctx, View::Start, vec![Event::Key(key)]);
            let (parts, focus) = hear(&mut shell, &mut ctx, View::Start, Vec::new());
            let here = focus_of(&parts, focus, View::Start);
            parts.into_iter().find(|part| Some(part.node.id) == here).unwrap().node
        };
        let first = press(Key::Down);
        assert_ne!(first.role, Role::SearchInput);
        let second = press(Key::Down);
        assert!(second.rect.min.y >= first.rect.min.y && second.id != first.id);
    }
}
