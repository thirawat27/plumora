//! Which layers a screen reader hears, and what it says about them.

use alovira::Ui;
use plumora_words::Words;

use crate::access::{Readers, Seen};
use crate::shown::{Of, Shown};

/// Each layer has a listener as long as somebody wants to hear them.
pub(crate) fn follow(readers: &mut Option<Readers>, is_wanted: bool, all: &mut [Shown]) {
    if !is_wanted {
        if readers.take().is_some() {
            all.iter_mut().for_each(|shown| shown.listener = None);
        }
        return;
    }
    if readers.is_none() {
        *readers = Readers::new();
    }
    let Some(readers) = readers else { return };
    for shown in all.iter_mut().filter(|shown| shown.listener.is_none()) {
        shown.listener.insert(readers.listen(shown.id)).has_keys(shown.has_keys);
    }
}

/// Hands on what a reader asks for. Returns whether there was something.
pub(crate) fn hear(readers: &Readers, all: &mut [Shown]) -> bool {
    let Some(asked) = readers.asked() else { return false };
    for (id, widget, what) in asked {
        if let Some(view) = all.iter_mut().find(|shown| shown.id == id).and_then(|shown| shown.view.as_mut()) {
            view.ui.ctx.access_request(widget, what);
        }
    }
    true
}

pub(crate) fn seen_in(ui: &Ui<'_>) -> Seen {
    let nodes = ui.ctx.access_nodes().to_vec();
    Seen { title: String::new(), area: Some(ui.area()), nodes, focus: ui.ctx.focus() }
}

pub(crate) fn tell(shown: &mut Shown, words: &Words, seen: Seen, scale: f32) {
    let title = match &shown.of {
        Of::Window(window) => window.title.clone(),
        _ => words.say(shown.title()).to_string(),
    };
    if let Some(listener) = &mut shown.listener {
        listener.tell(&Seen { title, ..seen }, scale);
    }
}
