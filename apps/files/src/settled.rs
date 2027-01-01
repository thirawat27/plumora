//! What somebody has chosen for all folders. It is kept in the settings, so every window has the same.

use plumora_look::Desktop;
use plumora_look::link::Act;
use plumora_look::settings::{
    FILES_HIDDEN, FILES_LIST, FILES_ORDER, FILES_PREVIEW, FILES_TURNED, Kind, Setting, Settings,
};

use crate::pane::View;

pub fn view(settings: &Settings) -> View {
    View {
        is_list: settings.get(&FILES_LIST),
        order: settings.get(&FILES_ORDER),
        is_turned: settings.get(&FILES_TURNED),
        shows_hidden: settings.get(&FILES_HIDDEN),
        has_preview: settings.get(&FILES_PREVIEW),
    }
}

pub fn set_view(view: View, desktop: &mut Desktop) {
    let old = self::view(&desktop.settings);
    keep(&FILES_LIST, (view.is_list, old.is_list), view.is_list.to_string(), desktop);
    keep(&FILES_ORDER, (view.order, old.order), FILES_ORDER.kind.name(&view.order).into(), desktop);
    keep(&FILES_TURNED, (view.is_turned, old.is_turned), view.is_turned.to_string(), desktop);
    keep(&FILES_HIDDEN, (view.shows_hidden, old.shows_hidden), view.shows_hidden.to_string(), desktop);
    keep(&FILES_PREVIEW, (view.has_preview, old.has_preview), view.has_preview.to_string(), desktop);
}

/// It counts at once, and without the daemon only as long as the window is open.
fn keep<K: Kind>(setting: &Setting<K>, (is, was): (K::Is, K::Is), word: String, desktop: &mut Desktop) {
    if is != was {
        desktop.settings.set(setting, &is);
        desktop.act(Act::Set { name: setting.name.into(), word });
    }
}
