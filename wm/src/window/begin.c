#include "window/begin.h"

#include <stdbool.h>
#include <stdint.h>

#include "base/server.h"
#include "screen/screen.h"
#include "settings/settings.h"
#include "window/window.h"

struct wlr_box begin_usual(struct window *window) {
	const int step = 32;
	struct server *server = window->server;
	struct wlr_box box = window_outside(window, window->box);
	const struct screen *screen = window->space != NULL ? window->space->screen : NULL;
	if (screen == NULL) {
		return window_inside(window, box);
	}
	struct wlr_box area = window->parent != NULL ? window->parent->box : screen->free;
	box.x = area.x + (area.width - box.width) / 2;
	box.y = area.y + (area.height - box.height) / 2;
	if (window->parent == NULL) {
		struct window *other;
		bool taken = true;
		while (taken && box.x + box.width + step <= area.x + area.width &&
				box.y + box.height + step <= area.y + area.height) {
			taken = false;
			wl_list_for_each(other, &server->windows, link) {
				struct wlr_box its = window_outside(other, other->box);
				taken = taken || (other != window && other->space == window->space && its.x == box.x && its.y == box.y);
			}
			if (taken) {
				box.x += step;
				box.y += step;
			}
		}
	}
	// Its beginning is always seen, also when it is larger than the screen.
	box.x = box.x < screen->free.x ? screen->free.x : box.x;
	box.y = box.y < screen->free.y ? screen->free.y : box.y;
	return window_inside(window, box);
}

enum {
	OTHERS = 32, // windows that are looked at
	PLACES = 2 * OTHERS + 2, // that a side can have
};

struct side {
	int places[PLACES];
	int count;
};

// Only where the whole window is on the screen.
static void add(struct side *side, int place, int first, int last) {
	if (place >= first && place <= last && side->count < PLACES) {
		side->places[side->count++] = place;
	}
}

static int64_t covered(struct wlr_box box, const struct wlr_box others[], int count) {
	int64_t all = 0;
	for (int at = 0; at < count; at++) {
		struct wlr_box both;
		if (wlr_box_intersection(&both, &box, &others[at])) {
			all += (int64_t)both.width * both.height;
		}
	}
	return all;
}

// The best place touches the edges of others or of the screen.
struct wlr_box begin_free(struct window *window) {
	struct wlr_box box = window_outside(window, window->box), others[OTHERS];
	if (window->space == NULL) {
		return window_inside(window, box);
	}
	const int gap = settings()->gap;
	const struct wlr_box room = window->space->screen->free;
	const int left = room.x + gap, right = room.x + room.width - gap - box.width;
	const int top = room.y + gap, bottom = room.y + room.height - gap - box.height;
	struct side across = {{left}, 1}, down = {{top}, 1};
	int count = 0;
	const struct window *other;
	add(&across, right, left, right);
	add(&down, bottom, top, bottom);
	wl_list_for_each(other, &window->server->windows, link) {
		if (other == window || other->space != window->space || !window_is_drawn(other) || count == OTHERS) {
			continue;
		}
		const struct wlr_box its = others[count++] = window_outside(other, other->wanted);
		add(&across, its.x - gap - box.width, left, right);
		add(&across, its.x + its.width + gap, left, right);
		add(&down, its.y - gap - box.height, top, bottom);
		add(&down, its.y + its.height + gap, top, bottom);
	}
	int64_t least = INT64_MAX;
	struct wlr_box best = box;
	for (int y = 0; y < down.count; y++) {
		for (int x = 0; x < across.count; x++) {
			box.x = across.places[x];
			box.y = down.places[y];
			const int64_t now = covered(box, others, count);
			// Of two that are as good the upper one, and then the one on the left.
			const bool before = box.y < best.y || (box.y == best.y && box.x < best.x);
			if (now < least || (now == least && before)) {
				least = now;
				best = box;
			}
		}
	}
	return window_inside(window, best);
}
