#include "windows.h"

#include <string.h>

#include "desk.h"
#include "place.h"
#include "scene.h"
#include "screen.h"
#include "server.h"
#include "window.h"

static struct server *owner;
static struct wl_listener screen_free;
static struct wl_listener screen_gone;
static struct wl_listener titles_change;

static struct screen *screen_of(const struct window *window) {
	return window->space != NULL ? window->space->screen : NULL;
}

// In the middle of its parent or of the screen, and a step further down for each window that already begins there.
static struct wlr_box first_place(struct window *window) {
	const int step = 32;
	struct server *server = window->server;
	struct wlr_box box = window_outside(window, window->box);
	const struct screen *screen = screen_of(window);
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

static void fill(struct window *window, struct wlr_output *output) {
	struct server *server = window->server;
	struct screen *screen = output != NULL ? screens_of(server, output) : NULL;
	if (screen != NULL && screen != screen_of(window)) {
		desk_put(window, screen->space);
	}
	screen = screen_of(window);
	if (screen == NULL) {
		return;
	}
	struct wlr_box box = screen->free;
	if (window->fullscreen) {
		box = screens_box(server, screen);
	} else if (!window->maximized) {
		box = place_part(box, window->side);
	}
	window_place(window, window_inside(window, box));
}

// Whether the screen says where it is, and not the window itself.
static bool fills(const struct window *window) {
	return window->maximized || window->fullscreen || window->side != 0;
}

void windows_show(struct window *window) {
	struct server *server = window->server;
	const struct screen *screen = screens_used(server);
	window->space = screen != NULL ? screen->space : NULL;
	if (window->parent != NULL) {
		window->space = window->parent->space;
	}
	struct wlr_box box = first_place(window);
	window->shown = true;
	window->before = box;
	window_move(window, box.x, box.y);
	desk_add(window);
	if (fills(window)) {
		fill(window, NULL);
	}
	wl_signal_emit_mutable(&server->events.window_shown, window);
	// The dialog of a window on another workspace waits there.
	if (window->space == NULL || window->space->screen->space == window->space) {
		desk_use(server, window);
	}
}

void windows_hide(struct window *window) {
	window->shown = false;
	window->waiting = 0;
	wl_signal_emit_mutable(&window->events.hidden, window);
	desk_remove(window);
}

struct filling {
	bool maximized, fullscreen;
	uint32_t side;
};

static struct filling filling_of(const struct window *window) {
	return (struct filling){window->maximized, window->fullscreen, window->side};
}

static void set_filling(struct window *window, struct filling now, struct wlr_output *output) {
	const bool filled = fills(window);
	window->maximized = now.maximized;
	window->fullscreen = now.fullscreen;
	window->side = now.side;
	if (!window->shown) {
		window_tell(window);
		return;
	}
	if (!filled && fills(window)) {
		window->before = window->box;
	}
	if (fills(window)) {
		fill(window, output);
	} else if (filled) {
		window_place(window, window->before);
	}
	desk_arrange(window->server);
	window_tell(window);
}

void windows_maximize(struct window *window, bool maximized) {
	struct filling now = filling_of(window);
	now.maximized = maximized;
	set_filling(window, now, NULL);
}

void windows_fullscreen(struct window *window, bool fullscreen, struct wlr_output *output) {
	struct filling now = filling_of(window);
	now.fullscreen = fullscreen;
	set_filling(window, now, output);
}

void windows_snap(struct window *window, uint32_t side, struct wlr_output *output) {
	set_filling(window, (struct filling){.fullscreen = window->fullscreen, .side = side}, output);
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

void windows_settle(struct window *window) {
	const struct wlr_box *box = &window->box;
	struct screen *screen =
		screens_at(window->server, window->wanted.x + box->width / 2.0, window->wanted.y + box->height / 2.0);
	window->home.screen[0] = '\0';
	if (screen != NULL && screen != screen_of(window)) {
		desk_put(window, screen->space);
		if (window->active) {
			window->server->screen = screen;
		}
	}
}

// As far from the corner of one screen as from that of the other.
static struct wlr_box carry_over(struct wlr_box box, const struct screen *from, const struct screen *to) {
	box.x += to->free.x - from->free.x;
	box.y += to->free.y - from->free.y;
	return box;
}

static void send_one(struct window *window, struct space *space) {
	const struct screen *from = screen_of(window), *to = space->screen;
	window->home.screen[0] = '\0';
	desk_put(window, space);
	if (from == NULL || from == to) {
		return;
	}
	window->before = carry_over(window->before, from, to);
	if (fills(window)) {
		fill(window, NULL);
	} else {
		struct wlr_box box = windows_reachable(window, carry_over(window->box, from, to));
		window_move(window, box.x, box.y);
	}
}

void windows_send(struct window *window, struct space *space) {
	struct window *other;
	send_one(window, space);
	wl_list_for_each(other, &window->server->windows, link) {
		if (other->parent == window) {
			send_one(other, space);
		}
	}
	if (window->server->active != NULL && !window->server->active->seen) {
		desk_use_next(window->server);
	}
}

void windows_swap(struct space *one, struct space *other) {
	struct window *window;
	wl_list_for_each(window, &one->screen->server->windows, link) {
		if (window->space == one || window->space == other) {
			send_one(window, window->space == one ? other : one);
		}
	}
}

// Screens that come and go

// It goes to the workspace with the same number on another screen, and knows where it was.
static void on_screen_gone(struct wl_listener *listener, void *data) {
	struct screen *screen = data;
	const struct screen *other = screens_used(owner);
	struct window *window;
	wl_list_for_each(window, &owner->windows, link) {
		if (screen_of(window) != screen) {
			continue;
		}
		const unsigned number = screens_number(window->space);
		if (window->home.screen[0] == '\0') {
			memcpy(window->home.screen, screen->name, sizeof(screen->name));
			window->home.number = number;
			window->home.box = window->box;
			window->home.before = window->before;
			window->home.seen = window->space == screen->space;
		}
		desk_put(window, other != NULL ? screens_space(other, number) : NULL);
		if (other != NULL) {
			window->before = carry_over(window->before, screen, other);
			struct wlr_box box = carry_over(window->box, screen, other);
			window_move(window, box.x, box.y);
		}
	}
}

static bool is_home(const struct window *window, const struct screen *screen) {
	return screen != NULL && window->home.screen[0] != '\0' && strcmp(window->home.screen, screen->name) == 0;
}

static struct screen *home_of(const struct window *window) {
	struct screen *screen;
	wl_list_for_each(screen, &owner->screens, link) {
		if (is_home(window, screen)) {
			return screen;
		}
	}
	return NULL;
}

static void go_home(struct window *window, struct screen *home) {
	struct space *space = screens_space(home, window->home.number);
	if (window->home.seen) {
		home->space = space;
	}
	desk_put(window, space);
	window->before = window->home.before;
	if (!fills(window)) {
		window_move(window, window->home.box.x, window->home.box.y);
	}
	window->home.screen[0] = '\0';
}

// All windows have a workspace again, as far as there is a screen.
static void find_spaces(void) {
	const struct screen *used = screens_used(owner);
	struct window *window;
	wl_list_for_each_reverse(window, &owner->windows, link) {
		struct screen *home = home_of(window);
		if (home != NULL) {
			go_home(window, home);
		} else if (window->space == NULL && used != NULL) {
			desk_put(window, window->home.screen[0] != '\0' ? screens_space(used, window->home.number) : used->space);
		}
	}
	// Those that went home before the workspace of their screen was found.
	desk_look(owner);
	if (owner->active != NULL && owner->active->space != NULL && !owner->active->seen) {
		desk_use(owner, owner->active);
	}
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
	find_spaces();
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
	screen_gone.notify = on_screen_gone;
	wl_signal_add(&server->events.screen_gone, &screen_gone);
	titles_change.notify = on_titles_change;
	wl_signal_add(&server->events.titles_change, &titles_change);
}

void windows_finish(struct server *server) {
	wl_list_remove(&screen_free.link);
	wl_list_remove(&screen_gone.link);
	wl_list_remove(&titles_change.link);
}
