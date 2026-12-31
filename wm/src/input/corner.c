#include "input/corner.h"

#include <stdbool.h>
#include <wlr/types/wlr_cursor.h>
#include <wlr/types/wlr_output_layout.h>
#include <wlr/types/wlr_seat.h>

#include "base/server.h"
#include "input/grab.h"
#include "screen/screen.h"
#include "settings/settings.h"
#include "settings/trigger.h"
#include "window/frame.h"
#include "window/window.h"

enum {
	NEAR = 2, // points from both edges
	NOWHERE = -1,
};

static struct {
	struct server *server;
	struct wl_event_source *timer;
	int which; // the corner that the pointer is in, or NOWHERE
	const struct screen *screen; // of this one, only to compare it
	bool spent; // it does nothing more until the pointer has left
} parts;

static bool ends_at(double x, double y) {
	return wlr_output_layout_output_at(parts.server->layout, x, y) == NULL;
}

// Only where the pointer cannot go on: between two screens nobody rests in a corner on purpose.
static int corner_at(const struct screen *screen, double x, double y) {
	if (screen == NULL) {
		return NOWHERE;
	}
	const struct wlr_box box = screens_box(parts.server, screen);
	const bool left = x < box.x + NEAR, right = x >= box.x + box.width - NEAR;
	const bool top = y < box.y + NEAR, bottom = y >= box.y + box.height - NEAR;
	if ((!left && !right) || (!top && !bottom) || !ends_at(left ? box.x - 1 : box.x + box.width, y) ||
			!ends_at(x, top ? box.y - 1 : box.y + box.height)) {
		return NOWHERE;
	}
	return top ? (left ? CORNER_TOP_LEFT : CORNER_TOP_RIGHT) : (left ? CORNER_BOTTOM_LEFT : CORNER_BOTTOM_RIGHT);
}

static bool is_busy(void) {
	const struct server *server = parts.server;
	return server->holder != NULL || server->locked || server->seat->pointer_state.button_count > 0 ||
		server->seat->drag != NULL ||
		grab_is_on() || frame_held() != NULL;
}

// A game or a film: there the pointer comes to a corner without anybody looking at it.
static bool is_covered(const struct screen *screen) {
	const struct window *window;
	wl_list_for_each(window, &parts.server->windows, link) {
		if (window->fullscreen && window->seen && window->space->screen == screen) {
			return true;
		}
	}
	return false;
}

static struct trigger trigger_of(int which) {
	return (struct trigger){.kind = TRIGGER_CORNER, .which = which};
}

static int on_rest(void *data) {
	const struct wlr_cursor *cursor = parts.server->cursor;
	const struct screen *screen = screens_at(parts.server, cursor->x, cursor->y);
	// Something else than a hand may have moved the pointer meanwhile.
	if (parts.which == NOWHERE || parts.spent || corner_at(screen, cursor->x, cursor->y) != parts.which) {
		return 0;
	}
	parts.spent = true;
	if (!is_busy() && !is_covered(screen)) {
		trigger_do(parts.server, trigger_of(parts.which));
	}
	return 0;
}

void corners_pointer(void) {
	const struct wlr_cursor *cursor = parts.server->cursor;
	const struct screen *screen = screens_at(parts.server, cursor->x, cursor->y);
	const int which = corner_at(screen, cursor->x, cursor->y);
	if (which != parts.which || (which != NOWHERE && screen != parts.screen)) {
		parts.which = which;
		parts.screen = screen;
		parts.spent = false;
		const int delay = settings()->corner_delay;
		const bool waits = which != NOWHERE && trigger_is_set(trigger_of(which));
		wl_event_source_timer_update(parts.timer, !waits ? 0 : delay > 0 ? delay : 1);
	}
}

void corners_button(void) {
	parts.spent = true;
}

void corners_start(struct server *server) {
	parts.server = server;
	parts.which = NOWHERE;
	parts.timer = wl_event_loop_add_timer(server->loop, on_rest, NULL);
}

void corners_finish(struct server *server) {
	wl_event_source_remove(parts.timer);
}
