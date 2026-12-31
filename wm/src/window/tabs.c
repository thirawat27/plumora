#include "window/tabs.h"

#include <stdlib.h>
#include <wlr/util/log.h>

#include "base/server.h"
#include "window/desk.h"
#include "window/tile.h"
#include "window/window.h"
#include "window/windows.h"

// A place that windows share.
struct shared {
	struct wl_list tabs; // struct tab.link, from the left to the right
	struct window *front; // the only one that is seen
};

struct tab {
	struct wl_list link;
	struct shared *shared;
	struct window *window;
	struct wl_listener change;
	struct wl_listener placed;
	struct wl_listener hidden;
};

// Bringing the others along is itself a change of them.
static bool busy;

int tabs_count(const struct window *window) {
	return window->tab != NULL ? wl_list_length(&window->tab->shared->tabs) : 0;
}

struct window *tabs_window(const struct window *window, int number) {
	struct tab *tab;
	if (window->tab != NULL) {
		wl_list_for_each(tab, &window->tab->shared->tabs, link) {
			if (number-- == 0) {
				return tab->window;
			}
		}
	}
	return NULL;
}

int tabs_number(const struct window *window) {
	const struct tab *tab;
	int number = 0;
	if (window->tab != NULL) {
		wl_list_for_each(tab, &window->tab->shared->tabs, link) {
			if (tab->window == window) {
				return number;
			}
			number++;
		}
	}
	return 0;
}

// Following the one in front

static void bring_along(const struct shared *shared) {
	struct tab *tab;
	wl_list_for_each_reverse(tab, &shared->tabs, link) {
		if (tab->window != shared->front) {
			desk_minimize(tab->window, shared->front->minimized);
			windows_follow(tab->window, shared->front);
			tiles_follow(tab->window, shared->front);
		}
	}
}

// All of them have the titles of all in their own.
static void say_so(const struct shared *shared, const struct window *except) {
	const struct tab *tab;
	wl_list_for_each(tab, &shared->tabs, link) {
		if (tab->window != except) {
			wl_signal_emit_mutable(&tab->window->events.change, tab->window);
		}
	}
}

// It comes first, so that at no time both of them are away.
static void show(struct shared *shared, struct window *window) {
	struct window *last = shared->front;
	if (last != window) {
		shared->front = window;
		desk_cover(window, false);
		desk_cover(last, true);
	}
}

static void on_change(struct wl_listener *listener, void *data) {
	const struct tab *tab = wl_container_of(listener, tab, change);
	struct shared *shared = tab->shared;
	if (busy) {
		return;
	}
	busy = true;
	if (tab->window->server->active == tab->window) {
		show(shared, tab->window);
	}
	bring_along(shared);
	say_so(shared, tab->window);
	busy = false;
}

static void on_placed(struct wl_listener *listener, void *data) {
	const struct tab *tab = wl_container_of(listener, tab, placed);
	// While it is resized the others only wait for its last size.
	if (!busy && tab->window == tab->shared->front && !tab->window->resized) {
		busy = true;
		bring_along(tab->shared);
		busy = false;
	}
}

// Coming and going

static void on_hidden(struct wl_listener *listener, void *data);

static void listen(struct wl_signal *signal, struct wl_listener *listener, wl_notify_func_t notify) {
	listener->notify = notify;
	wl_signal_add(signal, listener);
}

static struct tab *new_tab(struct shared *shared, struct window *window) {
	struct tab *tab = calloc(1, sizeof(*tab));
	if (tab == NULL) {
		wlr_log_errno(WLR_ERROR, "Cannot keep a tab");
		return NULL;
	}
	// The title is a part of its place, also of one that draws its frame itself.
	const struct wlr_box outside = window_outside(window, window->wanted);
	tab->shared = shared;
	tab->window = window;
	window->tab = tab;
	wl_list_insert(shared->tabs.prev, &tab->link);
	listen(&window->events.change, &tab->change, on_change);
	listen(&window->events.placed, &tab->placed, on_placed);
	listen(&window->events.hidden, &tab->hidden, on_hidden);
	windows_fit(window, outside);
	return tab;
}

static void remove_tab(struct tab *tab) {
	struct window *window = tab->window;
	const struct wlr_box outside = window_outside(window, window->wanted);
	wl_list_remove(&tab->link);
	wl_list_remove(&tab->change.link);
	wl_list_remove(&tab->placed.link);
	wl_list_remove(&tab->hidden.link);
	free(tab);
	window->tab = NULL;
	if (window->shown) {
		if (!window_is_titled(window)) {
			desk_roll(window, false);
		}
		desk_cover(window, false);
		windows_fit(window, outside);
	}
	window->covered = false;
}

static struct window *neighbor_of(const struct tab *tab) {
	const struct wl_list *link = tab->link.next != &tab->shared->tabs ? tab->link.next : tab->link.prev;
	const struct tab *next = wl_container_of(link, next, link);
	return next->window;
}

// The last one is alone again.
static void end_when_alone(struct shared *shared) {
	if (wl_list_length(&shared->tabs) > 1) {
		return;
	}
	if (!wl_list_empty(&shared->tabs)) {
		struct tab *last = wl_container_of(shared->tabs.next, last, link);
		remove_tab(last);
	}
	free(shared);
}

static void take_out(struct window *window) {
	struct tab *tab = window->tab;
	struct shared *shared = tab->shared;
	const bool was_busy = busy;
	busy = true;
	if (shared->front == window) {
		show(shared, neighbor_of(tab));
	}
	remove_tab(tab);
	if (wl_list_length(&shared->tabs) > 1) {
		bring_along(shared);
		say_so(shared, NULL);
	}
	end_when_alone(shared);
	busy = was_busy;
}

static void on_hidden(struct wl_listener *listener, void *data) {
	const struct tab *tab = wl_container_of(listener, tab, hidden);
	struct window *window = tab->window, *next = neighbor_of(tab);
	const bool used = window->server->active == window;
	take_out(window);
	if (used) {
		// It is the next one to be used.
		wl_list_remove(&next->link);
		wl_list_insert(&window->server->windows, &next->link);
	}
}

bool tabs_can_join(const struct window *window, const struct window *other) {
	const struct window *both[] = {window, other};
	for (int at = 0; at < 2; at++) {
		const struct limits limits = both[at]->kind->limits(both[at]);
		if (!both[at]->shown || both[at]->fullscreen || both[at]->parent != NULL ||
				(limits.most_width > 0 && limits.most_width <= limits.least_width) ||
				(limits.most_height > 0 && limits.most_height <= limits.least_height)) {
			return false;
		}
	}
	const int here = tabs_count(window), there = tabs_count(other);
	return window != other && (window->tab == NULL || other->tab == NULL || window->tab->shared != other->tab->shared) &&
		(here > 0 ? here : 1) + (there > 0 ? there : 1) <= TABS_MOST;
}

static struct shared *shared_of(struct window *window) {
	if (window->tab != NULL) {
		return window->tab->shared;
	}
	struct shared *shared = calloc(1, sizeof(*shared));
	if (shared == NULL) {
		wlr_log_errno(WLR_ERROR, "Cannot keep tabs");
		return NULL;
	}
	wl_list_init(&shared->tabs);
	shared->front = window;
	if (new_tab(shared, window) == NULL) {
		free(shared);
		return NULL;
	}
	return shared;
}

void tabs_join(struct window *window, struct window *other) {
	if (!tabs_can_join(window, other)) {
		return;
	}
	busy = true;
	struct shared *shared = shared_of(other);
	if (shared == NULL) {
		busy = false;
		return;
	}
	struct window *all[TABS_MOST];
	int count = tabs_count(window);
	for (int at = 0; at < count; at++) {
		all[at] = tabs_window(window, at);
	}
	if (count == 0) {
		all[count++] = window;
	}
	for (int at = 0; at < count; at++) {
		if (all[at]->tab != NULL) {
			take_out(all[at]);
		}
		if (new_tab(shared, all[at]) != NULL) {
			desk_cover(all[at], true);
		}
	}
	bring_along(shared);
	if (window->tab != NULL) {
		show(shared, window);
	}
	say_so(shared, NULL);
	end_when_alone(shared);
	busy = false;
}

void tabs_leave(struct window *window) {
	if (window->tab != NULL) {
		struct window *next = neighbor_of(window->tab);
		take_out(window);
		// The others stay where they are, and it comes after them.
		tiles_follow(window, next);
		tiles_part(window);
	}
}

void tabs_put(struct window *window, int number) {
	if (window->tab == NULL || number == tabs_number(window) || number < 0 || number >= tabs_count(window)) {
		return;
	}
	struct wl_list *all = &window->tab->shared->tabs, *place = all;
	wl_list_remove(&window->tab->link);
	while (number-- > 0) {
		place = place->next;
	}
	wl_list_insert(place, &window->tab->link);
	busy = true;
	say_so(window->tab->shared, NULL);
	busy = false;
}

// The keys

void tabs_change(struct server *server, uint32_t value) {
	const int step = 32;
	struct window *window = server->active, *other;
	if (window == NULL) {
		return;
	}
	if (window->tab != NULL) {
		tabs_leave(window);
		if (!window_fills(window)) {
			window_move(window, window->box.x + step, window->box.y + step);
		}
		return;
	}
	wl_list_for_each(other, &server->windows, link) {
		if (other->space == window->space && window_is_drawn(other) && tabs_can_join(window, other)) {
			tabs_join(window, other);
			return;
		}
	}
}

static int beside(const struct window *window, bool back) {
	const int count = tabs_count(window);
	return (tabs_number(window) + (back ? count - 1 : 1)) % count;
}

void tabs_go(struct server *server, uint32_t back) {
	if (server->active != NULL && server->active->tab != NULL) {
		desk_use(server, tabs_window(server->active, beside(server->active, back != 0)));
	}
}

void tabs_carry(struct server *server, uint32_t back) {
	if (server->active != NULL && server->active->tab != NULL) {
		tabs_put(server->active, beside(server->active, back != 0));
	}
}
