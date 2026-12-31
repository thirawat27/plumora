#include "settings/deed.h"

#include <stdlib.h>

#include "base/server.h"
#include "programs/desktop.h"
#include "window/adjust.h"
#include "window/aside.h"
#include "window/desk.h"
#include "window/rearrange.h"
#include "window/snap.h"
#include "window/window.h"
#include "window/windows.h"

static bool changed(bool now, uint32_t change) {
	return change == CHANGE_OTHER ? !now : change == CHANGE_ON;
}

void deed_close(struct server *server, uint32_t value) {
	if (server->active != NULL) {
		server->active->kind->close(server->active);
	}
}

void deed_menu(struct server *server, uint32_t value) {
	if (server->active != NULL) {
		desktop_ask_menu(server->active, server->active->box.x, server->active->box.y);
	}
}

void deed_snap(struct server *server, uint32_t direction) {
	if (server->active != NULL) {
		snap_toward(server->active, direction);
	}
}

void deed_adjust(struct server *server, uint32_t what) {
	if (server->active != NULL) {
		adjust_begin(server->active, (enum adjust)what);
	}
}

void deed_roll(struct server *server, uint32_t rolled) {
	if (server->active != NULL) {
		desk_roll(server->active, rolled != 0);
	}
}

// What is either so or not

void deed_maximize(struct server *server, uint32_t change) {
	if (server->active != NULL) {
		windows_maximize(server->active, changed(server->active->maximized, change));
	}
}

void deed_fullscreen(struct server *server, uint32_t change) {
	if (server->active != NULL) {
		windows_fullscreen(server->active, changed(server->active->fullscreen, change), NULL);
	}
}

void deed_hide(struct server *server, uint32_t change) {
	if (server->active != NULL) {
		desk_minimize(server->active, changed(false, change));
	}
}

void deed_on_top(struct server *server, uint32_t change) {
	if (server->active != NULL) {
		desk_keep_on_top(server->active, changed(server->active->on_top, change));
	}
}

void deed_everywhere(struct server *server, uint32_t change) {
	if (server->active != NULL) {
		desk_keep_everywhere(server->active, changed(window_root(server->active)->everywhere, change));
	}
}

void deed_aside(struct server *server, uint32_t change) {
	if (server->active != NULL) {
		aside_put(server->active, changed(window_root(server->active)->aside, change));
	}
}

void deed_float(struct server *server, uint32_t change) {
	if (server->active != NULL && (change != CHANGE_OTHER || server->active->tile.on || server->active->tile.loose)) {
		rearrange_let_loose(server->active, changed(server->active->tile.loose, change));
	}
}

void deed_title(struct server *server, uint32_t change) {
	if (server->active != NULL) {
		const struct wlr_box outside = window_outside(server->active, server->active->box);
		windows_set_framed(server->active, changed(server->active->framed, change));
		windows_fit(server->active, outside);
	}
}

// Sizes and places

struct length {
	double value;
	bool percent;
};

// Returns what comes after it, or NULL when this is no length.
static const char *read_length(const char *text, struct length *length) {
	char *end;
	length->value = strtod(text, &end);
	if (end == text || length->value < -100000 || length->value > 100000) {
		return NULL;
	}
	length->percent = *end == '%';
	return end + (length->percent ? 1 : 0);
}

static bool read_two(const char *text, char between, struct length *one, struct length *other) {
	const char *rest = read_length(text, one);
	if (rest == NULL || *rest != between) {
		return false;
	}
	rest = read_length(rest + 1, other);
	return rest != NULL && *rest == '\0';
}

static int points(struct length length, int whole) {
	return (int)(length.percent ? length.value * whole / 100 : length.value);
}

// The one that is used, when its place is its own.
static struct window *free_window(struct server *server) {
	struct window *window = server->active;
	return window != NULL && window->space != NULL && !window_fills(window) ? window : NULL;
}

bool deed_can_size(const char *text) {
	struct length width, height;
	return read_two(text, 'x', &width, &height) && width.value > 0 && height.value > 0;
}

void deed_size(struct server *server, const char *text) {
	struct window *window = free_window(server);
	struct length width, height;
	if (window == NULL || !read_two(text, 'x', &width, &height)) {
		return;
	}
	const struct wlr_box room = window->space->screen->free;
	struct wlr_box box = window_outside(window, window->box);
	box.width = points(width, room.width);
	box.height = points(height, room.height);
	window_place(window, windows_reachable(window, window_within_limits(window, window_inside(window, box), 0)));
}

bool deed_can_place(const char *text) {
	struct length x, y;
	return read_two(text, ' ', &x, &y);
}

void deed_place(struct server *server, const char *text) {
	struct window *window = free_window(server);
	struct length x, y;
	if (window == NULL || !read_two(text, ' ', &x, &y)) {
		return;
	}
	const struct wlr_box room = window->space->screen->free;
	struct wlr_box box = window_outside(window, window->wanted);
	// 100% is at the other edge, and not beyond it.
	box.x = room.x + points(x, room.width - box.width);
	box.y = room.y + points(y, room.height - box.height);
	window_place(window, windows_reachable(window, window_inside(window, box)));
}

void deed_center(struct server *server, uint32_t value) {
	deed_place(server, "50% 50%");
}
