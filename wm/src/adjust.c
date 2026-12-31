#include "adjust.h"

#include <wayland-server-core.h>
#include <wlr/util/box.h>

#include "desk.h"
#include "screen.h"
#include "server.h"
#include "window.h"
#include "windows.h"

enum { STEP = 16 };

static struct {
	struct window *window; // or NULL while nobody does it
	enum adjust what;
	struct wlr_box from;
	bool maximized; // it was, before
	uint32_t side;
	struct wl_listener change;
	struct wl_listener hidden;
} work;

static struct window *forget(void) {
	struct window *window = work.window;
	if (window != NULL) {
		wl_list_remove(&work.change.link);
		wl_list_remove(&work.hidden.link);
	}
	work.window = NULL;
	return window;
}

bool adjust_is_on(void) {
	return work.window != NULL;
}

void adjust_end(void) {
	struct window *window = forget();
	if (window != NULL && !window_fills(window)) {
		windows_settle(window);
	}
}

// Somebody uses another window, or this one has got a place in some other way.
static void on_change(struct wl_listener *listener, void *data) {
	if (!work.window->active || window_fills(work.window)) {
		adjust_end();
	}
}

static void on_hidden(struct wl_listener *listener, void *data) {
	forget();
}

void adjust_begin(struct window *window, enum adjust what) {
	adjust_end();
	const struct limits limits = window->kind->limits(window);
	const bool one_size = limits.most_width > 0 && limits.most_width <= limits.least_width && limits.most_height > 0 &&
		limits.most_height <= limits.least_height;
	const bool held = window->carried || window->resized;
	if (!window->active || held || window->fullscreen || window->tile.on || (what == ADJUST_SIZE && one_size)) {
		return;
	}
	work.maximized = window->maximized;
	work.side = window->side;
	if (window_fills(window)) {
		windows_snap(window, 0, NULL);
	}
	if (what == ADJUST_SIZE) {
		desk_roll(window, false);
	}
	work.window = window;
	work.what = what;
	work.from = window->wanted;
	work.change.notify = on_change;
	wl_signal_add(&window->events.change, &work.change);
	work.hidden.notify = on_hidden;
	wl_signal_add(&window->events.hidden, &work.hidden);
}

static void change(int across, int down) {
	struct window *window = work.window;
	struct wlr_box box = window->wanted;
	if (work.what == ADJUST_PLACE) {
		box.x += across;
		box.y += down;
		box = windows_reachable(window, box);
	} else {
		box.width += across;
		box.height += down;
		box = window_within_limits(window, box, 0);
	}
	window_place(window, box);
}

static void take_back(void) {
	struct window *window = forget();
	window_place(window, work.from);
	if (work.maximized) {
		windows_maximize(window, true);
	} else if (work.side != 0) {
		windows_snap(window, work.side, NULL);
	}
}

bool adjust_press(xkb_keysym_t sign, bool fine, bool with_others) {
	if (work.window == NULL) {
		return false;
	}
	if (with_others) {
		adjust_end();
		return false;
	}
	const int step = fine ? 1 : STEP;
	switch (sign) {
	case XKB_KEY_Left:
		change(-step, 0);
		break;
	case XKB_KEY_Right:
		change(step, 0);
		break;
	case XKB_KEY_Up:
		change(0, -step);
		break;
	case XKB_KEY_Down:
		change(0, step);
		break;
	case XKB_KEY_Return:
	case XKB_KEY_KP_Enter:
	case XKB_KEY_space:
		adjust_end();
		break;
	case XKB_KEY_Escape:
		take_back();
		break;
	default:
		break;
	}
	return true;
}
