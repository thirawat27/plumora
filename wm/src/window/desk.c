#include "window/desk.h"

#include <wlr/types/wlr_keyboard.h>
#include <wlr/types/wlr_seat.h>

#include "base/server.h"
#include "draw/scene.h"
#include "screen/screen.h"
#include "window/window.h"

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

// Nobody can see what they would type into a window of which there is only the title.
static void give_to_active(struct server *server) {
	const struct window *window = server->active;
	const bool types = window != NULL && !window_is_rolled(window) && !server->locked;
	give_keyboard(server, types ? window->kind->surface(window) : NULL);
}

static void set_active(struct window *window, bool active) {
	if (window->active != active) {
		window->active = active;
		window->calls = window->calls && !active;
		window_tell(window);
	}
}

static bool is_there(const struct space *space) {
	return space != NULL && space->screen->space == space;
}

// Itself, or a window that it is a dialog of.
static bool is_minimized(const struct window *window) {
	while (window != NULL && !window->minimized) {
		window = window->parent;
	}
	return window != NULL;
}

static void look(struct window *window) {
	const bool seen = window->shown && !is_minimized(window) && is_there(window->space);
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
	return window->on_top ? DEPTH_WINDOWS_ON_TOP : window->on_bottom ? DEPTH_WINDOWS_ON_BOTTOM : DEPTH_WINDOWS;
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

void desk_raise(struct window *window) {
	desk_arrange(window->server);
	// Its dialogs stay in front of it, and it comes along with them.
	struct window *root = window_root(window), *other;
	wlr_scene_node_raise_to_top(&root->tree->node);
	wl_list_for_each_reverse(other, &window->server->windows, link) {
		if (other != root && window_root(other) == root) {
			wlr_scene_node_reparent(&other->tree->node, root->tree->node.parent);
			wlr_scene_node_raise_to_top(&other->tree->node);
		}
	}
}

void desk_lower(struct window *window) {
	struct window *root = window_root(window), *other;
	// The dialog that was used last is lowered first, and so it stays in front of the others.
	wl_list_for_each(other, &window->server->windows, link) {
		if (other != root && window_root(other) == root) {
			wlr_scene_node_lower_to_bottom(&other->tree->node);
		}
	}
	wlr_scene_node_lower_to_bottom(&root->tree->node);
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
	space->screen->last = space->screen->space;
	space->screen->space = space;
	wl_list_for_each(window, &server->windows, link) {
		const struct window *root = window_root(window);
		const bool comes = window->carried || root->carried || root->everywhere;
		if (comes && window->space != NULL && window->space->screen == space->screen) {
			window->space = space;
		}
		look(window);
	}
	wl_signal_emit_mutable(&server->events.spaces_change, NULL);
}

static void use(struct server *server, struct window *window, bool in_front) {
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
	if (in_front) {
		desk_raise(window);
	}
	if (server->holder == NULL) {
		give_to_active(server);
	}
}

void desk_use(struct server *server, struct window *window) {
	use(server, window, true);
}

void desk_use_behind(struct server *server, struct window *window) {
	use(server, window, false);
}

void desk_use_next(struct server *server) {
	const struct screen *screen = screens_used(server);
	desk_use(server, screen != NULL ? front_of(server, screen->space) : NULL);
}

void desk_lock_keyboard(struct server *server, struct wlr_surface *holder) {
	server->holder = holder;
	give_keyboard(server, holder);
}

void desk_hold_keyboard(struct server *server, struct wlr_surface *holder) {
	if (server->locked) {
		return;
	}
	server->holder = holder;
	if (holder != NULL) {
		give_keyboard(server, holder);
	} else {
		give_to_active(server);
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

static void minimize(struct window *window, bool minimized) {
	struct server *server = window->server;
	struct window *root = window_root(window), *other;
	if (!window->shown || root->minimized == minimized) {
		return;
	}
	root->minimized = minimized;
	wl_list_for_each(other, &server->windows, link) {
		if (window_root(other) == root) {
			look(other);
		}
	}
	window_tell(root);
	if (minimized && server->active != NULL && window_root(server->active) == root) {
		desk_use_next(server);
	}
}

void desk_minimize(struct window *window, bool minimized) {
	struct window *root = window_root(window), *other;
	wl_list_for_each(other, &window->server->windows, link) {
		other->put_away = other->put_away && window_root(other) != root;
	}
	minimize(window, minimized);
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
	window->on_bottom = window->on_bottom && !on_top;
	if (window->shown) {
		desk_raise(window);
		wl_signal_emit_mutable(&window->events.change, window);
	}
}

void desk_keep_on_bottom(struct window *window, bool on_bottom) {
	window->on_bottom = on_bottom;
	window->on_top = window->on_top && !on_bottom;
	if (window->shown) {
		desk_raise(window);
		wl_signal_emit_mutable(&window->events.change, window);
	}
}

void desk_keep_everywhere(struct window *window, bool everywhere) {
	struct window *root = window_root(window);
	root->everywhere = everywhere;
	wl_signal_emit_mutable(&root->events.change, root);
}

void desk_roll(struct window *window, bool rolled) {
	if (window->rolled == rolled || (rolled && !window_can_roll(window))) {
		return;
	}
	window->rolled = rolled;
	window_tell(window);
	if (window->server->active == window && window->server->holder == NULL) {
		give_to_active(window->server);
	}
}

void desk_clear(struct server *server) {
	struct window *window, *first = NULL;
	bool any = false;
	wl_list_for_each(window, &server->windows, link) {
		any = any || window->seen;
	}
	wl_list_for_each(window, &server->windows, link) {
		// Those that are away already come back together with these.
		window->put_away = window->put_away || window->seen;
	}
	if (any) {
		desk_use(server, NULL);
	}
	// From the back to the front, so that the one that was used last is used again.
	wl_list_for_each_reverse(window, &server->windows, link) {
		if (any && window->put_away) {
			minimize(window, true);
		} else if (!any && window->put_away && is_there(window->space)) {
			window->put_away = false;
			minimize(window, false);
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
