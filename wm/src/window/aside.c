#include "window/aside.h"

#include "base/server.h"
#include "screen/screen.h"
#include "window/desk.h"
#include "window/window.h"
#include "window/windows.h"

static void bring(struct window *window) {
	const struct screen *screen = screens_used(window->server);
	if (screen != NULL && window->space != screen->space) {
		windows_send(window, screen->space);
	}
	desk_minimize(window, false);
}

void aside_put(struct window *window, bool aside) {
	window = window_root(window);
	window->aside = aside;
	if (aside) {
		desk_minimize(window, true);
	}
	wl_signal_emit_mutable(&window->events.change, window);
}

void aside_show(struct server *server, uint32_t value) {
	struct window *window, *last = NULL;
	bool any = false;
	wl_list_for_each(window, &server->windows, link) {
		any = any || (window->aside && window->seen);
	}
	if (any && server->active != NULL && window_root(server->active)->aside) {
		desk_use(server, NULL);
	}
	// The one that was used last comes first.
	wl_list_for_each(window, &server->windows, link) {
		if (!window->aside || window->covered) {
			continue;
		}
		if (any) {
			desk_minimize(window, true);
		} else {
			bring(window);
			last = last != NULL ? last : window;
		}
	}
	if (last != NULL) {
		desk_use(server, last);
	} else if (server->active == NULL) {
		desk_use_next(server);
	}
}

void aside_use(struct window *window) {
	if (window_root(window)->aside && !window->seen) {
		bring(window_root(window));
	}
	desk_roll(window, false);
	desk_use(window->server, window);
}
