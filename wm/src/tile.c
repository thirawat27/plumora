#include "tile.h"

#include <math.h>
#include <stdlib.h>
#include <wlr/util/edges.h>
#include <wlr/util/log.h>

#include "desk.h"
#include "place.h"
#include "screen.h"
#include "server.h"
#include "window.h"
#include "windows.h"

static struct {
	struct server *server;
	struct wl_list all; // struct window.tile.link
	struct wl_event_source *soon; // or NULL when nothing has changed
	unsigned columns; // that there have been

	struct wl_listener window_shown;
	struct wl_listener spaces_change;
	struct wl_listener screen_free;
	struct wl_listener titles_change;
} parts;

static bool can_be_arranged(const struct window *window) {
	if (window->space == NULL || window->space->way == WAY_FREE || window->parent != NULL || window->on_top ||
			window->tile.loose) {
		return false;
	}
	const struct limits limits = window->kind->limits(window);
	return (limits.most_width == 0 || limits.most_width > limits.least_width) &&
		(limits.most_height == 0 || limits.most_height > limits.least_height);
}

// Those that are put away keep their places, but take no room.
static bool takes_room(const struct window *window, const struct space *space) {
	return window->space == space && !window->minimized && can_be_arranged(window);
}

static const struct window *root_of(const struct window *window) {
	while (window->parent != NULL) {
		window = window->parent;
	}
	return window;
}

// The one that was used last, itself or its dialog. It is seen in any case.
static const struct window *used_on(const struct space *space, const struct window *except) {
	const struct window *window;
	wl_list_for_each(window, &parts.server->windows, link) {
		const struct window *root = root_of(window);
		if (root != except && takes_room(root, space)) {
			return root;
		}
	}
	return NULL;
}

static bool is_on_another_screen(const struct space *space, const struct wlr_box *box) {
	struct screen *screen;
	wl_list_for_each(screen, &parts.server->screens, link) {
		const struct wlr_box its = screens_box(parts.server, screen);
		struct wlr_box both;
		if (screen != space->screen && wlr_box_intersection(&both, box, &its)) {
			return true;
		}
	}
	return false;
}

// Rows

static bool same_column(const struct window *one, const struct window *other) {
	return one->tile.column == other->tile.column;
}

static double width_of(const struct window *window) {
	const struct wlr_box room = window->space->screen->free;
	const double width = window->tile.width != 0 ? window->tile.width : place_usual_column(room);
	// Nothing in a row has to be narrower than it can be.
	const struct wlr_box least = window_within_limits(window, (struct wlr_box){0}, 0);
	return fmax(width, place_column(room, window_outside(window, least).width));
}

static int end_of_column(struct window *const windows[], int count, int first) {
	int end = first + 1;
	while (end < count && same_column(windows[end], windows[first])) {
		end++;
	}
	return end;
}

static void arrange_row(struct space *space, struct window *const windows[], int count) {
	const struct wlr_box room = space->screen->free;
	const struct window *used = used_on(space, NULL);
	double *widths = calloc((size_t)count, sizeof(*widths));
	struct wlr_box *boxes = calloc((size_t)count, sizeof(*boxes));
	int columns = 0, seen = 0;
	for (int first = 0; widths != NULL && boxes != NULL && first < count; columns++) {
		const int end = end_of_column(windows, count, first);
		for (int at = first; at < end; at++) {
			widths[columns] = fmax(widths[columns], width_of(windows[at]));
			seen = windows[at] == used ? columns : seen;
		}
		first = end;
	}
	if (columns > 0) {
		place_row(room, widths, columns, seen, &space->along, boxes);
	}
	for (int first = 0, column = 0; column < columns; column++) {
		const int end = end_of_column(windows, count, first);
		struct wlr_box both;
		// What does not fit any more hangs over the edge, but not onto the screen beside it.
		const bool waits = !wlr_box_intersection(&both, &boxes[column], &room) || is_on_another_screen(space, &boxes[column]);
		for (int at = first; at < end; at++) {
			const struct wlr_box box = place_in_column(boxes[column], at - first, end - first);
			windows_tile(windows[at], &box);
			desk_wait(windows[at], waits);
		}
		first = end;
	}
	free(widths);
	free(boxes);
}

// All ways

static void arrange_shared(const struct space *space, struct window *const windows[], int count) {
	struct wlr_box *boxes = calloc((size_t)count, sizeof(*boxes));
	if (boxes == NULL) {
		return;
	}
	place_share(space->screen->free, space->way, space->first != 0 ? space->first : 0.5, boxes, count);
	for (int at = 0; at < count; at++) {
		windows_tile(windows[at], &boxes[at]);
		desk_wait(windows[at], false);
	}
	free(boxes);
}

static void arrange(struct space *space, struct window *windows[]) {
	const struct window *used = used_on(space, NULL);
	struct window *window;
	int count = 0;
	wl_list_for_each(window, &parts.all, tile.link) {
		if (takes_room(window, space)) {
			windows[count++] = window;
		}
	}
	if (count == 0) {
		return;
	}
	if (space->way == WAY_ROW) {
		arrange_row(space, windows, count);
		return;
	}
	if (space->way != WAY_ONE) {
		arrange_shared(space, windows, count);
		return;
	}
	const struct wlr_box box = place_part(space->screen->free, 0);
	for (int at = 0; at < count; at++) {
		windows_tile(windows[at], &box);
		desk_wait(windows[at], windows[at] != used);
	}
}

static void arrange_all(void *data) {
	parts.soon = NULL;
	struct window *window, *next;
	const int most = wl_list_length(&parts.all);
	struct window **windows = calloc((size_t)most + 1, sizeof(struct window *));
	if (windows == NULL) {
		wlr_log_errno(WLR_ERROR, "Cannot arrange the windows");
		return;
	}
	struct wl_list moved;
	wl_list_init(&moved);
	wl_list_for_each_safe(window, next, &parts.all, tile.link) {
		if (!can_be_arranged(window)) {
			windows_tile(window, NULL);
			if (window->parent == NULL) {
				desk_wait(window, false);
			}
		}
		// On another workspace it comes last.
		if (window->tile.space != window->space) {
			window->tile.space = window->space;
			window->tile.column = ++parts.columns;
			wl_list_remove(&window->tile.link);
			wl_list_insert(moved.prev, &window->tile.link);
		}
	}
	wl_list_insert_list(parts.all.prev, &moved);

	struct screen *screen;
	wl_list_for_each(screen, &parts.server->screens, link) {
		struct space *space;
		wl_list_for_each(space, &screen->spaces, link) {
			arrange(space, windows);
		}
	}
	free(windows);
	wl_list_for_each(window, &parts.all, tile.link) {
		if (window->parent != NULL) {
			desk_wait(window, root_of(window)->tile.waits);
		}
	}
}

// After everything that happens at once, as one window goes and another one gets the keyboard.
static void arrange_soon(void) {
	if (parts.soon == NULL && !parts.server->ends) {
		parts.soon = wl_event_loop_add_idle(parts.server->loop, arrange_all, NULL);
	}
}

void tiles_swap(struct window *window, struct window *other) {
	const unsigned column = window->tile.column;
	const double width = window->tile.width;
	struct wl_list *before = window->tile.link.prev;
	window->tile.column = other->tile.column;
	window->tile.width = other->tile.width;
	other->tile.column = column;
	other->tile.width = width;
	if (before == &other->tile.link) {
		before = &window->tile.link;
		wl_list_remove(&other->tile.link);
		wl_list_insert(before, &other->tile.link);
	} else {
		wl_list_remove(&window->tile.link);
		wl_list_insert(&other->tile.link, &window->tile.link);
		wl_list_remove(&other->tile.link);
		wl_list_insert(before, &other->tile.link);
	}
	arrange_soon();
}

// Which one is next

static bool is_beside(const struct window *other, const struct window *window) {
	return other != window && other->tile.on && !other->minimized && other->space == window->space;
}

static struct window *beside_in_row(const struct window *window, bool after) {
	struct window *other, *last = NULL;
	bool passed = false;
	wl_list_for_each(other, &parts.all, tile.link) {
		if (other == window) {
			passed = true;
		} else if (is_beside(other, window) && !same_column(other, window)) {
			if (passed && after) {
				return other;
			}
			last = passed ? last : other;
		}
	}
	return after ? NULL : last;
}

static struct window *beside(const struct window *window, uint32_t direction, bool only_arranged) {
	const bool across = (direction & (WLR_EDGE_LEFT | WLR_EDGE_RIGHT)) != 0;
	const bool after = (direction & (WLR_EDGE_RIGHT | WLR_EDGE_BOTTOM)) != 0;
	const bool in_row = window->tile.on && (window->space->way == WAY_ROW || window->space->way == WAY_ONE);
	if (in_row && across) {
		struct window *next = beside_in_row(window, after);
		if (next != NULL || only_arranged) {
			return next;
		}
	}
	const struct wlr_box *box = &window->wanted;
	const double x = box->x + box->width / 2.0, y = box->y + box->height / 2.0;
	struct window *other, *best = NULL;
	double least = 0;
	wl_list_for_each(other, &parts.server->windows, link) {
		if (other == window || !other->seen || other->tile.waits || (only_arranged && !is_beside(other, window)) ||
				(only_arranged && in_row && !same_column(other, window))) {
			continue;
		}
		const double right = other->wanted.x + other->wanted.width / 2.0 - x;
		const double down = other->wanted.y + other->wanted.height / 2.0 - y;
		const double ahead = (across ? right : down) * (after ? 1 : -1), aside = fabs(across ? down : right);
		if (ahead > 1 && (best == NULL || ahead + 2 * aside < least)) {
			best = other;
			least = ahead + 2 * aside;
		}
	}
	return best;
}

void tiles_look_toward(struct server *server, uint32_t direction) {
	struct window *next = server->active != NULL ? beside(server->active, direction, false) : NULL;
	if (next != NULL) {
		desk_use(server, next);
	}
}

void tiles_go_toward(struct window *window, uint32_t direction) {
	struct window *next = beside(window, direction, true);
	if (next != NULL) {
		tiles_swap(window, next);
	}
}

struct window *tiles_at(const struct window *window, double x, double y) {
	struct window *other;
	wl_list_for_each(other, &parts.all, tile.link) {
		if (is_beside(other, window) && !other->tile.waits &&
				wlr_box_contains_point(&other->tile.box, x, y)) {
			return other;
		}
	}
	return NULL;
}

// What a person changes

void tiles_next_way(struct server *server, uint32_t value) {
	const struct screen *screen = screens_used(server);
	if (screen != NULL) {
		screen->space->way = (screen->space->way + 1) % WAY_COUNT;
		arrange_soon();
	}
}

void tiles_loosen(struct server *server, uint32_t value) {
	struct window *window = server->active;
	if (window != NULL && (window->tile.on || window->tile.loose)) {
		window->tile.loose = !window->tile.loose;
		arrange_soon();
	}
}

static struct window *used_in_row(const struct server *server) {
	struct window *window = server->active;
	return window != NULL && window->tile.on && window->space->way == WAY_ROW ? window : NULL;
}

static void set_width(struct window *window, double width) {
	struct window *other;
	wl_list_for_each(other, &parts.all, tile.link) {
		if (same_column(other, window)) {
			other->tile.width = width;
		}
	}
	arrange_soon();
}

void tiles_widen(struct server *server, uint32_t value) {
	static const double steps[] = {1.0 / 3, 0.5, 2.0 / 3, 1};
	struct window *window = used_in_row(server);
	if (window == NULL) {
		return;
	}
	size_t at = 0;
	while (at < sizeof(steps) / sizeof(steps[0]) && steps[at] < width_of(window) + 0.01) {
		at++;
	}
	set_width(window, steps[at % (sizeof(steps) / sizeof(steps[0]))]);
}

static bool is_alone(const struct window *window) {
	const struct window *other;
	wl_list_for_each(other, &parts.all, tile.link) {
		if (is_beside(other, window) && same_column(other, window)) {
			return false;
		}
	}
	return true;
}

void tiles_join(struct server *server, uint32_t value) {
	struct window *window = used_in_row(server), *other;
	if (window == NULL) {
		return;
	}
	if (is_alone(window)) {
		other = beside_in_row(window, false);
		if (other == NULL) {
			return;
		}
		window->tile.column = other->tile.column;
		window->tile.width = other->tile.width;
		wl_list_remove(&window->tile.link);
		wl_list_insert(&other->tile.link, &window->tile.link);
	} else {
		// Out of its column to the right.
		struct window *last = window;
		wl_list_for_each(other, &parts.all, tile.link) {
			last = same_column(other, window) ? other : last;
		}
		if (last != window) {
			wl_list_remove(&window->tile.link);
			wl_list_insert(&last->tile.link, &window->tile.link);
		}
		window->tile.column = ++parts.columns;
	}
	arrange_soon();
}

void tiles_let_go(struct window *window) {
	if (window->tile.on) {
		arrange_soon();
	}
}

void tiles_resized(struct window *window) {
	if (!window->tile.on) {
		return;
	}
	arrange_soon();
	struct space *space = window->space;
	const struct wlr_box room = space->screen->free, last = window->tile.box;
	const struct wlr_box now = window_outside(window, window->wanted);
	if (space->way == WAY_ROW && now.width != last.width) {
		set_width(window, place_column(room, now.width));
	}
	if (space->way != WAY_HALVES && space->way != WAY_MAIN) {
		return;
	}
	// Only the border between the first one and all others can be moved.
	const struct window *first = window;
	struct window *other;
	wl_list_for_each_reverse(other, &parts.all, tile.link) {
		first = is_beside(other, window) || other == window ? other : first;
	}
	const bool wide = place_is_wide(room);
	const int begin = wide ? now.x : now.y, end = begin + (wide ? now.width : now.height);
	const int border = wide ? first->tile.box.x + first->tile.box.width : first->tile.box.y + first->tile.box.height;
	if (first == window && end != border) {
		space->first = place_first(room, end);
	} else if (first != window && (wide ? last.x : last.y) == border + PLACE_GAP && begin != border + PLACE_GAP) {
		space->first = place_first(room, begin - PLACE_GAP);
	}
}

static void on_window_change(struct wl_listener *listener, void *data) {
	arrange_soon();
}

static void on_window_hidden(struct wl_listener *listener, void *data) {
	struct window *window = wl_container_of(listener, window, tile.hidden);
	wl_list_remove(&window->tile.link);
	wl_list_remove(&window->tile.change.link);
	wl_list_remove(&window->tile.hidden.link);
	window->tile = (struct tile){0};
	arrange_soon();
}

static void listen(struct wl_signal *signal, struct wl_listener *listener, wl_notify_func_t notify) {
	listener->notify = notify;
	wl_signal_add(signal, listener);
}

static void on_window_shown(struct wl_listener *listener, void *data) {
	struct window *window = data;
	struct wl_list *place = parts.all.prev;
	const struct space *space = window->space;
	// In a row it opens next to the one that is used, and presses none of them.
	const struct window *used = space != NULL && (space->way == WAY_ROW || space->way == WAY_ONE) ? used_on(space, window) : NULL;
	struct window *other;
	wl_list_for_each(other, &parts.all, tile.link) {
		if (used != NULL && same_column(other, used)) {
			place = &other->tile.link;
		}
	}
	window->tile = (struct tile){.space = space, .column = ++parts.columns};
	wl_list_insert(place, &window->tile.link);
	listen(&window->events.change, &window->tile.change, on_window_change);
	listen(&window->events.hidden, &window->tile.hidden, on_window_hidden);
	arrange_soon();
}

static void on_change(struct wl_listener *listener, void *data) {
	arrange_soon();
}

void tiles_start(struct server *server) {
	parts.server = server;
	wl_list_init(&parts.all);
	listen(&server->events.window_shown, &parts.window_shown, on_window_shown);
	listen(&server->events.spaces_change, &parts.spaces_change, on_change);
	listen(&server->events.screen_free, &parts.screen_free, on_change);
	listen(&server->events.titles_change, &parts.titles_change, on_change);
}

void tiles_finish(struct server *server) {
	if (parts.soon != NULL) {
		wl_event_source_remove(parts.soon);
		parts.soon = NULL;
	}
	wl_list_remove(&parts.window_shown.link);
	wl_list_remove(&parts.spaces_change.link);
	wl_list_remove(&parts.screen_free.link);
	wl_list_remove(&parts.titles_change.link);
}
