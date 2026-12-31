#include "input/across.h"

#include <stdbool.h>
#include <strings.h>
#include <wlr/types/wlr_cursor.h>
#include <wlr/types/wlr_output.h>
#include <wlr/types/wlr_output_layout.h>

#include "base/server.h"
#include "input/pointer.h"
#include "screen/screen.h"
#include "window/desk.h"
#include "window/window.h"
#include "window/windows.h"

static bool is_before(const struct screen *one, const struct screen *other) {
	return one->setup.x != other->setup.x ? one->setup.x < other->setup.x : one->setup.y < other->setup.y;
}

static struct screen *beside(struct server *server, const struct screen *here, bool back) {
	struct screen *screen, *next = NULL, *end = NULL;
	wl_list_for_each(screen, &server->screens, link) {
		if (screen == here) {
			continue;
		}
		const bool follows = back ? is_before(screen, here) : is_before(here, screen);
		if (follows && (next == NULL || is_before(screen, next) != back)) {
			next = screen;
		}
		if (end == NULL || is_before(screen, end) != back) {
			end = screen;
		}
	}
	return next != NULL ? next : end;
}

static struct screen *next_to_used(struct server *server, bool back) {
	const struct screen *here = screens_used(server);
	return here != NULL ? beside(server, here, back) : NULL;
}

static void go(struct server *server, struct screen *there) {
	struct screen *here = screens_used(server);
	if (there == NULL || there == here) {
		return;
	}
	const struct wlr_box from = screens_box(server, here), to = screens_box(server, there);
	const double x = server->cursor->x, y = server->cursor->y;
	if (x >= from.x && x < from.x + from.width && y >= from.y && y < from.y + from.height) {
		here->pointer_x = (x - from.x) / from.width;
		here->pointer_y = (y - from.y) / from.height;
	}
	server->screen = there;
	desk_use_next(server);
	pointer_go(server, to.x + there->pointer_x * to.width, to.y + there->pointer_y * to.height);
}

static void take(struct server *server, const struct screen *there) {
	struct window *window = server->active;
	if (window != NULL && window->space != NULL && there != NULL && window->space->screen != there) {
		windows_send(window, there->space);
		desk_use(server, window);
	}
}

void across_go(struct server *server, uint32_t value) {
	go(server, next_to_used(server, false));
}

void across_take(struct server *server, uint32_t back) {
	take(server, next_to_used(server, back != 0));
}

// "left", "right", "up" and "down" from the screen that is used, or the name of one. NULL when there is none.
static struct screen *named(struct server *server, const char *name) {
	static const struct {
		const char *name;
		enum wlr_direction way;
	} ways[] = {{"left", WLR_DIRECTION_LEFT}, {"right", WLR_DIRECTION_RIGHT}, {"up", WLR_DIRECTION_UP},
		{"down", WLR_DIRECTION_DOWN}};
	struct screen *here = screens_used(server), *screen;
	for (size_t at = 0; here != NULL && at < sizeof(ways) / sizeof(ways[0]); at++) {
		if (strcasecmp(name, ways[at].name) == 0) {
			const struct wlr_box box = screens_box(server, here);
			return screens_of(server, wlr_output_layout_adjacent_output(server->layout, ways[at].way, here->output,
				box.x + box.width / 2.0, box.y + box.height / 2.0));
		}
	}
	wl_list_for_each(screen, &server->screens, link) {
		if (strcasecmp(name, screen->output->name) == 0) {
			return screen;
		}
	}
	return NULL;
}

void across_go_to(struct server *server, const char *name) {
	go(server, named(server, name));
}

void across_take_to(struct server *server, const char *name) {
	take(server, named(server, name));
}

void across_swap(struct server *server, uint32_t value) {
	const struct screen *here = screens_used(server), *there = next_to_used(server, false);
	if (there != NULL) {
		windows_swap(here->space, there->space);
		desk_use_next(server);
	}
}
