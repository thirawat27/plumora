//! The views for a screen reader, and the bar for the keyboard. Each view on the screen has a tree of its own
//! while a screen reader is there, and none otherwise.

use super::*;
use crate::access::{request, tree};
use crate::shell::told::{self, Ends, Part, focus_of, is_told};
use accesskit::{ActionHandler, ActionRequest, ActivationHandler, DeactivationHandler, TreeUpdate};
use accesskit_unix::Adapter;
use alovira::access::AccessRequest;
use alovira::input::{Key, Modifiers};
use std::sync::{Arc, Mutex, MutexGuard};

/// The news of a view come so long after it, because nobody hears what is there from the start.
const NEWS: Duration = Duration::from_millis(120);

type Last = Arc<Mutex<TreeUpdate>>;

fn open(last: &Last) -> MutexGuard<'_, TreeUpdate> {
    last.lock().unwrap_or_else(|error| error.into_inner())
}

/// What a screen reader knows of a view.
pub(super) struct Reading {
    adapter: Adapter,
    last: Last,
    ids: HashMap<u64, (Id, Option<Ends>)>,
    has_keyboard: bool,
}

/// Where the keyboard is.
#[derive(Default)]
pub(super) struct Reach {
    pub(super) at: Option<Spot>,
    /// The bar that has it, after the key for that.
    pub(super) bar: Option<Spot>,
    has_shift: bool,
    /// Whether Windows and Alt are held.
    has_both: bool,
    /// Whether the views were told to a screen reader the last time.
    was_read: bool,
    /// The number of the last news.
    said: Option<u64>,
}

/// Gives the tree to the thread that talks with the screen reader.
struct Give(Last);
struct Ask {
    spot: Spot,
    teller: crate::worker::Teller,
}
struct Nothing;

impl ActivationHandler for Give {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        Some(open(&self.0).clone())
    }
}

impl ActionHandler for Ask {
    fn do_action(&mut self, asked: ActionRequest) {
        let spot = self.spot;
        if let Some((part, what)) = request(asked) {
            self.teller.tell(move |shell| shell.reader.asked.push(((spot.view, spot.screen), part, what)));
        }
    }
}

impl DeactivationHandler for Nothing {
    fn deactivate_accessibility(&mut self) {}
}

/// Before a view is drawn: what the keys and the screen reader want from its parts.
pub(super) fn prepare(
    ctx: &mut Context,
    shell: &mut Shell,
    spot: Spot,
    reading: Option<&Reading>,
    leaving: bool,
) {
    ctx.set_accessibility(shell.reader.is_on && is_told(spot.view) && !leaving);
    told::hand_over(ctx);
    let own = |asked: &mut ((View, u32), u64, _)| asked.0 == (spot.view, spot.screen);
    for (_, part, what) in shell.reader.asked.extract_if(.., own) {
        if let Some((id, ends)) = reading.and_then(|reading| reading.ids.get(&part)) {
            let what = match (what, ends) {
                (AccessRequest::SetNumber(number), Some(ends)) => {
                    AccessRequest::SetNumber(ends.place(number))
                }
                (what, _) => what,
            };
            ctx.access_request(*id, what);
        }
    }
}

/// What a view has told while it was drawn.
pub(super) type Told = (Vec<Part>, Option<Id>);

/// Gives it to the screen reader. Returns when the view has to be drawn again for its news.
pub(super) fn show(
    reading: &mut Option<Reading>,
    spot: Spot,
    shell: &Shell,
    (mut parts, focus): Told,
    (size, scale): ((u32, u32), f32),
    at: Option<Spot>,
) -> Option<Duration> {
    if shell.reader.speaker == Some(spot.screen)
        && spot.view == View::Bar
        && let Some((number, text)) = shell.news()
    {
        parts.push(told::news(number, text));
    }
    let size = vec2(size.0 as f32, size.1 as f32) / scale;
    let focus = focus_of(&parts, focus, spot.view);
    let is_new = reading.is_none();
    let next = tree(&shell.name_of_view(spot.view), size, scale, &parts, focus, !is_new);
    let known = reading.get_or_insert_with(|| {
        let last = Arc::new(Mutex::new(next.clone()));
        let ask = Ask { spot, teller: shell.worker.teller() };
        let adapter = Adapter::new(Give(last.clone()), ask, Nothing);
        Reading { adapter, last, ids: HashMap::new(), has_keyboard: false }
    });
    known.ids = parts.iter().map(|part| (part.node.id.value(), (part.node.id, part.ends))).collect();
    let is_other = std::mem::replace(&mut *open(&known.last), next.clone()) != next;
    if is_other {
        known.adapter.update_if_active(|| next);
    }
    known.follow(at == Some(spot));
    (is_new && parts.iter().any(|part| part.is_news)).then_some(NEWS)
}

impl Reading {
    fn follow(&mut self, has_keyboard: bool) {
        if std::mem::replace(&mut self.has_keyboard, has_keyboard) != has_keyboard {
            self.adapter.update_window_focus_state(has_keyboard);
        }
    }
}

impl Desktop {
    /// The keyboard has come to a view, or has left it.
    pub(super) fn reach(&mut self, spot: Option<Spot>) {
        self.reach.at = spot;
        for pane in &mut self.panes {
            if let Some(reading) = &mut pane.reading {
                reading.follow(Some(pane.spot) == spot);
            }
        }
        if self.reach.bar.is_some() && spot != self.reach.bar {
            self.shell.is_in_bar = false;
        }
    }

    pub(super) fn hold_modifiers(&mut self, held: u32) {
        const BOTH: u32 = 1 << 3 | 1 << 6;
        self.reach.has_shift = held & 1 != 0;
        self.reach.has_both = held & BOTH == BOTH;
    }

    /// The Tab key goes back with Shift. Other keys do not hear of Shift, with which some fields would mark
    /// what is written.
    pub(super) fn tell_tab(&mut self) {
        let shift = |shift| Event::Modifiers(Modifiers { shift, ..Default::default() });
        let has_shift = self.reach.has_shift;
        self.tell_open(shift(has_shift));
        self.tell_open(Event::Key(Key::Tab));
        if has_shift {
            self.tell_open(shift(false));
        }
    }

    /// The key for what something offers, which a click with the other button also shows.
    pub(super) fn press_menu(&mut self) {
        let Some(spot) = self.keyboard_spot() else { return };
        let pane = self.panes.iter_mut().find(|pane| pane.spot == spot);
        if let Some(pane) = pane
            && let Some(ui) = pane.canvas.as_mut().and_then(|canvas| canvas.ui.as_mut())
        {
            told::press_menu(&mut ui.ctx);
            pane.due = Some(Instant::now());
        }
    }

    pub(super) fn is_reader_key(&self) -> bool {
        self.reach.has_both
    }

    pub(super) fn is_shifted(&self) -> bool {
        self.reach.has_shift
    }

    /// The view that hears the keys, if it is not the one with the icons.
    pub(super) fn keyboard_spot(&self) -> Option<Spot> {
        self.shell.open.map(Spot::from).or(self.reach.bar)
    }

    /// Gives the keyboard to the bar and takes it back, and lets the views be read or not.
    pub(super) fn follow_reader(&mut self) {
        let is_on = self.shell.reader.is_on;
        if std::mem::replace(&mut self.reach.was_read, is_on) != is_on {
            for pane in self.panes.iter_mut().filter(|pane| is_told(pane.spot.view)) {
                pane.reading = None;
                pane.due = Some(Instant::now());
            }
        }
        if !is_on {
            self.shell.reader.asked.clear();
        }
        // Only one of the bars says the news, or they would come twice.
        self.shell.reader.speaker =
            self.panes.iter().find(|pane| pane.spot.view == View::Bar).map(|pane| pane.spot.screen);
        let number = self.shell.reader.news.as_ref().map(|(number, ..)| *number);
        if std::mem::replace(&mut self.reach.said, number) != number {
            self.redraw(|view| view == View::Bar);
        }
        for pane in self.panes.iter_mut().filter(|pane| pane.leaving) {
            pane.reading = None;
        }
        // One for a view that is gone would wait for ever.
        let panes = &mut self.panes;
        self.shell.reader.asked.retain(|((view, screen), ..)| {
            let pane = panes.iter_mut().find(|pane| (pane.spot.view, pane.spot.screen) == (*view, *screen));
            pane.is_some_and(|pane| {
                pane.due = Some(Instant::now());
                !pane.leaving
            })
        });

        self.shell.is_in_bar &= self.shell.open.is_none();
        let is_bar = |pane: &&Pane| pane.spot.view == View::Bar;
        let here = self.popup_screen();
        let used = self.panes.iter().filter(is_bar).find(|pane| Some(pane.spot.screen) == here);
        let wanted = used.or(self.panes.iter().find(is_bar)).map(|pane| pane.spot);
        let wanted = self.reach.bar.or(wanted).filter(|_| self.shell.is_in_bar);
        if wanted == self.reach.bar {
            return;
        }
        let before = std::mem::replace(&mut self.reach.bar, wanted);
        for pane in
            self.panes.iter_mut().filter(|pane| Some(pane.spot) == before || Some(pane.spot) == wanted)
        {
            let has_keys = Some(pane.spot) == wanted;
            let keys = if has_keys { KeyboardInteractivity::Exclusive } else { KeyboardInteractivity::None };
            pane.layer.set_keyboard_interactivity(keys);
            pane.surface.commit();
            if let Some(reading) = pane.reading.as_mut().filter(|_| !has_keys) {
                // Or the bar as a whole would be read out on the way out of it.
                reading.follow(false);
            }
            if let Some(ui) = pane.canvas.as_mut().and_then(|canvas| canvas.ui.as_mut()) {
                ui.ctx.set_focus(None);
            }
            if has_keys {
                // The first button of the bar.
                pane.events.push(Event::Key(Key::Tab));
            }
            pane.due = Some(Instant::now());
        }
    }
}
