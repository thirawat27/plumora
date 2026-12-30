//! How the views come and go.

use super::*;
use alovira::context::Order;
use alovira::geometry::Corners;
use alovira::paint::{Glass, Outline};
use std::time::Instant;

/// How long the sign of a program that starts moves, if no window comes.
const PATIENCE: Duration = Duration::from_secs(4);

/// How many seconds the hop of a program that starts takes.
const HOP: f32 = std::f32::consts::PI / HOPS;

/// How fast it hops.
const HOPS: f32 = 5.5;

const ROOM: &str = "room of a view";

/// The room that a view has. While it comes, what is drawn is smaller than that, and the window seen from
/// there larger: a view that was laid out for it would move inside of itself with every picture.
pub(super) fn room(ui: &mut Ui) -> Rect {
    let whole = ui.ctx.screen();
    ui.ctx.try_get(Id::new(ROOM)).unwrap_or(whole)
}

const SOLID: &str = "how solid panels are";

/// Draws things less solid, with the [`panel`]s among them.
pub(super) fn faded<R>(ui: &mut Ui, solid: f32, draw: impl FnOnce(&mut Ui) -> R) -> R {
    // Alovira ends when the first picture of a new size is empty, so that something is always there.
    let solid = solid.clamp(0.002, 1.0);
    let before = ui.ctx.try_get(Id::new(SOLID)).unwrap_or(1.0_f32);
    ui.ctx.set(Id::new(SOLID), before * solid);
    let result = ui.faded(solid, draw);
    ui.ctx.set(Id::new(SOLID), before);
    result
}

/// A panel of Alovira that fades with what is around it. Its own lies on another layer, which stays solid.
pub(super) fn panel<R>(
    ui: &mut Ui,
    name: impl std::hash::Hash,
    place: Rect,
    (corners, padding): (f32, Insets),
    content: impl FnOnce(&mut Ui) -> R,
) -> R {
    let solid = ui.ctx.try_get(Id::new(SOLID)).unwrap_or(1.0_f32);
    let id = Id::new("panel").with(name);
    let place = place.snap(ui.ctx.pixels_per_point());
    let material = ui.ctx.theme.thick;
    let surface = ui.ctx.theme.surface_of(&material.finish);
    ui.layer(Order::Bar, id, place.inset(padding), surface, |ui| {
        ui.interact(id, place, Sense::Hover);
        ui.faded(solid, |ui| {
            let glass = Glass::new(Outline::new(place, Corners::Smooth(corners)), material);
            ui.surface = ui.glass(id, glass, false);
            content(ui)
        })
    })
    .inner
}

impl Shell {
    /// Shows a view, also while it comes or goes. Says whether it is there; one that is gone can be
    /// taken away.
    pub fn show(&mut self, view: View, ui: &mut Ui, leaving: bool) -> bool {
        let (scale, way) = way_of(view, self.style.movement);
        let is_still = self.still
            || matches!(
                view,
                View::Wallpaper | View::Icons | View::Clock | View::Login | View::Popups | View::Thing(_)
            );
        let there = presence(ui, Id::new("presence"), !leaving, is_still);
        let screen = ui.ctx.screen();
        // The point that stays where it is, near what has opened the view.
        let side = match view {
            View::Start => 0.0,
            View::Quick => 1.0,
            _ => 0.5,
        };
        let side = if self.language.starts_right() { 1.0 - side } else { side };
        let height = if way > 0.0 { screen.max.y } else { screen.center().y };
        let fixed = vec2(screen.min.x + screen.width() * side, height);
        let scale = 1.0 - (1.0 - scale) * (1.0 - there);
        let shift = (fixed - ui.area().min) * (1.0 - scale) + vec2(0.0, way * (1.0 - there));
        let transform = Transform::scale(scale).around((0.0, 0.0)).shifted(shift);
        ui.ctx.set(Id::new(ROOM), screen);
        hold_pictures(ui);
        told::begin(ui);
        faded(ui, there, |ui| {
            if there == 1.0 || scale == 1.0 && shift == Vec2::ZERO {
                self.view(view, ui, there);
            } else {
                ui.transformed(transform, |ui| self.view(view, ui, there));
            }
        });
        told::end(ui);
        !leaving || there > 0.03
    }

    /// Starts a program and remembers it, so that its place on the bar can show that it comes.
    pub(super) fn begin(&mut self, app: &App) {
        self.begin_on(app, false);
    }

    /// The same on the second graphics card, if there is one and the person wants that.
    pub(super) fn begin_on(&mut self, app: &App, other_card: bool) {
        app.start_with(&self.card_for(app, other_card));
        self.menu.habits.start(&app.id);
        self.keep_habits();
        self.starting.retain(|(id, _)| *id != app.id);
        self.starting.push((app.id.clone(), Instant::now()));
    }

    /// What a key of the person starts, also on the fast graphics card.
    pub fn start_by_name(&mut self, id: &str, other_card: bool) {
        if let Some(app) = self.apps.iter().find(|app| app.id == id).cloned() {
            return self.begin_on(&app, other_card);
        }
        // It can have been installed since the programs were read.
        let id = id.to_string();
        self.read_apps_and(move |shell| {
            if let Some(app) = shell.apps.iter().find(|app| app.id == id).cloned() {
                shell.begin_on(&app, other_card);
            }
        });
    }

    /// The logo as a picture of 64 or 128 points: the bird of Undora OS, or one of its feathers where Plumora
    /// is alone.
    pub(super) fn logo_file(&self, size: u32) -> PathBuf {
        let name = if self.whole { "undora" } else { "plumora" };
        format!("/usr/share/plumora/logo/{name}-{size}.png").into()
    }

    /// The bird of the start menu looks at the pointer, and flies up when a timer has ended.
    pub(super) fn phoenix(&mut self, ui: &mut Ui, r: &Response, center: Vec2, logo: ImageId) {
        self.cheer.take_if(|since| since.elapsed() > PATIENCE || self.still);
        let is_awake = !self.still && (r.hovered || self.open == Some(View::Start));
        let turn = ui.ctx.animate(r.id.with("turn"), if is_awake { -0.2 } else { 0.0 }, Motion::BOUNCY);
        let size = if r.held {
            0.86
        } else if is_awake {
            1.14
        } else {
            1.0
        };
        let size = if self.still { 1.0 } else { ui.ctx.animate(r.id.with("size"), size, Motion::BOUNCY) };
        let (mut up, mut sway) = (0.0, 0.0);
        if let Some(since) = self.cheer {
            let time = since.elapsed().as_secs_f32();
            let rest = (1.0 - time / PATIENCE.as_secs_f32()).max(0.0);
            (up, sway) = ((time * 7.0).sin().abs() * 9.0 * rest, (time * 14.0).sin() * 0.3 * rest);
            ui.ctx.request_repaint();
        }
        let place = Rect::from_center_size(center - vec2(0.0, up), Vec2::splat(32.0));
        ui.at(Id::new("phoenix"), place, |ui| {
            ui.transformed(Transform::turn(turn + sway).scaled(size), |ui| {
                let place = ui.allocate(Vec2::splat(32.0));
                ui.painter().image(place, 0.0, logo);
            });
        });
    }

    /// The last window of a program was closed. It can rise again.
    pub fn ended(&mut self, window: &Window) {
        let app = self.app_of(window);
        if app.command.is_empty() || self.windows.iter().any(|other| app.owns(&other.app)) {
            return;
        }
        self.ashes.retain(|other| other.id != app.id);
        self.ashes.insert(0, app);
        self.ashes.truncate(6);
    }

    /// Starts the program that was closed last.
    pub fn rebirth(&mut self) {
        if let Some(app) = self.closed().into_iter().next() {
            self.ashes.retain(|other| other.id != app.id);
            self.begin(&app);
        }
    }

    fn closed(&self) -> Vec<App> {
        let open = |app: &App| self.windows.iter().any(|window| app.owns(&window.app));
        self.ashes.iter().filter(|app| !open(app)).cloned().collect()
    }

    /// What `show_ashes` needs, or nothing if everything is open.
    pub(super) fn ashes_width(&self, ui: &mut Ui) -> f32 {
        let closed = self.closed().len();
        if closed == 0 { 0.0 } else { self.ashes_title(ui) + 48.0 * closed as f32 + 8.0 }
    }

    fn ashes_title(&self, ui: &mut Ui) -> f32 {
        let style = TextStyle::new(13.0).max_lines(1);
        ui.ctx.text.layout(self.say(Word::JustClosed), &style, None).size.x.ceil() + 44.0
    }

    /// What was closed. Says whether one of it was chosen.
    pub(super) fn show_ashes(&mut self, ui: &mut Ui, row: Rect, ground: Color) -> bool {
        let ashes = self.closed();
        let style = TextStyle::new(13.0).max_lines(1);
        let title = self.say(Word::JustClosed);
        group(ui, row, title);
        let wide = self.ashes_title(ui);
        ui.painter().fill(row, Corners::Capsule, ground);
        rim(ui, row, Corners::Capsule, self.dark);
        let color = ui.surface.secondary();
        let sign = self.turn(row, rect(row.min.x + 14.0, row.min.y, 18.0, row.height()));
        let accent = ui.ctx.theme.accent;
        ui.painter().icon(sign.center(), 18.0, icons::FLAME, accent);
        let text = self.turn(row, rect(row.min.x + 36.0, row.min.y, wide - 40.0, row.height()));
        self.write(ui, text, title, style, color);
        let mut chosen = None;
        for (index, app) in ashes.iter().enumerate() {
            let left = row.min.x + wide + 48.0 * index as f32;
            let place = self.turn(row, rect(left, row.min.y + 4.0, 44.0, row.height() - 8.0));
            let r = spot(ui, ("ash", &app.id), place, false);
            named(ui, &r, &app.name);
            let icon = lively(ui, &r, Rect::from_center_size(place.center(), Vec2::splat(30.0)));
            show_icon(ui, icon, app);
            if r.clicked {
                chosen = Some(app.clone());
            }
        }
        let Some(app) = chosen else { return false };
        self.ashes.retain(|other| other.id != app.id);
        self.begin(&app);
        true
    }

    /// The wheel on the bar: the sound above its sign, else the workspaces.
    pub fn roll(&mut self, at: Vec2, distance: f32) {
        if self.turn_sign(at, distance) {
            return;
        }
        // One step of most wheels. A touchpad sends many small ones.
        const STEP: f32 = 15.0;
        if self.turned_by * distance < 0.0 {
            self.turned_by = 0.0;
        }
        self.turned_by += distance;
        if self.turned_by.abs() < STEP {
            return;
        }
        let is_up = self.turned_by > 0.0;
        self.turned_by = 0.0;
        if self.turn_over_extra(at, Some(if is_up { 1 } else { -1 })) {
            return;
        }
        if self.bars.sounds.get(&self.bar_here()).is_some_and(|place| place.contains(at)) {
            return run(&["plumora", if is_up { "louder" } else { "quieter" }]);
        }
        let spaces: Vec<&Space> = self.spaces_here().collect();
        let Some(now) = spaces.iter().position(|space| space.active) else { return };
        let next = if is_up { now.checked_sub(1) } else { Some(now + 1) };
        let next = next.filter(|next| *next < spaces.len());
        let around = if is_up { spaces.len() - 1 } else { 0 };
        let next = next.or((self.style.round && around != now).then_some(around));
        if let Some(space) = next.map(|next| spaces[next]) {
            self.wishes.push(Wish::Go(space.screen, space.number));
        }
    }

    /// The wheel was pressed: another window of the program.
    pub fn press_wheel(&mut self, at: Vec2) {
        if self.press_sign(at) || self.turn_over_extra(at, None) {
            return;
        }
        let app = self
            .places
            .get(&self.bar_here())
            .into_iter()
            .flatten()
            .find(|(place, _)| place.contains(at))
            .map(|(_, app)| app.clone());
        if let Some(app) = app.filter(|app| !app.command.is_empty()) {
            self.begin(&app);
        }
    }

    /// How far a program on the bar jumps up, and how solid it is, while it has no window yet.
    pub(super) fn jump(&mut self, ui: &mut Ui, id: Id, app: &App, has_window: bool) -> (f32, f32) {
        self.starting.retain(|(_, since)| since.elapsed() < PATIENCE);
        let since = self.starting.iter().find(|(id, _)| *id == app.id).map(|(_, since)| *since);
        let is_coming = since.is_some() && !has_window && !self.still;
        let strength = ui.ctx.animate(id.with("jump"), if is_coming { 1.0 } else { 0.0 }, Motion::SMOOTH);
        let Some(since) = since.filter(|_| strength > 0.01) else { return (0.0, 1.0) };
        ui.ctx.request_repaint();
        let (up, solid) = coming(self.style.movement, since.elapsed().as_secs_f32());
        (up * strength, 1.0 - (1.0 - solid) * strength)
    }
}

/// How far up a program is that started so many seconds ago, and how solid, for a kind of movement of the table. A
/// lively one hops until its window comes. Usually it hops once and then breathes, and a calm one only breathes.
fn coming(movement: usize, since: f32) -> (f32, f32) {
    let hop = (since * HOPS).sin().abs() * 7.0;
    let breath = |since: f32| 0.8 + 0.2 * (since * std::f32::consts::TAU / 1.4).cos();
    match movement {
        0 => (0.0, breath(since)),
        1 if since < HOP => (hop, 1.0),
        1 => (0.0, breath(since - HOP)),
        _ => (hop, 1.0),
    }
}

/// Goes from 0 to 1 when something appears, and back when it leaves.
pub(super) fn presence(ui: &mut Ui, id: Id, there: bool, is_still: bool) -> f32 {
    let target = if there { 1.0 } else { 0.0 };
    if is_still {
        return target;
    }
    let seen = id.with("seen");
    if !ui.ctx.get::<bool>(seen) {
        ui.ctx.set(seen, true);
        ui.ctx.request_repaint();
        return ui.ctx.animate(id, 0.0, Motion::SMOOTH);
    }
    ui.ctx.animate(id, target, if there { Motion::SMOOTH } else { Motion::SNAP })
}

/// A little larger below the pointer, and smaller while it is pressed.
pub(super) fn lively(ui: &mut Ui, r: &Response, place: Rect) -> Rect {
    let size = if r.held {
        0.88
    } else if r.hovered {
        1.12
    } else {
        1.0
    };
    let size = if ui.ctx.theme.reduce_motion {
        1.0
    } else {
        ui.ctx.animate(r.id.with("size"), size, Motion::BOUNCY)
    };
    Rect::from_center_size(place.center(), place.size() * size)
}

/// From how small and how far below a view comes, for a kind of movement of the table. A calm one only
/// appears; the keyboard on the screen always comes from its edge.
fn way_of(view: View, movement: usize) -> (f32, f32) {
    let (scale, way) = match view {
        View::Wallpaper | View::Icons | View::Clock | View::Login | View::Popups => (1.0, 0.0),
        View::Thing(_) => (1.0, 0.0),
        View::Bar => (1.0, 40.0),
        View::Overview => (1.0, 0.0),
        View::Card | View::Settings | View::Emoji | View::Sheet => (0.94, 0.0),
        View::Run | View::Clips | View::Page | View::Leave => (0.94, 0.0),
        View::Start | View::Quick | View::Choices | View::Peek | View::Level => (0.95, 12.0),
        View::Tray | View::Tip | View::Clicks | View::Extra => (0.95, 12.0),
        View::Board => (1.0, 40.0),
    };
    let far = [0.0, 1.0, 2.0][movement];
    (1.0 - (1.0 - scale) * far, if view == View::Board { way } else { way * far })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(id: &str) -> App {
        let mut app = App::unknown(id, id, None);
        app.command = vec!["true".to_string()];
        app
    }

    #[test]
    fn a_program_can_rise_when_its_last_window_is_gone() {
        let window = |number, app: &str| Window { number, app: app.to_string(), ..Default::default() };
        let mut shell = Shell { apps: vec![app("foot"), app("thunar")], ..Default::default() };
        shell.windows = vec![window(1, "foot")];
        shell.ended(&window(2, "foot"));
        assert!(shell.ashes.is_empty());
        shell.windows.clear();
        for ended in ["foot", "thunar", "foot", "no-such-program"] {
            shell.ended(&window(3, ended));
        }
        assert_eq!(shell.ashes.iter().map(|app| app.id.as_str()).collect::<Vec<_>>(), ["foot", "thunar"]);
    }

    #[test]
    fn a_program_that_starts_hops_once_and_then_breathes() {
        assert!((coming(1, HOP / 2.0).0 - 7.0).abs() < 0.01);
        for step in 0..400 {
            let since = step as f32 / 100.0;
            let (up, solid) = coming(1, since);
            assert!(since < HOP || up == 0.0, "{since}");
            assert!((0.6..=1.0).contains(&solid));
            // Without a hop where movements are calm, and as before where they are lively.
            assert_eq!(coming(0, since).0, 0.0);
            assert_eq!(coming(2, since), ((since * 5.5).sin().abs() * 7.0, 1.0));
        }
        // It is solid while it hops, and does not fade at once.
        assert_eq!(coming(1, HOP / 2.0).1, 1.0);
        assert_eq!(coming(1, HOP).1, 1.0);
    }

    #[test]
    fn the_wheel_goes_through_the_workspaces() {
        let space = |number| Space { number, active: number == 1, ..Default::default() };
        let mut shell = Shell { spaces: vec![space(1), space(2)], ..Default::default() };
        let went = |shell: &mut Shell| std::mem::take(&mut shell.wishes).len();
        let at = vec2(500.0, 20.0);
        shell.roll(at, -7.0);
        assert_eq!(went(&mut shell), 0);
        shell.roll(at, -8.0);
        assert_eq!(went(&mut shell), 1);
        // They go round: the last one comes before the first one.
        shell.roll(at, 15.0);
        assert!(matches!(shell.wishes[..], [Wish::Go(0, 2)]));
        shell.wishes.clear();
        // Else there is nothing before the first one, and another way starts again.
        shell.style.round = false;
        shell.roll(at, 15.0);
        shell.roll(at, -14.0);
        shell.roll(at, 14.0);
        assert_eq!(went(&mut shell), 0);
        // One alone never goes to itself.
        (shell.style.round, shell.spaces) = (true, vec![space(1)]);
        shell.roll(at, 15.0);
        shell.roll(at, -15.0);
        assert_eq!(went(&mut shell), 0);
    }

    #[test]
    fn a_calm_view_only_appears() {
        assert_eq!(way_of(View::Start, 0), (1.0, 0.0));
        assert_eq!(way_of(View::Start, 1), (0.95, 12.0));
        assert!(way_of(View::Start, 2).0 < 0.95 && way_of(View::Start, 2).1 > 12.0);
        assert_eq!(way_of(View::Board, 0), way_of(View::Board, 1));
    }

    /// Where all that has a name is, some time after a view has begun to come.
    fn places(shell: &mut Shell, ctx: &mut Context, view: View, time: f64) -> Vec<(Id, Rect)> {
        let (width, height) = match shell.size(view) {
            (0, height) => (1280, height.max(76)),
            size => size,
        };
        ctx.theme = theme(shell);
        let size = alovira::context::Viewport::new(vec2(width as f32, height as f32), 1.0);
        let output =
            ctx.run(size, time, Vec::new(), |ctx| Ui::root(ctx, |ui| _ = shell.show(view, ui, false)));
        output.access.unwrap_or_default().into_iter().map(|node| (node.id, node.rect)).collect()
    }

    #[test]
    fn a_view_comes_in_one_piece() {
        for (view, movement) in [
            (View::Start, 1),
            (View::Start, 2),
            (View::Quick, 1),
            (View::Settings, 1),
            (View::Emoji, 1),
            (View::Clips, 1),
        ] {
            let mut shell = Shell { language: Language::new(0), screen: (1280, 800), ..Default::default() };
            shell.open = Some(view);
            shell.style.movement = movement;
            // Without anything that was copied there is little to see.
            shell.clips.learn(super::super::clips::some(6));
            let mut ctx = Context::default();
            ctx.set_accessibility(true);
            let steps: Vec<_> =
                (0..240).map(|step| places(&mut shell, &mut ctx, view, step as f64 / 60.0)).collect();
            let there = steps.last().unwrap();
            assert!(there.len() > 5, "{view:?} has {}", there.len());
            let find = |all: &[(Id, Rect)], id| all.iter().find(|(known, _)| *known == id).map(|(_, r)| *r);
            let wide = there.iter().max_by(|a, b| a.1.width().total_cmp(&b.1.width())).unwrap();
            // The first picture is not seen yet.
            for (step, now) in steps.iter().enumerate().skip(1) {
                let first = find(now, wide.0).unwrap_or_else(|| panic!("{view:?} {movement} at {step}"));
                let scale = first.width() / wide.1.width();
                for (id, place) in now {
                    // Something that is new at the end has lost what it knew, such as its own movement.
                    let end = find(there, *id).unwrap_or_else(|| panic!("{view:?} {movement} at {step}"));
                    let wanted = first.min + (end.min - wide.1.min) * scale;
                    let away = (place.min - wanted).length().max((place.width() - end.width() * scale).abs());
                    assert!(
                        away < 0.2,
                        "{view:?} {movement} at {step}: {id:?} {place:?} is {away} beside its place"
                    );
                }
            }
        }
    }

    /// How solid the most solid thing of a view is, some time after it was asked for.
    fn solid(shell: &mut Shell, ctx: &mut Context, view: View, step: u32, leaving: bool) -> f32 {
        let (width, height) = shell.size(view);
        ctx.theme = theme(shell);
        let size = alovira::context::Viewport::new(vec2(width as f32, height as f32), 1.0);
        let output = ctx.run(size, f64::from(step) / 60.0, Vec::new(), |ctx| {
            Ui::root(ctx, |ui| _ = shell.show(view, ui, leaving))
        });
        output.draws.draws.iter().map(|draw| draw.opacity).fold(0.0, f32::max)
    }

    #[test]
    fn a_view_fades_with_its_ground() {
        for view in [View::Start, View::Quick, View::Settings, View::Emoji, View::Clips] {
            let mut shell = Shell { language: Language::new(0), screen: (1280, 800), ..Default::default() };
            shell.open = Some(view);
            let mut ctx = Context::default();
            let coming: Vec<f32> =
                (0..90).map(|step| solid(&mut shell, &mut ctx, view, step, false)).collect();
            assert!(coming[1] < 0.2 && coming[89] == 1.0, "{view:?}: {coming:?}");
            assert!(coming.iter().any(|solid| (0.3..0.7).contains(solid)), "{view:?}: {coming:?}");
            // A picture without anything in it is more than Alovira can bear in a new size.
            assert!(coming[0] > 0.0, "{view:?}");
            let going: Vec<f32> =
                (90..110).map(|step| solid(&mut shell, &mut ctx, view, step, true)).collect();
            assert!(going[19] < 0.1, "{view:?}: {going:?}");
        }
    }

    #[test]
    fn a_program_that_is_open_again_does_not_rise() {
        let mut shell = Shell { apps: vec![app("foot"), app("thunar")], ..Default::default() };
        shell.ashes = vec![app("foot"), app("thunar")];
        shell.windows = vec![Window { number: 1, app: "foot".to_string(), ..Default::default() }];
        shell.rebirth();
        assert_eq!(shell.ashes.iter().map(|app| app.id.as_str()).collect::<Vec<_>>(), ["foot"]);
    }
}
