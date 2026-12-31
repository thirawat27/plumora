#include "settings/deed.h"

#include <signal.h>
#include <unistd.h>
#include <wlr/types/wlr_cursor.h>
#include <wlr/util/edges.h>

#include "base/server.h"
#include "input/below.h"
#include "input/cursor.h"
#include "input/wheel.h"
#include "programs/desktop.h"
#include "screen/zoom.h"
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
	struct window *window = window_meant(server);
	if (window != NULL) {
		window->kind->close(window);
	}
}

void deed_menu(struct server *server, uint32_t value) {
	struct window *window = window_meant(server);
	if (window != NULL) {
		desktop_ask_menu(window, window->box.x, window->box.y);
	}
}

void deed_snap(struct server *server, uint32_t direction) {
	struct window *window = window_meant(server);
	if (window != NULL) {
		snap_toward(window, direction);
	}
}

void deed_adjust(struct server *server, uint32_t what) {
	struct window *window = window_meant(server);
	if (window != NULL) {
		adjust_begin(window, (enum adjust)what);
	}
}

void deed_roll(struct server *server, uint32_t rolled) {
	struct window *window = window_meant(server);
	if (window != NULL) {
		desk_roll(window, rolled != 0);
	}
}

void deed_back(struct server *server, uint32_t value) {
	struct window *window = window_meant(server);
	if (window != NULL && !window->fullscreen && (window->maximized || window->side != 0)) {
		windows_snap(window, 0, NULL);
	}
}

void deed_raise(struct server *server, uint32_t value) {
	struct window *window = window_meant(server);
	if (window != NULL) {
		desk_raise(window);
	}
}

void deed_lower(struct server *server, uint32_t value) {
	struct window *window = window_meant(server);
	if (window != NULL) {
		desk_lower(window);
	}
}

void deed_kill(struct server *server, uint32_t value) {
	const struct window *window = window_meant(server);
	const pid_t process = window != NULL ? window->kind->process(window) : 0;
	if (process > 1 && process != getpid()) {
		kill(process, SIGTERM);
	}
}

void deed_look_at_pointer(struct server *server, uint32_t value) {
	const struct below below = below_at(server, server->cursor->x, server->cursor->y);
	struct window *window = below_window(&below);
	if (window != NULL) {
		desk_use(server, window);
	}
}

void deed_look_nowhere(struct server *server, uint32_t value) {
	desk_use(server, NULL);
}

void deed_hide_pointer(struct server *server, uint32_t value) {
	cursor_hide(server);
}

// What is either so or not

void deed_maximize(struct server *server, uint32_t change) {
	struct window *window = window_meant(server);
	if (window != NULL) {
		windows_maximize(window, changed(window->maximized, change));
	}
}

void deed_fullscreen(struct server *server, uint32_t change) {
	struct window *window = window_meant(server);
	if (window != NULL) {
		windows_fullscreen(window, changed(window->fullscreen, change), NULL);
	}
}

void deed_hide(struct server *server, uint32_t change) {
	struct window *window = window_meant(server);
	if (window != NULL) {
		desk_minimize(window, changed(false, change));
	}
}

void deed_on_top(struct server *server, uint32_t change) {
	struct window *window = window_meant(server);
	if (window != NULL) {
		desk_keep_on_top(window, changed(window->on_top, change));
	}
}

void deed_everywhere(struct server *server, uint32_t change) {
	struct window *window = window_meant(server);
	if (window != NULL) {
		desk_keep_everywhere(window, changed(window_root(window)->everywhere, change));
	}
}

void deed_aside(struct server *server, uint32_t change) {
	struct window *window = window_meant(server);
	if (window != NULL) {
		aside_put(window, changed(window_root(window)->aside, change));
	}
}

void deed_float(struct server *server, uint32_t change) {
	struct window *window = window_meant(server);
	if (window != NULL && (change != CHANGE_OTHER || window->tile.on || window->tile.loose)) {
		rearrange_let_loose(window, changed(window->tile.loose, change));
	}
}

void deed_title(struct server *server, uint32_t change) {
	struct window *window = window_meant(server);
	if (window != NULL) {
		const struct wlr_box outside = window_outside(window, window->box);
		windows_set_framed(window, changed(window->framed, change));
		windows_fit(window, outside);
	}
}

static void stretch(struct server *server, uint32_t side, uint32_t change) {
	struct window *window = window_meant(server);
	if (window == NULL || window->fullscreen || window->tile.on) {
		return;
	}
	const bool is_so = window->side == side && !window->maximized, wanted = changed(is_so, change);
	if (wanted != is_so) {
		windows_snap(window, wanted ? side : 0, NULL);
	}
}

void deed_maximize_across(struct server *server, uint32_t change) {
	stretch(server, WLR_EDGE_LEFT | WLR_EDGE_RIGHT, change);
}

void deed_maximize_down(struct server *server, uint32_t change) {
	stretch(server, WLR_EDGE_TOP | WLR_EDGE_BOTTOM, change);
}

void deed_on_bottom(struct server *server, uint32_t change) {
	struct window *window = window_meant(server);
	if (window != NULL) {
		desk_keep_on_bottom(window, changed(window->on_bottom, change));
	}
}

void deed_fixed(struct server *server, uint32_t change) {
	struct window *window = window_meant(server);
	if (window != NULL) {
		window->fixed = changed(window->fixed, change);
	}
}

void deed_wishes(struct server *server, uint32_t change) {
	struct window *window = window_meant(server);
	if (window != NULL) {
		window->deaf = !changed(!window->deaf, change);
	}
}

void deed_listed(struct server *server, uint32_t change) {
	struct window *window = window_meant(server);
	if (window != NULL) {
		window->unlisted = !changed(!window->unlisted, change);
		wl_signal_emit_mutable(&window->events.change, window);
	}
}

void deed_choosable(struct server *server, uint32_t change) {
	struct window *window = window_meant(server);
	if (window != NULL) {
		window = window_root(window);
		window->passed_over = !changed(!window->passed_over, change);
	}
}

void deed_all_keys(struct server *server, uint32_t change) {
	struct window *window = window_meant(server);
	if (window != NULL) {
		window->takes_keys = changed(window->takes_keys, change);
	}
}

void deed_wheel(struct server *server, uint32_t change) {
	wheel_set(changed(wheel_is_on(), change));
}

void deed_zoom(struct server *server, uint32_t change) {
	const bool wanted = changed(zoom_is_on(), change);
	if (wanted != zoom_is_on()) {
		zoom_set(wanted);
	}
}
