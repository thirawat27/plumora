//! What is dragged to another place: a favorite of the start menu, or a program on a bar.

use super::bars::Rail;
use super::rail::Row;
use super::*;
use alovira::input::Key;

/// What moves less than this is still a click.
const REACH: f32 = 8.0;

/// So far beside its bar a program still finds its place there.
const BESIDE: f32 = BUTTON / 2.0;

/// Between the starts of two programs without names.
const STEP: f32 = 48.0;

/// Something in the hand.
pub(super) struct Held<T> {
    pub id: T,
    from: Vec2,
    pub at: Vec2,
    pub moves: bool,
}

impl<T> Held<T> {
    pub fn new(id: T, at: Vec2) -> Self {
        Self { id, from: at, at, moves: false }
    }

    pub fn follow(&mut self, at: Vec2) {
        self.at = at;
        self.moves |= self.from.distance(at) > REACH;
    }
}

/// All of them, with one of the shown ones at the place of another. Those that are not shown keep their neighbours.
pub(super) fn sorted<T: Clone + PartialEq>(all: &[T], shown: &[T], from: usize, to: usize) -> Option<Vec<T>> {
    let (one, other) = (shown.get(from)?, shown.get(to).filter(|_| from != to)?);
    let place = |all: &[T], id: &T| all.iter().position(|known| known == id);
    let mut all = all.to_vec();
    let id = all.remove(place(&all, one)?);
    let next = place(&all, other)?;
    all.insert(if to > from { next + 1 } else { next }, id);
    Some(all)
}

/// What has a place of its own on the bar: a program that is always there, with all of its windows, or the window
/// of another one.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Thing {
    Pinned(String),
    Window(u32),
}

/// What is dragged on a bar.
pub(super) struct Carried {
    bar: (u32, Edge),
    held: Held<Thing>,
    /// It goes back to its place, and nothing happens when it is let go.
    is_back: bool,
}

/// Where something would be put down: from which place to which one among all that can change with it.
struct Way {
    all: Vec<Thing>,
    from: usize,
    to: usize,
}

/// The programs of a bar while one of them may be on its way.
pub(super) struct Order {
    /// Their places in the row, one after the other as they stand now.
    pub row: Vec<usize>,
    way: Option<Way>,
}

/// The place whose middle is the nearest to this one, for something so long among others that begin at `start`.
fn nearest(others: &[f32], start: f32, long: f32, middle: f32) -> usize {
    let ends = others.iter().scan(start, |end, other| {
        *end += other;
        Some(*end)
    });
    let far = |start: f32| (start + long / 2.0 - middle).abs();
    let starts = std::iter::once(start).chain(ends).enumerate();
    starts.min_by(|(_, a), (_, b)| far(*a).total_cmp(&far(*b))).map_or(0, |(index, _)| index)
}

impl Shell {
    fn thing_of(&self, app: &App, window: Option<u32>) -> Option<Thing> {
        if self.known(&self.pins).any(|known| known.id == app.id) {
            return Some(Thing::Pinned(app.id.clone()));
        }
        window.map(Thing::Window)
    }

    /// Where a window that belongs to no program of the bar stands among the others, as they were dragged.
    pub(super) fn rank_of(&self, window: u32) -> usize {
        self.bars.order.iter().position(|known| *known == window).unwrap_or(usize::MAX)
    }

    /// A program was pressed, and may be dragged from now on.
    pub(super) fn take_up(&mut self, app: &App, window: Option<&Window>, at: Vec2) {
        let bar = self.bar_here();
        let thing = self.thing_of(app, window.map(|window| window.number));
        self.bars.carried = thing.map(|thing| Carried { bar, held: Held::new(thing, at), is_back: false });
    }

    /// The bar on which something is dragged now.
    pub fn carrying(&self) -> Option<(u32, Edge)> {
        self.bars.carried.as_ref().filter(|own| own.held.moves && !own.is_back).map(|own| own.bar)
    }

    /// Whether what is held was dragged, so that it is not clicked.
    pub(super) fn was_carried(&self) -> bool {
        self.bars.carried.as_ref().is_some_and(|own| own.held.moves)
    }

    /// What is dragged goes back to its place. Whether there was something.
    pub fn put_back(&mut self) -> bool {
        let is_there = self.carrying().is_some();
        if let Some(own) = self.bars.carried.as_mut().filter(|_| is_there) {
            own.is_back = true;
        }
        is_there
    }

    /// How the programs stand on a bar, where the others make room for the one that is dragged.
    pub(super) fn order_of(&mut self, ui: &Ui, rail: Rail, left: f32, row: &Row) -> Order {
        let usual = Order { row: (0..row.shown.len()).collect(), way: None };
        let (here, is_mirrored) = (self.bar_here(), self.language.starts_right() && !rail.upright);
        // The bars in the settings are only pictures.
        let is_real = ui.is_enabled();
        let Some(own) = self.bars.carried.as_mut().filter(|own| is_real && own.bar == here) else {
            return usual;
        };
        let input = &ui.ctx.input;
        if let Some(at) = input.pointer.filter(|_| input.down || input.released) {
            own.held.follow(at);
        }
        own.is_back |= input.canceled;
        let (held, is_back) = (&own.held, own.is_back);
        if !held.moves || is_back || !rail.area.expand(BESIDE).contains(held.at) {
            return usual;
        }
        let way = held.at - held.from;
        let way = if rail.upright {
            way.y
        } else if is_mirrored {
            -way.x
        } else {
            way.x
        };
        let id = held.id.clone();
        // Each thing with its places in the row and how long they are together.
        let mut all: Vec<(Thing, Vec<usize>, f32)> = Vec::new();
        for (index, ((app, window), name)) in row.shown.iter().zip(&row.names).enumerate() {
            let window = window.as_ref().map(|window| window.number);
            let Some(thing) = self.thing_of(app, window) else { return usual };
            match all.iter_mut().find(|(known, ..)| *known == thing) {
                Some((_, places, long)) => {
                    places.push(index);
                    *long += STEP + name;
                }
                None => all.push((thing, vec![index], STEP + name)),
            }
        }
        // The programs that are always there stand before the others.
        let is_alike = |thing: &Thing| matches!(thing, Thing::Pinned(_)) == matches!(id, Thing::Pinned(_));
        let first = all.iter().position(|(thing, ..)| is_alike(thing)).unwrap_or(0);
        let alike: Vec<Thing> =
            all[first..].iter().map(|(thing, ..)| thing.clone()).take_while(is_alike).collect();
        let Some(from) = alike.iter().position(|thing| *thing == id) else { return usual };
        let long = |all: &[(Thing, Vec<usize>, f32)]| all.iter().map(|(.., long)| long).sum::<f32>();
        let start = left + long(&all[..first]);
        let own = all.remove(first + from);
        let middle = start + long(&all[first..first + from]) + own.2 / 2.0 + way;
        let others: Vec<f32> = all[first..].iter().take(alike.len() - 1).map(|(.., long)| *long).collect();
        let to = nearest(&others, start, own.2, middle);
        all.insert(first + to, own);
        Order {
            row: all.into_iter().flat_map(|(_, places, _)| places).collect(),
            way: Some(Way { all: alike, from, to }),
        }
    }

    /// Whether this is what is dragged, whose place is only marked.
    pub(super) fn is_away(&self, order: &Order, app: &App, window: Option<&Window>) -> bool {
        order.way.as_ref().is_some_and(|way| {
            self.thing_of(app, window.map(|window| window.number)).as_ref() == way.all.get(way.from)
        })
    }

    /// Draws what is dragged below the pointer, and puts it down when it is let go.
    pub(super) fn finish_order(&mut self, ui: &mut Ui, rail: Rail, row: &Row, order: Order) {
        let here = self.bar_here();
        let Some(own) = self.bars.carried.as_ref().filter(|own| ui.is_enabled() && own.bar == here) else {
            return;
        };
        let at = own.held.at;
        if ui.ctx.input.down {
            let held = row.shown.iter().find(|(app, window)| self.is_away(&order, app, window.as_ref()));
            if let Some((app, _)) = held {
                let size = Vec2::splat(30.0 * 1.15);
                let at = rail.area.shrink(size.x / 2.0).clamp(at);
                ui.faded(0.9, |ui| show_icon(ui, Rect::from_center_size(at, size), app));
            }
            return;
        }
        self.bars.carried = None;
        if let Some(way) = order.way {
            self.put(&way.all, way.from, way.to);
            ui.ctx.request_repaint();
        }
    }

    /// Puts one of these at the place of another. What is always there keeps its place, and the others until they
    /// are closed.
    fn put(&mut self, shown: &[Thing], from: usize, to: usize) {
        if let Some(Thing::Pinned(_)) = shown.get(from) {
            let pins: Vec<Thing> = self.pins.iter().cloned().map(Thing::Pinned).collect();
            if let Some(pins) = sorted(&pins, shown, from, to) {
                let id = |thing| if let Thing::Pinned(id) = thing { Some(id) } else { None };
                self.pins = pins.into_iter().filter_map(id).collect();
                self.keep_pins();
            }
            return;
        }
        let mut all: Vec<u32> = self.windows.iter().map(|window| window.number).collect();
        all.sort_by_key(|window| self.rank_of(*window));
        let all: Vec<Thing> = all.into_iter().map(Thing::Window).collect();
        if let Some(all) = sorted(&all, shown, from, to) {
            let number = |thing| if let Thing::Window(number) = thing { Some(number) } else { None };
            self.bars.order = all.into_iter().filter_map(number).collect();
        }
    }

    /// The way of a program on the bar to the place before or after it: all that can change with it, and both places.
    fn step_of(&self, app: &App, window: Option<u32>, is_later: bool) -> Option<(Vec<Thing>, usize, usize)> {
        let id = self.thing_of(app, window)?;
        let mut all: Vec<Thing> = Vec::new();
        for (app, window) in self.shown() {
            let thing = self.thing_of(&app, window.map(|window| window.number));
            let is_alike =
                |thing: &Thing| matches!(thing, Thing::Pinned(_)) == matches!(id, Thing::Pinned(_));
            all.extend(thing.filter(|thing| is_alike(thing) && !all.contains(thing)));
        }
        let from = all.iter().position(|thing| *thing == id)?;
        let to = if is_later { from + 1 } else { from.checked_sub(1)? };
        (to < all.len()).then_some((all, from, to))
    }

    /// Whether a program can go to the left or to the right. A bar at the side has neither.
    pub(super) fn can_step(&self, app: &App, window: Option<u32>, to_right: bool) -> bool {
        let is_later = to_right != self.language.starts_right();
        !self.bars.from.is_upright() && self.step_of(app, window, is_later).is_some()
    }

    pub(super) fn step_on_bar(&mut self, app: &App, window: Option<u32>, to_right: bool) {
        let is_later = to_right != self.language.starts_right();
        if let Some((all, from, to)) = self.step_of(app, window, is_later) {
            self.put(&all, from, to);
        }
    }

    /// With Ctrl the arrow keys along the bar move the program that has the keyboard, like a favorite in the start menu.
    pub(super) fn step_by_key(&mut self, ui: &mut Ui, app: &App, window: Option<u32>) {
        let ways = match (self.bars.now.is_upright(), self.language.starts_right()) {
            (true, _) => [Key::Up, Key::Down],
            (_, true) => [Key::Right, Key::Left],
            _ => [Key::Left, Key::Right],
        };
        for (key, is_later) in ways.into_iter().zip([false, true]) {
            while ui.ctx.input.take_key(key) {
                if let Some((all, from, to)) = self.step_of(app, window, is_later) {
                    self.put(&all, from, to);
                    ui.ctx.request_repaint();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alovira::context::Viewport;
    use alovira::input::{Event, Touch};

    const IDS: [&str; 4] = ["a", "b", "c", "d"];

    /// Four programs that are always there, of which "b" has two windows and "gone" is not installed, and three
    /// windows of others. Nothing moves by itself.
    fn shell(edge: Edge) -> Shell {
        let style = Style { bar_above: edge as usize, ..Style::default() };
        let mut shell = Shell {
            screen: (1280, 768),
            language: Language::new(0),
            still: true,
            style,
            pins: ["a", "gone", "b", "c", "d"].map(str::to_string).to_vec(),
            ..Default::default()
        };
        shell.bars.now = edge;
        shell.apps = IDS.map(|id| App::unknown(id, id, None)).to_vec();
        let window = |(index, app): (usize, &str)| Window {
            number: index as u32 + 1,
            app: app.to_string(),
            title: app.to_string(),
            ..Default::default()
        };
        shell.windows = ["b", "x", "b", "y", "z"].into_iter().enumerate().map(window).collect();
        shell
    }

    /// What stands on the bar, one after the other.
    fn row(shell: &Shell) -> String {
        let name = |(app, window): (App, Option<Window>)| {
            app.id + &window.map(|window| window.number.to_string()).unwrap_or_default()
        };
        shell.shown().into_iter().map(name).collect::<Vec<_>>().join(" ")
    }

    const USUAL: &str = "a b1 b3 c d x2 y4 z5";

    struct Hand {
        shell: Shell,
        ctx: Context,
        by_finger: bool,
    }

    /// Draws the whole bar, also one at the side.
    fn draw(shell: &mut Shell, ctx: &mut Context, events: Vec<Event>) {
        let size = if shell.bars.now.is_upright() { vec2(76.0, 768.0) } else { vec2(1280.0, 76.0) };
        ctx.theme = theme(shell);
        let show = |ctx: &mut Context| Ui::root(ctx, |ui| _ = shell.show(View::Bar, ui, false));
        _ = ctx.run(Viewport::new(size, 1.0), 0.0, events, show);
    }

    impl Hand {
        fn new(mut shell: Shell) -> Self {
            let mut ctx = Context::default();
            for _ in 0..2 {
                draw(&mut shell, &mut ctx, Vec::new());
            }
            Self { shell, ctx, by_finger: false }
        }

        /// Where a program stands now.
        fn place(&self, index: usize) -> Vec2 {
            self.shell.places[&self.shell.bar_here()][index].0.center()
        }

        fn step(&mut self, event: Event) {
            draw(&mut self.shell, &mut self.ctx, vec![event]);
        }

        fn down(&mut self, index: usize) {
            let at = self.place(index);
            if self.by_finger {
                self.step(Event::Touch(Touch::Down, at));
            } else {
                self.step(Event::PointerMoved(at));
                self.step(Event::PointerDown);
            }
        }

        fn go(&mut self, at: Vec2) {
            let event = if self.by_finger { Event::Touch(Touch::Moved, at) } else { Event::PointerMoved(at) };
            self.step(event);
        }

        fn up(&mut self, at: Vec2) {
            self.step(if self.by_finger { Event::Touch(Touch::Up, at) } else { Event::PointerUp });
            self.step(Event::PointerMoved(at));
        }

        fn drag(&mut self, from: usize, to: usize) {
            let at = self.place(to);
            self.down(from);
            self.go(at);
            self.up(at);
        }
    }

    /// Keeps what this test chooses in a folder of its own, and takes that away.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let folder = std::env::temp_dir().join(format!("plumora-{name}-{}", std::process::id()));
            kept::OF_TEST.set(Some(folder.clone()));
            Self(folder)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            kept::OF_TEST.set(None);
            _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn the_nearest_place_is_found() {
        let others = [48.0, 148.0, 48.0];
        let at = |middle| nearest(&others, 100.0, 48.0, middle);
        assert_eq!([at(-50.0), at(124.0), at(147.0), at(149.0)], [0, 0, 0, 1]);
        assert_eq!([at(172.0), at(245.0), at(247.0), at(9000.0)], [1, 1, 2, 3]);
        assert_eq!(nearest(&[], 100.0, 48.0, 500.0), 0);
    }

    #[test]
    fn a_program_is_dragged_and_keeps_its_place() {
        for edge in Edge::ALL {
            for by_finger in [false, true] {
                let _folder = Folder::new(&format!("carry-{edge:?}-{by_finger}"));
                let mut hand = Hand::new(shell(edge));
                hand.by_finger = by_finger;
                assert_eq!(row(&hand.shell), USUAL);
                // With both of its windows, to the end of those that are always there and never behind others.
                hand.drag(1, 7);
                assert_eq!(row(&hand.shell), "a c d b1 b3 x2 y4 z5", "{edge:?}");
                assert_eq!(hand.shell.pins, ["a", "gone", "c", "d", "b"]);
                assert_eq!(choices::pins(), hand.shell.pins);
                hand.drag(2, 0);
                assert_eq!(choices::pins(), ["d", "a", "gone", "c", "b"]);
                assert!(hand.shell.wishes.is_empty() && hand.shell.starting.is_empty());
            }
        }
    }

    #[test]
    fn open_windows_change_places_for_this_session() {
        let _folder = Folder::new("carry-windows");
        let mut hand = Hand::new(shell(Edge::Bottom));
        hand.drag(7, 0);
        assert_eq!(row(&hand.shell), "a b1 b3 c d z5 x2 y4");
        hand.drag(5, 6);
        assert_eq!(row(&hand.shell), "a b1 b3 c d x2 z5 y4");
        assert!(kept("bar").is_none());
        // One that is closed is forgotten, and a new one stands at the end.
        hand.shell.windows.retain(|window| window.number != 5);
        hand.shell.windows.push(Window { number: 6, app: "n".to_string(), ..Default::default() });
        assert_eq!(row(&hand.shell), "a b1 b3 c d x2 y4 n6");
    }

    #[test]
    fn from_right_to_left_it_is_the_other_way_round() {
        let _folder = Folder::new("carry-mirrored");
        let mut shell = shell(Edge::Bottom);
        shell.language = Language::new(2);
        let mut hand = Hand::new(shell);
        assert!(hand.place(0).x > hand.place(1).x);
        hand.drag(0, 4);
        assert_eq!(row(&hand.shell), "b1 b3 c d a x2 y4 z5");
    }

    #[test]
    fn a_short_movement_is_a_click() {
        let mut hand = Hand::new(shell(Edge::Bottom));
        let at = hand.place(1) + vec2(5.0, 3.0);
        hand.down(1);
        hand.go(at);
        assert!(hand.shell.carrying().is_none());
        hand.up(at);
        assert!(matches!(hand.shell.wishes[..], [Wish::Activate(1)]));
        assert_eq!(row(&hand.shell), USUAL);
    }

    #[test]
    fn it_goes_back_with_escape_and_beside_the_bar() {
        let _folder = Folder::new("carry-back");
        for edge in Edge::ALL {
            let mut hand = Hand::new(shell(edge));
            let to = hand.place(4);
            let area = Rect::from_center_size(to, Vec2::ZERO).expand(300.0);
            let away = if edge.is_upright() { vec2(area.max.x, to.y) } else { vec2(to.x, area.min.y) };
            hand.down(0);
            hand.go(to);
            assert_eq!(hand.shell.carrying(), Some(hand.shell.bar_here()));
            hand.go(away);
            hand.up(away);
            // The button is still down when the key comes, and is let go where it was pressed.
            hand.down(0);
            hand.go(to);
            assert!(hand.shell.step_back() && !hand.shell.step_back());
            assert!(hand.shell.carrying().is_none());
            let from = hand.place(0);
            hand.go(from);
            hand.up(from);
            // The compositor takes the finger or the button away.
            hand.down(0);
            hand.go(to);
            hand.step(Event::Focus(false));
            assert_eq!((row(&hand.shell).as_str(), hand.shell.pins.len()), (USUAL, 5));
            assert!(hand.shell.wishes.is_empty() && hand.shell.starting.is_empty());
            assert!(hand.shell.bars.carried.is_none() && kept("bar").is_none());
        }
    }

    #[test]
    fn the_arrow_keys_move_the_program_that_has_the_keyboard() {
        use alovira::input::Modifiers;
        let _folder = Folder::new("carry-keys");
        for edge in [Edge::Bottom, Edge::Left] {
            let mut hand = Hand::new(shell(edge));
            let [back, on] = if edge.is_upright() { [Key::Up, Key::Down] } else { [Key::Left, Key::Right] };
            // By the two buttons at the start, "a" and both windows of "b" to "c".
            for _ in 0..6 {
                hand.step(Event::Key(Key::Tab));
            }
            hand.step(Event::Modifiers(Modifiers { ctrl: true, ..Modifiers::default() }));
            hand.step(Event::Key(on));
            assert_eq!(row(&hand.shell), "a b1 b3 d c x2 y4 z5", "{edge:?}");
            for _ in 0..5 {
                hand.step(Event::Key(back));
            }
            assert_eq!(choices::pins(), ["c", "a", "gone", "b", "d"]);
        }
    }

    #[test]
    fn what_goes_away_meanwhile_does_no_harm() {
        let _folder = Folder::new("carry-gone");
        let mut hand = Hand::new(shell(Edge::Bottom));
        let to = hand.place(5);
        hand.down(7);
        hand.go(to);
        hand.shell.windows.clear();
        hand.up(to);
        assert_eq!((row(&hand.shell).as_str(), hand.shell.bars.order.len()), ("a b c d", 0));
        let mut hand = Hand::new(shell(Edge::Bottom));
        let to = hand.place(4);
        hand.down(0);
        hand.go(to);
        hand.shell.apps.retain(|app| app.id != "a");
        hand.up(to);
        assert_eq!(hand.shell.pins, ["a", "gone", "b", "c", "d"]);
        assert!(hand.shell.bars.carried.is_none());
    }

    #[test]
    fn a_broken_file_is_read_and_sorted() {
        let folder = Folder::new("carry-broken");
        std::fs::create_dir_all(&folder.0).unwrap();
        let file = folder.0.join("bar");
        std::fs::write(&file, "\n  c \nc\n\u{1}..//\n\n a\nc\nb").unwrap();
        let mut shell = shell(Edge::Bottom);
        shell.pins = choices::pins();
        let mut hand = Hand::new(shell);
        assert_eq!(row(&hand.shell), "c a b1 b3 d x2 y4 z5".replace(" d", ""));
        hand.drag(0, 3);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "\u{1}..//\na\nb\nc\n");
        // What is no text at all counts as no choice.
        std::fs::write(&file, [0xff, 0xfe, 0x00]).unwrap();
        assert!(choices::pins().len() > 3);
    }

    #[test]
    fn the_menu_moves_a_program_where_there_is_a_place() {
        let _folder = Folder::new("carry-menu");
        let mut shell = shell(Edge::Bottom);
        let app = |shell: &Shell, id: &str| shell.apps.iter().find(|app| app.id == id).unwrap().clone();
        let (a, d) = (app(&shell, "a"), app(&shell, "d"));
        let can = |shell: &Shell, app: &App, window| {
            [shell.can_step(app, window, false), shell.can_step(app, window, true)]
        };
        assert_eq!([can(&shell, &a, None), can(&shell, &d, None)], [[false, true], [true, false]]);
        shell.step_on_bar(&a, None, true);
        assert_eq!(choices::pins(), ["gone", "b", "a", "c", "d"]);
        let x = App::unknown("x", "x", None);
        assert_eq!([can(&shell, &x, Some(2)), can(&shell, &x, None)], [[false, true], [false, false]]);
        shell.step_on_bar(&x, Some(2), true);
        assert_eq!(row(&shell), "b1 b3 a c d y4 x2 z5");
        // From right to left the first one stands at the right.
        shell.language = Language::new(2);
        assert_eq!(can(&shell, &d, None), [false, true]);
        shell.bars.from = Edge::Left;
        assert_eq!(can(&shell, &a, None), [false, false]);
    }
}
