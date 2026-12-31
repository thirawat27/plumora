#include "desk.h"

#include <wlr/types/wlr_keyboard.h>
#include <wlr/types/wlr_seat.h>

#include "scene.h"
#include "screen.h"
#include "server.h"
#include "window.h"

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

static bool is_there(const struct space *space) {
	return space != NULL && space->screen->space == space;
}

static void look(struct window *window) {
	const bool seen = window->shown && !window->minimized && is_there(window->space);
	if (window->seen != seen) {
		window->seen = seen;
		wlr_scene_node_set_enabled(&window->tree->node, window_is_drawn(window));
		window_tell(window);
	}
}

// The window of this workspace that was used last, or NULL.
static struct window *front_of(const struct server *server, const struct space *space) {
	struct window *window;
	wl_list_for_each(window, &server->windows, link) {
		if (window->space == space && window->seen) {
			return window;
		}
	}
	return NULL;
}

// Fullscreen windows lie above the bar, but only until another one of their screen is used: otherwise nothing could come
// in front of them. Their own dialogs can.
static enum depth depth_of(const struct window *window) {
	if (window->fullscreen) {
		const struct window *front = front_of(window->server, window->space);
		if (window == front || (front != NULL && window == front->parent)) {
			return DEPTH_FULLSCREEN;
		}
	}
	return window->on_top ? DEPTH_WINDOWS_ON_TOP : DEPTH_WINDOWS;
}

void desk_arrange(struct server *server) {
	struct window *window;
	wl_list_for_each_reverse(window, &server->windows, link) {
		struct wlr_scene_tree *tree = server->depths[depth_of(window)];
		if (window->tree->node.parent != tree) {
			wlr_scene_node_reparent(&window->tree->node, tree);
		}
	}
}

static void raise(struct window *window) {
	desk_arrange(window->server);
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

void desk_look(struct server *server) {
	struct window *window;
	wl_list_for_each(window, &server->windows, link) {
		look(window);
	}
	desk_arrange(server);
	wl_signal_emit_mutable(&server->events.spaces_change, NULL);
}

static void change_space(struct space *space) {
	struct server *server = space->screen->server;
	struct window *window;
	space->screen->space = space;
	wl_list_for_each(window, &server->windows, link) {
		const bool carried = window->carried || (window->parent != NULL && window->parent->carried);
		if (carried && window->space != NULL && window->space->screen == space->screen) {
			window->space = space;
		}
		look(window);
	}
	wl_signal_emit_mutable(&server->events.spaces_change, NULL);
}

void desk_use(struct server *server, struct window *window) {
	struct window *last = server->active;
	server->active = window;
	if (last != NULL && last != window) {
		set_active(last, false);
	}
	if (window == NULL) {
		desk_arrange(server);
		give_keyboard(server, server->holder);
		return;
	}
	if (window->space != NULL) {
		server->screen = window->space->screen;
		if (!is_there(window->space)) {
			change_space(window->space);
		}
	}
	desk_minimize(window, false);
	set_active(window, true);
	wl_list_remove(&window->link);
	wl_list_insert(&server->windows, &window->link);
	raise(window);
	if (server->holder == NULL) {
		give_keyboard(server, window->kind->surface(window));
	}
}

void desk_use_next(struct server *server) {
	const struct screen *screen = screens_used(server);
	desk_use(server, screen != NULL ? front_of(server, screen->space) : NULL);
}

void desk_hold_keyboard(struct server *server, struct wlr_surface *holder) {
	server->holder = holder;
	if (holder != NULL) {
		give_keyboard(server, holder);
	} else {
		give_keyboard(server, server->active != NULL ? server->active->kind->surface(server->active) : NULL);
	}
}

void desk_add(struct window *window) {
	wl_list_insert(&window->server->windows, &window->link);
	look(window);
}

void desk_remove(struct window *window) {
	struct server *server = window->server;
	wl_list_remove(&window->link);
	wl_list_init(&window->link);
	look(window);
	struct window *other;
	wl_list_for_each(other, &server->windows, link) {
		if (other->parent == window) {
			other->parent = NULL;
		}
	}
	if (server->active != window) {
		return;
	}
	server->active = NULL;
	window->active = false;
	if (window->parent != NULL && window->parent->seen) {
		desk_use(server, window->parent);
	} else {
		desk_use_next(server);
	}
}

void desk_minimize(struct window *window, bool minimized) {
	if (!window->shown || window->minimized == minimized) {
		return;
	}
	window->minimized = minimized;
	window->put_away = false;
	look(window);
	window_tell(window);
	if (minimized && window->server->active == window) {
		desk_use_next(window->server);
	}
}

void desk_wait(struct window *window, bool waits) {
	if (window->tile.waits != waits) {
		window->tile.waits = waits;
		wlr_scene_node_set_enabled(&window->tree->node, window_is_drawn(window));
		window_tell(window);
	}
}

void desk_cover(struct window *window, bool covered) {
	if (window->covered != covered) {
		window->covered = covered;
		wlr_scene_node_set_enabled(&window->tree->node, window_is_drawn(window));
		window_tell(window);
	}
}

void desk_keep_on_top(struct window *window, bool on_top) {
	window->on_top = on_top;
	if (window->shown) {
		raise(window);
		wl_signal_emit_mutable(&window->events.change, window);
	}
}

void desk_clear(struct server *server) {
	struct window *window, *first = NULL;
	bool any = false;
	wl_list_for_each(window, &server->windows, link) {
		any = any || window->seen;
	}
	if (any) {
		desk_use(server, NULL);
	}
	// From the back to the front, so that the one that was used last is used again.
	wl_list_for_each_reverse(window, &server->windows, link) {
		if (any && window->seen) {
			desk_minimize(window, true);
			window->put_away = true;
		} else if (!any && window->put_away && is_there(window->space)) {
			desk_minimize(window, false);
			first = window;
		}
	}
	if (first != NULL) {
		desk_use(server, first);
	}
}

void desk_show(struct space *space) {
	struct server *server = space->screen->server;
	server->screen = space->screen;
	if (!is_there(space)) {
		change_space(space);
		desk_use_next(server);
	}
}

void desk_put(struct window *window, struct space *space) {
	window->space = space;
	look(window);
	// The lists of windows say on which screen it is.
	wl_signal_emit_mutable(&window->events.change, window);
}
