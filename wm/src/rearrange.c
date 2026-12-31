#include "rearrange.h"

#include <math.h>
#include <stddef.h>
#include <wlr/util/edges.h>

#include "desk.h"
#include "place.h"
#include "screen.h"
#include "server.h"
#include "tile.h"
#include "window.h"

void rearrange_swap(struct window *window, struct window *other) {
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
	tiles_soon();
}

// Which one is next

static bool is_beside(const struct window *other, const struct window *window) {
	return other != window && other->tile.on && !other->minimized && !other->covered && other->space == window->space;
}

static struct window *beside_in_row(const struct window *window, bool after) {
	struct window *other, *last = NULL;
	bool passed = false;
	wl_list_for_each(other, &window->server->tiles, tile.link) {
		if (other == window) {
			passed = true;
		} else if (is_beside(other, window) && !tiles_share_column(other, window)) {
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
	wl_list_for_each(other, &window->server->windows, link) {
		if (other == window || !window_is_drawn(other) || (only_arranged && !is_beside(other, window)) ||
				(only_arranged && in_row && !tiles_share_column(other, window))) {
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

void rearrange_look_toward(struct server *server, uint32_t direction) {
	struct window *next = server->active != NULL ? beside(server->active, direction, false) : NULL;
	if (next != NULL) {
		desk_use(server, next);
	}
}

void rearrange_go_toward(struct window *window, uint32_t direction) {
	struct window *next = beside(window, direction, true);
	if (next != NULL) {
		rearrange_swap(window, next);
	}
}

struct window *rearrange_at(const struct window *window, double x, double y) {
	struct window *other;
	wl_list_for_each(other, &window->server->tiles, tile.link) {
		if (is_beside(other, window) && !other->tile.waits &&
				wlr_box_contains_point(&other->tile.box, x, y)) {
			return other;
		}
	}
	return NULL;
}

// What a person changes

void rearrange_next_way(struct server *server, uint32_t value) {
	const struct screen *screen = screens_used(server);
	if (screen != NULL) {
		screen->space->way = (screen->space->way + 1) % WAY_COUNT;
		tiles_soon();
	}
}

void rearrange_let_loose(struct window *window, bool loose) {
	window->tile.loose = loose;
	tiles_soon();
}

void rearrange_loosen(struct server *server, uint32_t value) {
	struct window *window = server->active;
	if (window != NULL && (window->tile.on || window->tile.loose)) {
		rearrange_let_loose(window, !window->tile.loose);
	}
}

static struct window *used_in_row(const struct server *server) {
	struct window *window = server->active;
	return window != NULL && window->tile.on && window->space->way == WAY_ROW ? window : NULL;
}

static void set_width(struct window *window, double width) {
	struct window *other;
	wl_list_for_each(other, &window->server->tiles, tile.link) {
		if (tiles_share_column(other, window)) {
			other->tile.width = width;
		}
	}
	tiles_soon();
}

void rearrange_widen(struct server *server, uint32_t value) {
	static const double steps[] = {1.0 / 3, 0.5, 2.0 / 3, 1};
	struct window *window = used_in_row(server);
	if (window == NULL) {
		return;
	}
	size_t at = 0;
	while (at < sizeof(steps) / sizeof(steps[0]) && steps[at] < tiles_width(window) + 0.01) {
		at++;
	}
	set_width(window, steps[at % (sizeof(steps) / sizeof(steps[0]))]);
}

static bool is_alone(const struct window *window) {
	const struct window *other;
	wl_list_for_each(other, &window->server->tiles, tile.link) {
		if (is_beside(other, window) && tiles_share_column(other, window)) {
			return false;
		}
	}
	return true;
}

void rearrange_join(struct server *server, uint32_t value) {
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
		wl_list_for_each(other, &window->server->tiles, tile.link) {
			last = tiles_share_column(other, window) ? other : last;
		}
		if (last != window) {
			wl_list_remove(&window->tile.link);
			wl_list_insert(&last->tile.link, &window->tile.link);
		}
		tiles_part(window);
	}
	tiles_soon();
}

void rearrange_let_go(struct window *window) {
	if (window->tile.on) {
		tiles_soon();
	}
}

void rearrange_resized(struct window *window) {
	if (!window->tile.on) {
		return;
	}
	tiles_soon();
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
	wl_list_for_each_reverse(other, &window->server->tiles, tile.link) {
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
