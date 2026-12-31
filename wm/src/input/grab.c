#include "input/grab.h"

#include <stdlib.h>
#include <wlr/types/wlr_cursor.h>
#include <wlr/types/wlr_seat.h>
#include <wlr/types/wlr_xcursor_manager.h>
#include <wlr/util/edges.h>

#include "base/server.h"
#include "input/cursor.h"
#include "window/frame.h"
#include "window/rearrange.h"
#include "window/snap.h"
#include "window/tabs.h"
#include "window/window.h"
#include "window/windows.h"

enum work {
	WORK_NONE,
	WORK_MOVE,
	WORK_RESIZE,
	WORK_TAB,
};

static struct {
	enum work work;
	struct window *window; // that is moved or resized
	double from_x, from_y; // where the pointer was then
	struct wlr_box from; // where the window was then
} grab;

static void work_on(double x, double y) {
	struct window *window = grab.window;
	int across = (int)(x - grab.from_x);
	int down = (int)(y - grab.from_y);
	struct wlr_box box = grab.from;
	if (grab.work == WORK_MOVE) {
		if (window->maximized || window->side != 0) {
			// It is taken off with the pointer still at the same part of its upper edge.
			if (abs(across) + abs(down) < 16) {
				return;
			}
			double part = (grab.from_x - box.x) / box.width;
			grab.from = window->before;
			grab.from.x = (int)(grab.from_x - part * window->before.width);
			grab.from.y = box.y;
			// A smaller window would end above the pointer.
			const double depth = grab.from_y - box.y;
			if (depth >= window->before.height) {
				grab.from.y = (int)(grab.from_y - depth * window->before.height / box.height);
			}
			window->before = grab.from;
			windows_snap(window, 0, NULL);
			return;
		}
		window_move(window, box.x + across, box.y + down);
		if (abs(across) + abs(down) >= 16) {
			snap_show(window, x, y);
		} else {
			snap_hide();
		}
		return;
	}
	if ((window->edges & WLR_EDGE_LEFT) != 0) {
		box.x += across;
		box.width -= across;
	} else if ((window->edges & WLR_EDGE_RIGHT) != 0) {
		box.width += across;
	}
	if ((window->edges & WLR_EDGE_TOP) != 0) {
		box.y += down;
		box.height -= down;
	} else if ((window->edges & WLR_EDGE_BOTTOM) != 0) {
		box.height += down;
	}
	window_place(window, window_within_limits(window, box, window->edges));
}

// A tab changes places with others along its title, and leaves them once it is far enough away.
static void pull_tab(double x, double y) {
	const double far = 24;
	struct window *window = grab.window;
	const struct wlr_box box = window_outside(window, window->box);
	if (y > box.y - far && y < window->box.y + far && x > box.x - far && x < box.x + box.width + far) {
		const struct window *other = frame_tab_at(window, x, y);
		if (other != NULL && other != window) {
			tabs_put(window, tabs_number(other));
		}
		return;
	}
	tabs_leave(window);
	grab.work = WORK_MOVE;
	grab.from = window->box;
	window->carried = true;
	work_on(x, y);
}

bool grab_moved(double x, double y) {
	if (grab.work == WORK_TAB) {
		pull_tab(x, y);
	} else if (grab.work != WORK_NONE) {
		work_on(x, y);
	}
	return grab.work != WORK_NONE;
}

bool grab_is_on(void) {
	return grab.work != WORK_NONE;
}

void grab_end(double x, double y) {
	struct window *window = grab.window;
	grab.window = NULL;
	if (grab.work == WORK_RESIZE) {
		window->resized = false;
		// The last size is on its way, or still has to be sent.
		window_place(window, window->wanted);
		window_tell(window);
		rearrange_resized(window);
	} else if (grab.work == WORK_MOVE) {
		window->carried = false;
		if (!snap_drop(window, x, y)) {
			windows_settle(window);
		}
		rearrange_let_go(window);
	}
	grab.work = WORK_NONE;
}

static void start_work(struct window *window, enum work work, const char *shape) {
	if (grab.work != WORK_NONE || window->fullscreen || window->fixed || !window->shown) {
		return;
	}
	grab.work = work;
	window->carried = work == WORK_MOVE;
	grab.window = window;
	grab.from = window->box;
	grab.from_x = window->server->cursor->x;
	grab.from_y = window->server->cursor->y;
	wlr_seat_pointer_notify_clear_focus(window->server->seat);
	cursor_show(window->server, shape);
}

void grab_move(struct window *window) {
	start_work(window, WORK_MOVE, "grabbing");
}

void grab_tab(struct window *window) {
	start_work(window, WORK_TAB, "default");
}

void grab_resize(struct window *window, uint32_t edges) {
	if (edges == 0 || window->maximized || window_is_rolled(window)) {
		return;
	}
	start_work(window, WORK_RESIZE, wlr_xcursor_get_resize_name(edges));
	if (grab.window == window) {
		window->side = 0;
		window->edges = edges;
		window->resized = true;
		window->wanted = window->box;
		window_tell(window);
	}
}

void grab_resize_nearest(struct window *window) {
	const struct wlr_cursor *cursor = window->server->cursor;
	const struct wlr_box *box = &window->box;
	const uint32_t edges = cursor->x < box->x + box->width / 2.0 ? WLR_EDGE_LEFT : WLR_EDGE_RIGHT;
	grab_resize(window, edges | (cursor->y < box->y + box->height / 2.0 ? WLR_EDGE_TOP : WLR_EDGE_BOTTOM));
}

void grab_let_go(struct window *window) {
	if (grab.window == window) {
		snap_hide();
		window->carried = false;
		window->resized = false;
		rearrange_let_go(window);
		grab.window = NULL;
		grab.work = WORK_NONE;
		wl_signal_emit_mutable(&window->server->events.let_go, NULL);
	}
}
