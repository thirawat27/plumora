#include "settings/bounds.h"

#include <stdlib.h>
#include <string.h>
#include <strings.h>
#include <wlr/types/wlr_cursor.h>
#include <wlr/util/edges.h>

#include "base/server.h"
#include "base/words.h"
#include "input/pointer.h"
#include "settings/settings.h"
#include "window/begin.h"
#include "window/window.h"
#include "window/windows.h"

struct length {
	double value;
	bool percent;
};

// Returns what comes after it, or NULL when this is no length.
static const char *read_length(const char *text, struct length *length) {
	char *end;
	length->value = strtod(text, &end);
	if (end == text || !(length->value >= -100000 && length->value <= 100000)) {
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

// The one that is meant, when its place is its own.
static struct window *free_window(const struct server *server) {
	struct window *window = window_meant(server);
	return window != NULL && window->space != NULL && !window_fills(window) ? window : NULL;
}

static struct wlr_box room_of(const struct window *window) {
	return window->space->screen->free;
}

// The box is that of its frame. While it takes another size these of its edges move, and the others stay.
static void put(struct window *window, struct wlr_box box, uint32_t edges) {
	window->edges = edges;
	box = window_within_limits(window, window_inside(window, box), edges);
	window_place(window, windows_reachable(window, box));
	windows_settle(window);
}

// Sizes and places

bool bounds_can_size(const char *text) {
	struct length width, height;
	return read_two(text, 'x', &width, &height) && width.value > 0 && height.value > 0;
}

void bounds_size(struct server *server, const char *text) {
	struct window *window = free_window(server);
	struct length width, height;
	if (window == NULL || !read_two(text, 'x', &width, &height)) {
		return;
	}
	const struct wlr_box room = room_of(window);
	struct wlr_box box = window_outside(window, window->wanted);
	box.width = points(width, room.width);
	box.height = points(height, room.height);
	put(window, box, 0);
}

bool bounds_can_place(const char *text) {
	struct length x, y;
	return strcasecmp(text, "pointer") == 0 || strcasecmp(text, "free") == 0 || strcasecmp(text, "usual") == 0 ||
		read_two(text, ' ', &x, &y);
}

static int between(int value, int least, int most) {
	return value > most && most > least ? most : value > least ? value : least;
}

// As a whole on this screen, or at least its beginning.
static struct wlr_box within(struct wlr_box box, struct wlr_box room) {
	box.x = between(box.x, room.x, room.x + room.width - box.width);
	box.y = between(box.y, room.y, room.y + room.height - box.height);
	return box;
}

static void place_at_pointer(struct window *window) {
	const struct wlr_cursor *cursor = window->server->cursor;
	const struct screen *screen = screens_at(window->server, cursor->x, cursor->y);
	struct wlr_box box = window_outside(window, window->wanted);
	box.x = (int)cursor->x - box.width / 2;
	box.y = (int)cursor->y - box.height / 2;
	if (screen != NULL) {
		put(window, within(box, screen->free), 0);
	}
}

void bounds_place(struct server *server, const char *text) {
	struct window *window = free_window(server);
	struct length x, y;
	if (window == NULL) {
		return;
	}
	if (strcasecmp(text, "pointer") == 0) {
		place_at_pointer(window);
	} else if (strcasecmp(text, "free") == 0 || strcasecmp(text, "usual") == 0) {
		const struct wlr_box box = strcasecmp(text, "free") == 0 ? begin_free(window) : begin_usual(window);
		window_place(window, (struct wlr_box){box.x, box.y, window->wanted.width, window->wanted.height});
	} else if (read_two(text, ' ', &x, &y)) {
		const struct wlr_box room = room_of(window);
		struct wlr_box box = window_outside(window, window->wanted);
		// 100% is at the other edge, and not beyond it.
		box.x = room.x + points(x, room.width - box.width);
		box.y = room.y + points(y, room.height - box.height);
		put(window, box, 0);
	}
}

void bounds_center(struct server *server, uint32_t value) {
	bounds_place(server, "50% 50%");
}

void bounds_fit(struct server *server, uint32_t value) {
	struct window *window = free_window(server);
	if (window != NULL) {
		const struct wlr_box room = room_of(window);
		struct wlr_box box = window_outside(window, window->wanted);
		box.width = box.width > room.width ? room.width : box.width;
		box.height = box.height > room.height ? room.height : box.height;
		put(window, within(box, room), 0);
	}
}

// Parts of the screen

static const struct {
	const char *name;
	uint32_t edges;
} sides[] = {
	{"left", WLR_EDGE_LEFT},
	{"right", WLR_EDGE_RIGHT},
	{"up", WLR_EDGE_TOP},
	{"down", WLR_EDGE_BOTTOM},
	{"up-left", WLR_EDGE_TOP | WLR_EDGE_LEFT},
	{"up-right", WLR_EDGE_TOP | WLR_EDGE_RIGHT},
	{"down-left", WLR_EDGE_BOTTOM | WLR_EDGE_LEFT},
	{"down-right", WLR_EDGE_BOTTOM | WLR_EDGE_RIGHT},
};

uint32_t bounds_part(const char *text) {
	for (size_t at = 0; at < sizeof(sides) / sizeof(sides[0]); at++) {
		if (strcasecmp(sides[at].name, text) == 0) {
			return sides[at].edges;
		}
	}
	return 0;
}

bool bounds_can_fill(const char *text) {
	return bounds_part(text) != 0;
}

void bounds_fill(struct server *server, const char *text) {
	struct window *window = window_meant(server);
	if (window != NULL && !window->fullscreen && !window->tile.on) {
		windows_snap(window, bounds_part(text), NULL);
	}
}

// From edge to edge

struct change {
	uint32_t side; // one of enum wlr_edges
	bool by_length, far;
	struct length length;
};

static bool read_change(const char *text, struct change *change) {
	*change = (struct change){0};
	for (size_t at = 0; at < 4; at++) {
		const char *rest;
		if (words_begin(text, sides[at].name, &rest)) {
			change->side = sides[at].edges;
			change->far = strcasecmp(rest, "far") == 0;
			change->by_length = rest[0] != '\0' && !change->far;
			const char *end = change->by_length ? read_length(rest, &change->length) : "";
			return end != NULL && *end == '\0';
		}
	}
	return false;
}

bool bounds_can_go(const char *text) {
	struct change change;
	return read_change(text, &change);
}

bool bounds_can_change(const char *text) {
	struct change change;
	return read_change(text, &change) && !change.far;
}

static bool is_across(uint32_t side) {
	return (side & (WLR_EDGE_LEFT | WLR_EDGE_RIGHT)) != 0;
}

static bool is_first(uint32_t side) {
	return (side & (WLR_EDGE_LEFT | WLR_EDGE_TOP)) != 0;
}

// Where a box begins and ends, in the direction of this side or across it.
struct span {
	int first, last;
};

static struct span span_of(struct wlr_box box, bool across) {
	return across ? (struct span){box.x, box.x + box.width} : (struct span){box.y, box.y + box.height};
}

static void nearer(int place, int from, bool back, int *best) {
	if (back ? place < from && place > *best : place > from && place < *best) {
		*best = place;
	}
}

// The next place for this edge of the box, on the way back to the beginning of the screen or on to its end: at the edge
// of another window, or of the screen. When there is none it stays.
static int next_edge(const struct window *window, struct wlr_box box, uint32_t side, bool back, bool far) {
	const bool across = is_across(side);
	const int gap = settings()->gap;
	const struct span own = span_of(box, across), beside = span_of(box, !across);
	const struct span room = span_of(room_of(window), across);
	const int from = is_first(side) ? own.first : own.last, none = back ? INT32_MIN : INT32_MAX;
	int best = none;
	nearer(back ? room.first + gap : room.last - gap, from, back, &best);
	const struct window *other;
	wl_list_for_each(other, &window->server->windows, link) {
		const struct wlr_box its = window_outside(other, other->wanted);
		const struct span span = span_of(its, across), other_beside = span_of(its, !across);
		if (!far && other != window && other->space == window->space && window_is_drawn(other) &&
				other_beside.first < beside.last && other_beside.last > beside.first) {
			nearer(back ? span.last + gap : span.first - gap, from, back, &best);
			nearer(back ? span.first : span.last, from, back, &best);
		}
	}
	return best == none ? from : best;
}

// How far this side goes out, or in when it is below 0.
static struct wlr_box pull(struct wlr_box box, uint32_t side, int by) {
	if (is_across(side)) {
		box.x -= is_first(side) ? by : 0;
		box.width += by;
	} else {
		box.y -= is_first(side) ? by : 0;
		box.height += by;
	}
	return box;
}

static int way_to_edge(const struct window *window, struct wlr_box box, uint32_t side, bool back, bool far) {
	const struct span own = span_of(box, is_across(side));
	return abs(next_edge(window, box, side, back, far) - (is_first(side) ? own.first : own.last));
}

static int length_of(const struct window *window, const struct change *change) {
	const struct wlr_box room = room_of(window);
	return points(change->length, is_across(change->side) ? room.width : room.height);
}

static bool begin(const struct server *server, const char *text, struct window **window, struct change *change) {
	*window = free_window(server);
	return *window != NULL && read_change(text, change);
}

void bounds_go(struct server *server, const char *text) {
	struct window *window;
	struct change change;
	if (!begin(server, text, &window, &change)) {
		return;
	}
	struct wlr_box box = window_outside(window, window->wanted);
	const bool back = is_first(change.side);
	int by = change.by_length ? length_of(window, &change) :
		way_to_edge(window, box, change.side, back, change.far);
	by = back ? -by : by;
	if (is_across(change.side)) {
		box.x += by;
	} else {
		box.y += by;
	}
	put(window, box, 0);
}

void bounds_grow(struct server *server, const char *text) {
	struct window *window;
	struct change change;
	if (begin(server, text, &window, &change) && window_can_resize(window)) {
		const struct wlr_box box = window_outside(window, window->wanted);
		const int by = change.by_length ? length_of(window, &change) :
			way_to_edge(window, box, change.side, is_first(change.side), false);
		put(window, pull(box, change.side, by), change.side);
	}
}

void bounds_shrink(struct server *server, const char *text) {
	struct window *window;
	struct change change;
	if (begin(server, text, &window, &change) && window_can_resize(window)) {
		const struct wlr_box box = window_outside(window, window->wanted);
		const int half = (is_across(change.side) ? box.width : box.height) / 2;
		int by = change.by_length ? length_of(window, &change) :
			way_to_edge(window, box, change.side, !is_first(change.side), false);
		by = !change.by_length && (by == 0 || by > half) ? half : by;
		put(window, pull(box, change.side, -by), change.side);
	}
}

// The pointer

static bool read_point(const char *text, bool *in_window, struct length *x, struct length *y) {
	const char *rest;
	*in_window = words_begin(text, "window", &rest);
	if (!*in_window && !words_begin(text, "screen", &rest)) {
		return false;
	}
	*x = *y = (struct length){50, true};
	return rest[0] == '\0' || read_two(rest, ' ', x, y);
}

bool bounds_can_point(const char *text) {
	bool in_window;
	struct length x, y;
	return read_point(text, &in_window, &x, &y);
}

static double point(struct length length, int begin, int whole) {
	const int at = points(length, whole);
	return begin + between(length.value < 0 ? whole + at : at, 0, whole - 1);
}

void bounds_point(struct server *server, const char *text) {
	const struct window *window = window_meant(server);
	const struct screen *screen = window != NULL && window->space != NULL ? window->space->screen :
		screens_used(server);
	bool in_window;
	struct length x, y;
	if (!read_point(text, &in_window, &x, &y) || screen == NULL || (in_window && window == NULL)) {
		return;
	}
	const struct wlr_box box = in_window ? window_outside(window, window->wanted) : screens_box(server, screen);
	pointer_go(server, point(x, box.x, box.width), point(y, box.y, box.height));
}
