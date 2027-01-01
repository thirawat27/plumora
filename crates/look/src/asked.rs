//! Does what a program asks for beside its pictures: a popup, and files that are copied or carried.

use alovira::Vec2;
use alovira::input::{Event as Input, Touch};
use plumora_surface::{Area, Client, Layer, LayerId};

use crate::desktop::Desktop;
use crate::program::{Ask, Program};
use crate::shown::{Of, Shown};
use crate::window::Popup;

/// Of a layer, or else of the window.
pub(crate) fn id_of(all: &[Shown], layer: Option<&Layer>) -> Option<LayerId> {
    all.iter()
        .find(|shown| match (&shown.of, layer) {
            (Of::Layer(known), Some(layer)) => known.is_same(layer),
            (Of::Window(_), None) => true,
            _ => false,
        })
        .map(|shown| shown.id)
}

/// Opens, moves or closes the popup as the program wants it. Says whether one has gone: what is behind it may only have
/// waited for that.
pub(crate) fn follow_popup(
    all: &mut Vec<Shown>,
    desktop: &Desktop,
    client: &mut Client,
    program: &mut impl Program,
) -> bool {
    let wanted = program.popup();
    let place = all.iter().position(|shown| matches!(shown.of, Of::Popup(_)));
    let known = place.and_then(|place| match &all[place].of {
        Of::Popup(popup) => Some(popup),
        _ => None,
    });
    if known == wanted.as_ref() {
        return false;
    }
    let mut is_closed = false;
    let there = wanted.as_ref().and_then(|popup| {
        let zoom = popup.on.as_ref().map_or(1.0, |on| program.zoom(on, desktop));
        let (min, max) = (popup.around.min * zoom, popup.around.max * zoom);
        let (x, y) = (min.x.round() as i32, min.y.round() as i32);
        let around = Area::new(x, y, max.x.round() as i32 - x, max.y.round() as i32 - y);
        let Popup { side, size, takes_clicks, .. } = *popup;
        Some(plumora_surface::Popup { on: id_of(all, popup.on.as_ref())?, around, side, size, takes_clicks })
    });
    let is_beside = |known: &Popup, wanted: &Popup| {
        known.on == wanted.on && known.side == wanted.side && known.takes_clicks == wanted.takes_clicks
    };
    if let (Some(place), Some(known), Some(wanted), Some(there)) = (place, known, &wanted, &there)
        && is_beside(known, wanted)
        && client.change_popup(all[place].id, there)
    {
        all[place].of = Of::Popup(wanted.clone());
        return false;
    }
    if let Some(place) = place {
        let id = all.remove(place).id;
        client.close(id);
        is_closed = true;
    }
    match wanted.zip(there).and_then(|(popup, there)| Some((popup, client.open_popup(&there)?))) {
        Some((popup, id)) => all.push(Shown::new(Of::Popup(popup), id)),
        None => program.popup_closed(),
    }
    is_closed
}

/// What only the window manager can do. It comes from what is `shown`.
pub(crate) fn do_asked(client: &mut Client, shown: &mut Shown, ask: Option<Ask>) {
    match ask {
        Some(Ask::Copy(files)) => client.copy_files(files),
        Some(Ask::Cut(files)) => client.cut_files(files),
        Some(Ask::EndCut) => client.end_cut(),
        Some(Ask::CopyText(text)) => client.copy(&text),
        Some(Ask::Paste) => client.paste_files(shown.id),
        Some(Ask::Carry(carried)) => {
            if client.carry(shown.id, carried)
                && let Some(view) = &mut shown.view
            {
                // As with a window that moves.
                view.ui.event(Input::Touch(Touch::Canceled, Vec2::ZERO));
                view.ui.event(Input::PointerUp);
            }
        }
        None => {}
    }
}
