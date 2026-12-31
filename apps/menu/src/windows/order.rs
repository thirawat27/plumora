//! What has to be done so that a window gets a workspace of its own between two others.

use plumora_look::surface::{Window, WindowId};

/// Which window goes to which workspace, one after the other. The new workspace is already there as the last one, and
/// `at` is the number that it is to have.
pub fn make_room(windows: &[&Window], pulled: WindowId, at: u32) -> Vec<(WindowId, u32)> {
    // Those that are on all workspaces do not belong to any of them.
    let moves = |window: &&&Window| window.id != pulled && window.space >= at && !window.everywhere && !window.aside;
    let mut all: Vec<(WindowId, u32)> =
        windows.iter().filter(moves).map(|window| (window.id, window.space + 1)).collect();
    all.sort_by_key(|(_, space)| std::cmp::Reverse(*space));
    all.push((pulled, at));
    all
}

#[cfg(test)]
mod tests {
    use plumora_look::surface::{Window, WindowId};

    use super::make_room;

    #[test]
    fn the_others_go_on_by_one() {
        let window = |id, space| Window { id: WindowId(id), space, ..Window::default() };
        let mut all = [window(1, 1), window(2, 2), window(3, 3), window(4, 2), window(5, 3)];
        let of = |all: &[Window], pulled, at| {
            let told = make_room(&all.iter().collect::<Vec<_>>(), WindowId(pulled), at);
            told.into_iter().map(|(window, space)| (window.0, space)).collect::<Vec<_>>()
        };
        assert_eq!(of(&all, 1, 2), [(3, 4), (5, 4), (2, 3), (4, 3), (1, 2)]);
        assert_eq!(of(&all, 3, 1), [(5, 4), (2, 3), (4, 3), (1, 2), (3, 1)]);
        assert_eq!(of(&all, 2, 4), [(2, 4)]);
        all[2].everywhere = true;
        all[4].aside = true;
        assert_eq!(of(&all, 2, 3), [(2, 3)]);
    }
}
