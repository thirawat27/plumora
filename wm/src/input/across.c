#include "input/across.h"

#include <stdbool.h>
#include <wlr/types/wlr_cursor.h>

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

void across_go(struct server *server, uint32_t value) {
	struct screen *here = screens_used(server), *there = next_to_used(server, false);
	if (there == NULL) {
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

void across_take(struct server *server, uint32_t back) {
	struct window *window = server->active;
	const struct screen *there = next_to_used(server, back != 0);
	if (window != NULL && window->space != NULL && there != NULL) {
		windows_send(window, there->space);
		desk_use(server, window);
	}
}

void across_swap(struct server *server, uint32_t value) {
	const struct screen *here = screens_used(server), *there = next_to_used(server, false);
	if (there != NULL) {
		windows_swap(here->space, there->space);
		desk_use_next(server);
	}
}
