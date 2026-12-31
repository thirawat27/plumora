#include "programs/desktop.h"

#include <math.h>
#include <stdlib.h>
#include <string.h>
#include <wlr/types/wlr_output.h>
#include <wlr/util/edges.h>
#include <wlr/util/log.h>

#include "base/server.h"
#include "luminus-shell-v1-protocol.h"
#include "programs/trust.h"
#include "screen/screen.h"
#include "window/adjust.h"
#include "window/aside.h"
#include "window/choice.h"
#include "window/desk.h"
#include "window/rearrange.h"
#include "window/window.h"
#include "window/windows.h"

// A program that shows windows.
struct viewer {
	struct wl_list link; // parts.viewers
	struct wl_resource *resource;
};

// What one of them knows of one window.
struct sight {
	struct wl_list link; // parts.sights
	struct window *window;
	struct wl_resource *resource;
	const struct viewer *viewer; // or NULL once it hears of nothing new
	uint32_t told_state, told_can, told_space;
	char told_output[SCREEN_NAME];
	struct wl_listener change;
	struct wl_listener hidden;
};

static struct {
	struct server *server;
	struct wl_global *global;
	struct wl_list viewers;
	struct wl_list sights;
	struct wl_listener window_shown;
	struct wl_listener spaces_change;
	struct wl_listener titles_change;
	struct wl_listener choice_change;
} parts;

bool desktop_hides(const struct wl_client *client, const struct wl_global *global) {
	return global == parts.global && !parts.server->trusts_all && !trust_has(client);
}

// Telling

static uint32_t state_of(struct window *window) {
	const struct window *root = window_root(window);
	return (window->active ? LUMINUS_WINDOW_V1_STATE_ACTIVE : 0) |
		(window->maximized ? LUMINUS_WINDOW_V1_STATE_FILLED : 0) | (window->calls ? LUMINUS_WINDOW_V1_STATE_CALLS : 0) |
		(root->minimized ? LUMINUS_WINDOW_V1_STATE_HIDDEN : 0) |
		(window->fullscreen ? LUMINUS_WINDOW_V1_STATE_FULLSCREEN : 0) |
		(window->on_top ? LUMINUS_WINDOW_V1_STATE_ON_TOP : 0) |
		(root->everywhere ? LUMINUS_WINDOW_V1_STATE_EVERYWHERE : 0) |
		(window_is_rolled(window) ? LUMINUS_WINDOW_V1_STATE_ROLLED : 0) |
		(root->aside ? LUMINUS_WINDOW_V1_STATE_ASIDE : 0) | (window->tile.loose ? LUMINUS_WINDOW_V1_STATE_LOOSE : 0);
}

static uint32_t can_of(const struct window *window) {
	return (window_can_resize(window) ? LUMINUS_WINDOW_V1_CAN_RESIZE : 0) |
		(window_can_roll(window) ? LUMINUS_WINDOW_V1_CAN_ROLL : 0) |
		(window->tile.on || window->tile.loose ? LUMINUS_WINDOW_V1_CAN_LOOSEN : 0);
}

static void tell(struct sight *sight) {
	struct window *window = sight->window;
	const uint32_t state = state_of(window), can = can_of(window);
	const char *output = window->space != NULL ? window->space->screen->output->name : "";
	const uint32_t space = window->space != NULL ? screens_number(window->space) : 0;
	bool news = false;
	if (state != sight->told_state || can != sight->told_can) {
		sight->told_state = state;
		sight->told_can = can;
		luminus_window_v1_send_state(sight->resource, state, can);
		news = true;
	}
	if (space != sight->told_space || strncmp(output, sight->told_output, sizeof(sight->told_output) - 1) != 0) {
		sight->told_space = space;
		strncpy(sight->told_output, output, sizeof(sight->told_output) - 1);
		luminus_window_v1_send_place(sight->resource, sight->told_output, space);
		news = true;
	}
	if (news) {
		luminus_window_v1_send_done(sight->resource);
	}
}

static void tell_all(struct wl_listener *listener, void *data) {
	struct sight *sight;
	wl_list_for_each(sight, &parts.sights, link) {
		tell(sight);
	}
}

static struct wl_resource *known_to(const struct viewer *viewer, const struct window *window) {
	const struct sight *sight;
	wl_list_for_each(sight, &parts.sights, link) {
		if (sight->viewer == viewer && sight->window == window) {
			return sight->resource;
		}
	}
	return NULL;
}

static void tell_choice(const struct viewer *viewer) {
	struct window *window;
	struct wl_resource *known = known_to(viewer, choice_window());
	if (known == NULL) {
		luminus_desktop_v1_send_choice_end(viewer->resource);
		return;
	}
	wl_list_for_each(window, &parts.server->windows, link) {
		struct wl_resource *other = choice_has(window) ? known_to(viewer, window) : NULL;
		if (other != NULL) {
			luminus_desktop_v1_send_can_choose(viewer->resource, other);
		}
	}
	luminus_desktop_v1_send_chosen(viewer->resource, known);
}

static void on_choice_change(struct wl_listener *listener, void *data) {
	const struct viewer *viewer;
	wl_list_for_each(viewer, &parts.viewers, link) {
		tell_choice(viewer);
	}
}

bool desktop_ask(const char *action) {
	const struct viewer *viewer;
	wl_list_for_each(viewer, &parts.viewers, link) {
		luminus_desktop_v1_send_ask(viewer->resource, action);
	}
	return !wl_list_empty(&parts.viewers);
}

void desktop_ask_menu(struct window *window, double x, double y) {
	const struct viewer *viewer;
	const struct screen *screen = screens_at(window->server, x, y);
	if (screen == NULL) {
		return;
	}
	const struct wlr_box box = screens_box(window->server, screen);
	wl_list_for_each(viewer, &parts.viewers, link) {
		struct wl_resource *known = known_to(viewer, window);
		if (known != NULL) {
			luminus_desktop_v1_send_menu(viewer->resource, known, screen->output->name, (int)lround(x) - box.x,
				(int)lround(y) - box.y);
		}
	}
}

// What a program asks of a window. The window may be gone by then.

static void destroy(struct wl_client *client, struct wl_resource *resource) {
	wl_resource_destroy(resource);
}

static struct window *window_of(struct wl_resource *resource) {
	const struct sight *sight = wl_resource_get_user_data(resource);
	return sight != NULL ? sight->window : NULL;
}

static void use(struct wl_client *client, struct wl_resource *resource) {
	struct window *window = window_of(resource);
	if (window != NULL) {
		choice_cancel();
		aside_use(window);
	}
}

static void close_window(struct wl_client *client, struct wl_resource *resource) {
	struct window *window = window_of(resource);
	if (window != NULL) {
		window->kind->close(window);
	}
}

static void loosen(struct window *window, bool loose) {
	if ((can_of(window) & LUMINUS_WINDOW_V1_CAN_LOOSEN) != 0) {
		rearrange_let_loose(window, loose);
	}
}

static void fullscreen(struct window *window, bool on) {
	windows_fullscreen(window, on, NULL);
}

static void set(struct wl_client *client, struct wl_resource *resource, uint32_t state, uint32_t on) {
	static const struct {
		uint32_t state;
		void (*does)(struct window *window, bool on);
	} all[] = {
		{LUMINUS_WINDOW_V1_STATE_FILLED, windows_maximize},
		{LUMINUS_WINDOW_V1_STATE_HIDDEN, desk_minimize},
		{LUMINUS_WINDOW_V1_STATE_FULLSCREEN, fullscreen},
		{LUMINUS_WINDOW_V1_STATE_ON_TOP, desk_keep_on_top},
		{LUMINUS_WINDOW_V1_STATE_EVERYWHERE, desk_keep_everywhere},
		{LUMINUS_WINDOW_V1_STATE_ROLLED, desk_roll},
		{LUMINUS_WINDOW_V1_STATE_ASIDE, aside_put},
		{LUMINUS_WINDOW_V1_STATE_LOOSE, loosen},
	};
	struct window *window = window_of(resource);
	for (size_t at = 0; at < sizeof(all) / sizeof(all[0]); at++) {
		if (all[at].state == state) {
			if (window != NULL) {
				all[at].does(window, on != 0);
			}
			return;
		}
	}
	wl_resource_post_error(resource, LUMINUS_WINDOW_V1_ERROR_BAD_STATE, "nobody can ask for the state %u", state);
}

static void take_side(struct wl_client *client, struct wl_resource *resource, uint32_t sides) {
	const uint32_t across = WLR_EDGE_LEFT | WLR_EDGE_RIGHT, down = WLR_EDGE_TOP | WLR_EDGE_BOTTOM;
	struct window *window = window_of(resource);
	if (sides == 0 || (sides & ~(across | down)) != 0 || (sides & across) == across || (sides & down) == down) {
		wl_resource_post_error(resource, LUMINUS_WINDOW_V1_ERROR_BAD_SIDE, "there is no part %u of a screen", sides);
	} else if (window != NULL && !window->tile.on) {
		windows_snap(window, sides, NULL);
	}
}

static void go_to_space(struct wl_client *client, struct wl_resource *resource, uint32_t number) {
	struct window *window = window_of(resource);
	if (window == NULL || window->space == NULL || number == 0 ||
			number > (uint32_t)wl_list_length(&window->space->screen->spaces)) {
		return;
	}
	struct space *space = screens_space(window->space->screen, number);
	if (space != window->space) {
		desk_keep_everywhere(window, false);
		windows_send(window_root(window), space);
	}
}

static void go_to_output(struct wl_client *client, struct wl_resource *resource, const char *name) {
	struct window *window = window_of(resource);
	const struct screen *screen;
	if (window == NULL) {
		return;
	}
	wl_list_for_each(screen, &parts.server->screens, link) {
		if (strcmp(screen->output->name, name) == 0 && window->space != NULL && window->space->screen != screen) {
			windows_send(window_root(window), screen->space);
			desk_use(parts.server, window);
			return;
		}
	}
}

static void adjust(struct wl_resource *resource, enum adjust what) {
	struct window *window = window_of(resource);
	if (window != NULL) {
		aside_use(window);
		adjust_begin(window, what);
	}
}

static void move(struct wl_client *client, struct wl_resource *resource) {
	adjust(resource, ADJUST_PLACE);
}

static void resize(struct wl_client *client, struct wl_resource *resource) {
	adjust(resource, ADJUST_SIZE);
}

static const struct luminus_window_v1_interface window_impl = {
	.destroy = destroy,
	.use = use,
	.close = close_window,
	.set = set,
	.take_side = take_side,
	.go_to_space = go_to_space,
	.go_to_output = go_to_output,
	.move = move,
	.resize = resize,
};

// Windows and programs that come and go

static void forget(struct sight *sight) {
	wl_resource_set_user_data(sight->resource, NULL);
	wl_list_remove(&sight->link);
	wl_list_remove(&sight->change.link);
	wl_list_remove(&sight->hidden.link);
	free(sight);
}

static void on_window_resource_destroy(struct wl_resource *resource) {
	struct sight *sight = wl_resource_get_user_data(resource);
	if (sight != NULL) {
		forget(sight);
	}
}

static void on_change(struct wl_listener *listener, void *data) {
	struct sight *sight = wl_container_of(listener, sight, change);
	tell(sight);
}

static void on_hidden(struct wl_listener *listener, void *data) {
	struct sight *sight = wl_container_of(listener, sight, hidden);
	luminus_window_v1_send_gone(sight->resource);
	forget(sight);
}

static void show(const struct viewer *viewer, struct window *window) {
	struct wl_client *client = wl_resource_get_client(viewer->resource);
	struct sight *sight = calloc(1, sizeof(*sight));
	struct wl_resource *resource = sight != NULL
		? wl_resource_create(client, &luminus_window_v1_interface, wl_resource_get_version(viewer->resource), 0)
		: NULL;
	if (resource == NULL) {
		wl_client_post_no_memory(client);
		free(sight);
		return;
	}
	sight->window = window;
	sight->resource = resource;
	sight->viewer = viewer;
	sight->told_state = sight->told_space = UINT32_MAX;
	wl_list_insert(&parts.sights, &sight->link);
	sight->change.notify = on_change;
	wl_signal_add(&window->events.change, &sight->change);
	sight->hidden.notify = on_hidden;
	wl_signal_add(&window->events.hidden, &sight->hidden);
	wl_resource_set_implementation(resource, &window_impl, sight, on_window_resource_destroy);
	luminus_desktop_v1_send_window(viewer->resource, resource);
	luminus_window_v1_send_identifier(resource, window->identifier != NULL ? window->identifier : "");
	tell(sight);
}

static void on_window_shown(struct wl_listener *listener, void *data) {
	const struct viewer *viewer;
	wl_list_for_each(viewer, &parts.viewers, link) {
		show(viewer, data);
		if (choice_is_open()) {
			tell_choice(viewer);
		}
	}
}

static const struct luminus_desktop_v1_interface desktop_impl = {.destroy = destroy};

static void on_viewer_destroy(struct wl_resource *resource) {
	struct viewer *viewer = wl_resource_get_user_data(resource);
	struct sight *sight;
	wl_list_for_each(sight, &parts.sights, link) {
		sight->viewer = sight->viewer != viewer ? sight->viewer : NULL;
	}
	wl_list_remove(&viewer->link);
	free(viewer);
}

static void on_bind(struct wl_client *client, void *data, uint32_t version, uint32_t id) {
	struct viewer *viewer = calloc(1, sizeof(*viewer));
	if (viewer != NULL) {
		viewer->resource = wl_resource_create(client, &luminus_desktop_v1_interface, (int)version, id);
	}
	if (viewer == NULL || viewer->resource == NULL) {
		wl_client_post_no_memory(client);
		free(viewer);
		return;
	}
	wl_resource_set_implementation(viewer->resource, &desktop_impl, viewer, on_viewer_destroy);
	wl_list_insert(&parts.viewers, &viewer->link);
	struct window *window;
	wl_list_for_each_reverse(window, &parts.server->windows, link) {
		show(viewer, window);
	}
	if (choice_is_open()) {
		tell_choice(viewer);
	}
}

static void listen(struct wl_signal *signal, struct wl_listener *listener, wl_notify_func_t notify) {
	listener->notify = notify;
	wl_signal_add(signal, listener);
}

void desktop_start(struct server *server) {
	parts.server = server;
	wl_list_init(&parts.viewers);
	wl_list_init(&parts.sights);
	parts.global = wl_global_create(server->display, &luminus_desktop_v1_interface, 1, NULL, on_bind);
	if (parts.global == NULL) {
		wlr_log_errno(WLR_ERROR, "Cannot tell the desktop of windows");
	}
	listen(&server->events.window_shown, &parts.window_shown, on_window_shown);
	listen(&server->events.spaces_change, &parts.spaces_change, tell_all);
	listen(&server->events.titles_change, &parts.titles_change, tell_all);
	listen(&server->events.choice_change, &parts.choice_change, on_choice_change);
}

void desktop_finish(struct server *server) {
	wl_list_remove(&parts.window_shown.link);
	wl_list_remove(&parts.spaces_change.link);
	wl_list_remove(&parts.titles_change.link);
	wl_list_remove(&parts.choice_change.link);
}
