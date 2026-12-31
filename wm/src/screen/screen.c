#include "screen/screen.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <wlr/backend.h>
#include <wlr/types/wlr_output.h>
#include <wlr/types/wlr_output_layout.h>
#include <wlr/util/log.h>

#include "base/server.h"
#include "draw/scene.h"
#include "screen/away.h"
#include "screen/wanted.h"
#include "screen/zoom.h"
#include "settings/settings.h"

struct screens {
	struct server *server;
	struct wl_listener new_output;
	struct wl_listener layout_change;
};

static struct screens parts;

struct space *screens_add_space(struct screen *screen, const char *name) {
	struct space *space = calloc(1, sizeof(*space));
	char *copy = name != NULL ? strdup(name) : NULL;
	if (space == NULL || (name != NULL && copy == NULL)) {
		wlr_log_errno(WLR_ERROR, "Cannot add a workspace");
		free(space);
		free(copy);
		return NULL;
	}
	space->screen = screen;
	space->name = copy;
	wl_list_insert(screen->spaces.prev, &space->link);
	return space;
}

void screens_remove_space(struct space *space) {
	wl_signal_emit_mutable(&space->screen->server->events.space_gone, space);
	space->screen->last = space->screen->last != space ? space->screen->last : NULL;
	wl_list_remove(&space->link);
	free(space->name);
	free(space);
}

struct space *screens_space(const struct screen *screen, unsigned number) {
	struct space *space;
	wl_list_for_each(space, &screen->spaces, link) {
		if (--number == 0) {
			return space;
		}
	}
	return wl_container_of(screen->spaces.prev, space, link);
}

unsigned screens_number(const struct space *space) {
	unsigned number = 1;
	const struct space *other;
	wl_list_for_each(other, &space->screen->spaces, link) {
		if (other == space) {
			break;
		}
		number++;
	}
	return number;
}

static void on_frame(struct wl_listener *listener, void *data) {
	struct screen *screen = wl_container_of(listener, screen, frame);
	if (screen->scene_output == NULL || screen->held == HELD || !screen->output->enabled) {
		return;
	}
	if (!zoom_draw(screen->scene_output)) {
		wlr_scene_output_commit(screen->scene_output, NULL);
	}
	screen->held = screen->held == HELD_SOON ? HELD : screen->held;

	struct timespec now;
	clock_gettime(CLOCK_MONOTONIC, &now);
	wlr_scene_output_send_frame_done(screen->scene_output, &now);
}

static void on_request_state(struct wl_listener *listener, void *data) {
	struct screen *screen = wl_container_of(listener, screen, request_state);
	const struct wlr_output_event_request_state *event = data;
	wlr_output_commit_state(screen->output, event->state);
}

// On and off

// Where it lies is known to the layout, which may have moved it.
static void find_setup(struct screen *screen) {
	const struct setup last = screen->setup;
	const struct wlr_output_layout_output *place = wlr_output_layout_get(screen->server->layout, screen->output);
	screen->setup = mode_now(screen->output);
	screen->setup.on = screen->scene_output != NULL; // One that only sleeps is on.
	screen->setup.placed = place != NULL ? !place->auto_configured : last.placed;
	screen->setup.x = place != NULL ? place->x : last.x;
	screen->setup.y = place != NULL ? place->y : last.y;
}

static void lay(struct screen *screen, const struct setup *setup) {
	struct server *server = screen->server;
	struct wlr_output_layout_output *place = setup->placed ?
		wlr_output_layout_add(server->layout, screen->output, setup->x, setup->y) :
		wlr_output_layout_add_auto(server->layout, screen->output);
	if (place != NULL && screen->scene_output == NULL) {
		screen->scene_output = wlr_scene_output_create(server->scene, screen->output);
		wlr_scene_output_layout_add_output(server->scene_layout, place, screen->scene_output);
	}
}

// Its windows go somewhere else.
static void leave(struct screen *screen) {
	struct server *server = screen->server;
	if (screen->held != HELD_NOT) {
		wlr_output_lock_software_cursors(screen->output, false);
	}
	screen->held = HELD_NOT;
	screen->stage = false;
	// First of all, or a window that was covered comes to light on it when the one before it goes.
	wlr_scene_output_destroy(screen->scene_output);
	screen->scene_output = NULL;
	wl_list_remove(&screen->link);
	wl_list_insert(&server->screens_off, &screen->link);
	if (server->screen == screen) {
		server->screen = NULL;
	}
	wl_signal_emit_mutable(&server->events.screen_gone, screen);
	struct space *space;
	wl_list_for_each(space, &screen->spaces, link) {
		wl_signal_emit_mutable(&server->events.space_gone, space);
	}
}

bool screens_set(struct screen *screen, const struct setup *setup) {
	struct server *server = screen->server;
	const bool was_on = screen->scene_output != NULL;
	if ((setup->on || was_on) && !mode_set(screen->output, setup)) {
		return false;
	}
	if (setup->on) {
		if (!was_on) {
			wl_list_remove(&screen->link);
			wl_list_insert(&server->screens, &screen->link);
		}
		lay(screen, setup);
	} else if (was_on) {
		leave(screen);
		wlr_output_layout_remove(server->layout, screen->output);
	}
	find_setup(screen);
	wl_signal_emit_mutable(&server->events.screens_change, NULL);
	return true;
}

// The last one that is on has gone, such as when a laptop leaves its table with its own screen off.
static void turn_one_on(struct server *server) {
	struct screen *screen;
	if (server->ends || !wl_list_empty(&server->screens)) {
		return;
	}
	wl_list_for_each(screen, &server->screens_off, link) {
		struct setup setup = screen->setup;
		setup.on = true;
		if (screens_set(screen, &setup)) {
			return;
		}
	}
}

static void on_destroy(struct wl_listener *listener, void *data) {
	struct screen *screen = wl_container_of(listener, screen, destroy);
	struct server *server = screen->server;
	find_setup(screen);
	wl_list_remove(&screen->frame.link);
	wl_list_remove(&screen->request_state.link);
	wl_list_remove(&screen->destroy.link);
	if (screen->scene_output != NULL) {
		screen->setup.on = true;
		leave(screen);
		wlr_output_layout_remove(server->layout, screen->output);
	}
	wl_list_remove(&screen->link);
	away_keep(screen->name, &screen->setup, &screen->spaces, screens_number(screen->space));
	free(screen);
	turn_one_on(server);
	wl_signal_emit_mutable(&server->events.screens_change, NULL);
}

// Sockets change their numbers, so a screen is known by what it says about itself, if it says enough.
static void set_name(struct screen *screen) {
	const struct wlr_output *output = screen->output;
	if (output->serial != NULL) {
		snprintf(screen->name, sizeof(screen->name), "%s %s %s", output->make != NULL ? output->make : "",
			output->model != NULL ? output->model : "", output->serial);
	} else {
		snprintf(screen->name, sizeof(screen->name), "%s", output->name);
	}
}

// As it was when it was here last, or the best that it can do.
static bool begin(struct screen *screen) {
	unsigned shown = 1;
	screen->first = mode_first(screen->output);
	screen->wanted = screen->first;
	wanted_apply(screen->output, screen->name, &screen->wanted);
	if (!away_return(screen->name, &screen->setup, &screen->spaces, &shown)) {
		screen->setup = screen->first;
		for (int number = 1; number <= settings()->workspaces; number++) {
			screens_add_space(screen, NULL);
		}
		if (wl_list_empty(&screen->spaces)) {
			return false;
		}
	}
	wanted_apply(screen->output, screen->name, &screen->setup);
	struct space *space;
	wl_list_for_each(space, &screen->spaces, link) {
		space->screen = screen;
	}
	screen->space = screens_space(screen, shown);
	struct setup setup = screen->setup;
	setup.on = setup.on || wl_list_empty(&screen->server->screens);
	if (screens_set(screen, &setup)) {
		return true;
	}
	setup = screen->first;
	if (screens_set(screen, &setup)) {
		return true;
	}
	// Some cables cannot carry the best picture.
	const struct wlr_output_mode *mode;
	wl_list_for_each(mode, &screen->output->modes, link) {
		setup.width = mode->width;
		setup.height = mode->height;
		setup.refresh = mode->refresh;
		if (screens_set(screen, &setup)) {
			return true;
		}
	}
	return false;
}

static void on_new_output(struct wl_listener *listener, void *data) {
	struct server *server = parts.server;
	struct wlr_output *output = data;

	if (!wlr_output_init_render(output, server->allocator, server->renderer)) {
		wlr_log(WLR_ERROR, "Cannot draw on the screen %s", output->name);
		return;
	}
	struct screen *screen = calloc(1, sizeof(*screen));
	if (screen == NULL) {
		wlr_log_errno(WLR_ERROR, "Cannot keep the screen %s", output->name);
		return;
	}
	screen->output = output;
	screen->server = server;
	screen->pointer_x = screen->pointer_y = 0.5;
	set_name(screen);
	wl_list_init(&screen->spaces);
	wl_list_insert(&server->screens_off, &screen->link);
	if (!begin(screen)) {
		wlr_log(WLR_ERROR, "Cannot switch the screen %s on", output->name);
		wl_list_remove(&screen->link);
		if (!wl_list_empty(&screen->spaces)) {
			away_keep(screen->name, &screen->setup, &screen->spaces, screens_number(screen->space));
		}
		free(screen);
		return;
	}
	screen->frame.notify = on_frame;
	wl_signal_add(&output->events.frame, &screen->frame);
	screen->request_state.notify = on_request_state;
	wl_signal_add(&output->events.request_state, &screen->request_state);
	screen->destroy.notify = on_destroy;
	wl_signal_add(&output->events.destroy, &screen->destroy);
}

// The color behind everything reaches over all screens.
static void on_layout_change(struct wl_listener *listener, void *data) {
	struct server *server = parts.server;
	struct wlr_box all;
	wlr_output_layout_get_box(server->layout, NULL, &all);
	wlr_scene_node_set_position(&server->ground->node, all.x, all.y);
	wlr_scene_rect_set_size(server->ground, all.width, all.height);
	// The layers take their part again when they hear of it.
	struct screen *screen;
	wl_list_for_each(screen, &server->screens, link) {
		find_setup(screen);
		screen->free = screens_box(server, screen);
	}
	wl_signal_emit_mutable(&server->events.screen_free, NULL);
	wl_signal_emit_mutable(&server->events.screens_change, NULL);
}

struct wlr_box screens_box(struct server *server, const struct screen *screen) {
	struct wlr_box box;
	wlr_output_layout_get_box(server->layout, screen->output, &box);
	return box;
}

struct screen *screens_of(struct server *server, const struct wlr_output *output) {
	struct screen *screen;
	wl_list_for_each(screen, &server->screens, link) {
		if (screen->output == output) {
			return screen;
		}
	}
	return NULL;
}

struct screen *screens_any(struct server *server, const struct wlr_output *output) {
	struct screen *screen;
	wl_list_for_each(screen, &server->screens_off, link) {
		if (screen->output == output) {
			return screen;
		}
	}
	return screens_of(server, output);
}

struct screen *screens_own(struct server *server) {
	struct screen *used = screens_used(server), *screen;
	if (used != NULL && used->stage) {
		wl_list_for_each(screen, &server->screens, link) {
			if (!screen->stage) {
				return screen;
			}
		}
	}
	return used;
}

struct screen *screens_used(struct server *server) {
	if (server->screen == NULL && !wl_list_empty(&server->screens)) {
		// The first one that came.
		server->screen = wl_container_of(server->screens.prev, server->screen, link);
	}
	return server->screen;
}

struct screen *screens_at(struct server *server, double x, double y) {
	wlr_output_layout_closest_point(server->layout, NULL, x, y, &x, &y);
	return screens_of(server, wlr_output_layout_output_at(server->layout, x, y));
}

void screens_start(struct server *server) {
	const float ground[4] = {0.07f, 0.08f, 0.13f, 1.0f};
	wl_list_init(&server->screens);
	wl_list_init(&server->screens_off);
	server->layout = wlr_output_layout_create(server->display);
	server->scene = wlr_scene_create();
	server->scene_layout = wlr_scene_attach_output_layout(server->scene, server->layout);
	for (int depth = 0; depth < DEPTH_COUNT; depth++) {
		server->depths[depth] = wlr_scene_tree_create(&server->scene->tree);
	}
	server->ground = wlr_scene_rect_create(server->depths[DEPTH_BACKGROUND], 0, 0, ground);

	parts.server = server;
	parts.layout_change.notify = on_layout_change;
	wl_signal_add(&server->layout->events.change, &parts.layout_change);
	parts.new_output.notify = on_new_output;
	wl_signal_add(&server->backend->events.new_output, &parts.new_output);
}

void screens_finish(struct server *server) {
	wl_list_remove(&parts.new_output.link);
	wl_list_remove(&parts.layout_change.link);
	// What draws them goes with the scene.
	struct screen *screen;
	wl_list_for_each(screen, &server->screens, link) {
		screen->scene_output = NULL;
	}
	wlr_scene_node_destroy(&server->scene->tree.node);
	away_finish();
}
