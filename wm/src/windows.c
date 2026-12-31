#include "windows.h"

#include <wlr/types/wlr_keyboard.h>
#include <wlr/types/wlr_seat.h>

#include "scene.h"
#include "screen.h"
#include "server.h"
#include "window.h"

static struct server *owner;
static struct wl_listener screen_free;
static struct wl_listener titles_change;

static struct screen *screen_of(const struct window *window) {
	return screens_at(window->server, window->box.x + window->box.width / 2.0, window->box.y + window->box.height / 2.0);
}

static void give_keyboard(struct server *server, struct wlr_surface *surface) {
	if (surface == NULL) {
		wlr_seat_keyboard_notify_clear_focus(server->seat);
		return;
	}
	struct wlr_keyboard *keyboard = wlr_seat_get_keyboard(server->seat);
	if (keyboard != NULL) {
		wlr_seat_keyboard_notify_enter(server->seat, surface, keyboard->keycodes, keyboard->num_keycodes,
			&keyboard->modifiers);
	} else {
		wlr_seat_keyboard_notify_enter(server->seat, surface, NULL, 0, NULL);
	}
}

static void set_active(struct window *window, bool active) {
	if (window->active != active) {
		window->active = active;
		window_tell(window);
	}
}

// Fullscreen windows lie above the bar, but only while they are used: otherwise nothing could come in front of them.
static void set_depth(struct window *window) {
	enum depth depth = window->fullscreen && window->active ? DEPTH_FULLSCREEN : DEPTH_WINDOWS;
	struct wlr_scene_tree *tree = window->server->depths[depth];
	if (window->tree->node.parent != tree) {
		wlr_scene_node_reparent(&window->tree->node, tree);
	}
}

static void raise(struct window *window) {
	set_depth(window);
	wlr_scene_node_raise_to_top(&window->tree->node);
	// Its dialogs stay in front of it.
	struct window *other;
	wl_list_for_each_reverse(other, &window->server->windows, link) {
		if (other->parent == window) {
			wlr_scene_node_reparent(&other->tree->node, window->tree->node.parent);
			wlr_scene_node_raise_to_top(&other->tree->node);
		}
	}
}

void windows_use(struct server *server, struct window *window) {
	struct window *last = server->active;
	server->active = window;
	if (last != NULL && last != window) {
		set_active(last, false);
		// A dialog of a fullscreen window does not send that window behind the bar.
		if (window == NULL || window->parent != last) {
			set_depth(last);
		}
	}
	if (window == NULL) {
		give_keyboard(server, server->holder);
		return;
	}
	if (window->minimized) {
		windows_minimize(window, false);
	}
	set_active(window, true);
	wl_list_remove(&window->link);
	wl_list_insert(&server->windows, &window->link);
	raise(window);
	if (server->holder == NULL) {
		give_keyboard(server, window->kind->surface(window));
	}
}

void windows_use_next(struct server *server) {
	struct window *window;
	wl_list_for_each(window, &server->windows, link) {
		if (!window->minimized) {
			windows_use(server, window);
			return;
		}
	}
	windows_use(server, NULL);
}

void windows_hold_keyboard(struct server *server, struct wlr_surface *holder) {
	server->holder = holder;
	if (holder != NULL) {
		give_keyboard(server, holder);
	} else {
		give_keyboard(server, server->active != NULL ? server->active->kind->surface(server->active) : NULL);
	}
}

// In the middle of its parent or of the screen, and a step further down for each window that already begins there.
static struct wlr_box first_place(struct window *window) {
	const int step = 32;
	struct server *server = window->server;
	struct wlr_box box = window_outside(window, window->box);
	struct screen *screen = server->active != NULL ? screen_of(server->active) : screens_at(server, 0, 0);
	if (screen == NULL) {
		return window_inside(window, box);
	}
	struct wlr_box area = window->parent != NULL ? window->parent->box : screen->free;
	box.x = area.x + (area.width - box.width) / 2;
	box.y = area.y + (area.height - box.height) / 2;
	if (window->parent == NULL) {
		struct window *other;
		bool taken = true;
		while (taken && box.x + box.width + step <= area.x + area.width && box.y + box.height + step <= area.y + area.height) {
			taken = false;
			wl_list_for_each(other, &server->windows, link) {
				struct wlr_box its = window_outside(other, other->box);
				taken = taken || (other != window && its.x == box.x && its.y == box.y);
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

static void fill(struct window *window, struct wlr_output *output) {
	struct server *server = window->server;
	struct screen *screen = output != NULL ? screens_of(server, output) : NULL;
	screen = screen != NULL ? screen : screen_of(window);
	if (screen != NULL) {
		window_place(window, window_inside(window, window->fullscreen ? screens_box(server, screen) : screen->free));
	}
}

static bool fills(const struct window *window) {
	return window->maximized || window->fullscreen;
}

void windows_show(struct window *window) {
	struct server *server = window->server;
	struct wlr_box box = first_place(window);
	window->shown = true;
	window->before = box;
	window_move(window, box.x, box.y);
	wl_list_insert(&server->windows, &window->link);
	wlr_scene_node_set_enabled(&window->tree->node, true);
	if (fills(window)) {
		fill(window, NULL);
	}
	wl_signal_emit_mutable(&server->events.window_shown, window);
	windows_use(server, window);
}

void windows_hide(struct window *window) {
	struct server *server = window->server;
	window->shown = false;
	window->waiting = 0;
	wl_signal_emit_mutable(&window->events.hidden, window);
	wlr_scene_node_set_enabled(&window->tree->node, false);
	wl_list_remove(&window->link);
	wl_list_init(&window->link);
	struct window *other;
	wl_list_for_each(other, &server->windows, link) {
		if (other->parent == window) {
			other->parent = NULL;
		}
	}
	if (server->active == window) {
		server->active = NULL;
		window->active = false;
		if (window->parent != NULL && window->parent->shown && !window->parent->minimized) {
			windows_use(server, window->parent);
		} else {
			windows_use_next(server);
		}
	}
}

static void set_filling(struct window *window, bool *what, bool on, struct wlr_output *output) {
	bool filled = fills(window);
	*what = on;
	if (!window->shown) {
		window_tell(window);
		return;
	}
	if (!filled && on) {
		window->before = window->box;
	}
	if (fills(window)) {
		fill(window, output);
	} else if (filled) {
		window_place(window, window->before);
	}
	set_depth(window);
	window_tell(window);
}

void windows_maximize(struct window *window, bool maximized) {
	set_filling(window, &window->maximized, maximized, NULL);
}

void windows_fullscreen(struct window *window, bool fullscreen, struct wlr_output *output) {
	set_filling(window, &window->fullscreen, fullscreen, output);
}

void windows_minimize(struct window *window, bool minimized) {
	if (!window->shown || window->minimized == minimized) {
		return;
	}
	window->minimized = minimized;
	wlr_scene_node_set_enabled(&window->tree->node, !minimized);
	window_tell(window);
	if (minimized && window->server->active == window) {
		windows_use_next(window->server);
	}
}

void windows_set_framed(struct window *window, bool framed) {
	if (window->framed == framed) {
		return;
	}
	window->framed = framed;
	if (window->shown && fills(window)) {
		fill(window, NULL);
	}
	wl_signal_emit_mutable(&window->events.change, window);
}

struct wlr_box windows_reachable(struct window *window, struct wlr_box box) {
	struct screen *screen = screens_at(window->server, box.x + box.width / 2.0, box.y + box.height / 2.0);
	struct wlr_box all = window_outside(window, box), seen;
	if (screen == NULL) {
		return box;
	}
	if (!wlr_box_intersection(&seen, &all, &screen->free)) {
		all.x = screen->free.x + (screen->free.width - all.width) / 2;
		all.y = screen->free.y;
	} else if (all.y < screen->free.y) {
		all.y = screen->free.y;
	}
	return window_inside(window, all);
}

// A screen came or went, a bar took a part of it, or windows have titles now. No window may stay where nobody can
// reach it.
static void find_room(void) {
	struct window *window;
	wl_list_for_each(window, &owner->windows, link) {
		if (fills(window)) {
			fill(window, NULL);
			continue;
		}
		struct wlr_box box = windows_reachable(window, window->box);
		if (box.x != window->box.x || box.y != window->box.y) {
			window_move(window, box.x, box.y);
		}
	}
}

static void on_screen_free(struct wl_listener *listener, void *data) {
	find_room();
}

static void on_titles_change(struct wl_listener *listener, void *data) {
	find_room();
}

void windows_start(struct server *server) {
	owner = server;
	wl_list_init(&server->windows);
	screen_free.notify = on_screen_free;
	wl_signal_add(&server->events.screen_free, &screen_free);
	titles_change.notify = on_titles_change;
	wl_signal_add(&server->events.titles_change, &titles_change);
}

void windows_finish(struct server *server) {
	wl_list_remove(&screen_free.link);
	wl_list_remove(&titles_change.link);
}
