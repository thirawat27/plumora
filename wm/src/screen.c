#include "screen.h"

#include <stdlib.h>
#include <time.h>
#include <wlr/backend.h>
#include <wlr/types/wlr_output.h>
#include <wlr/types/wlr_output_layout.h>
#include <wlr/util/log.h>

#include "scene.h"
#include "server.h"

struct screens {
	struct server *server;
	struct wl_listener new_output;
	struct wl_listener layout_change;
};

static struct screens parts;

static void on_frame(struct wl_listener *listener, void *data) {
	struct screen *screen = wl_container_of(listener, screen, frame);
	wlr_scene_output_commit(screen->scene_output, NULL);

	struct timespec now;
	clock_gettime(CLOCK_MONOTONIC, &now);
	wlr_scene_output_send_frame_done(screen->scene_output, &now);
}

static void on_request_state(struct wl_listener *listener, void *data) {
	struct screen *screen = wl_container_of(listener, screen, request_state);
	const struct wlr_output_event_request_state *event = data;
	wlr_output_commit_state(screen->output, event->state);
}

static void on_destroy(struct wl_listener *listener, void *data) {
	struct screen *screen = wl_container_of(listener, screen, destroy);
	wl_list_remove(&screen->frame.link);
	wl_list_remove(&screen->request_state.link);
	wl_list_remove(&screen->destroy.link);
	wl_list_remove(&screen->link);
	free(screen);
}

// Its preferred mode, or without modes the size that it has.
static bool switch_on(struct wlr_output *output) {
	struct wlr_output_state state;
	wlr_output_state_init(&state);
	wlr_output_state_set_enabled(&state, true);
	struct wlr_output_mode *mode = wlr_output_preferred_mode(output);
	if (mode != NULL) {
		wlr_output_state_set_mode(&state, mode);
	}
	bool done = wlr_output_commit_state(output, &state);
	wlr_output_state_finish(&state);
	return done;
}

static void on_new_output(struct wl_listener *listener, void *data) {
	struct server *server = parts.server;
	struct wlr_output *output = data;

	if (!wlr_output_init_render(output, server->allocator, server->renderer)) {
		wlr_log(WLR_ERROR, "Cannot draw on the screen %s", output->name);
		return;
	}
	if (!switch_on(output)) {
		wlr_log(WLR_ERROR, "Cannot switch the screen %s on", output->name);
		return;
	}
	struct screen *screen = calloc(1, sizeof(*screen));
	if (screen == NULL) {
		wlr_log_errno(WLR_ERROR, "Cannot keep the screen %s", output->name);
		return;
	}
	screen->output = output;
	screen->frame.notify = on_frame;
	wl_signal_add(&output->events.frame, &screen->frame);
	screen->request_state.notify = on_request_state;
	wl_signal_add(&output->events.request_state, &screen->request_state);
	screen->destroy.notify = on_destroy;
	wl_signal_add(&output->events.destroy, &screen->destroy);
	wl_list_insert(&server->screens, &screen->link);

	screen->scene_output = wlr_scene_output_create(server->scene, output);
	struct wlr_output_layout_output *place = wlr_output_layout_add_auto(server->layout, output);
	wlr_scene_output_layout_add_output(server->scene_layout, place, screen->scene_output);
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
		screen->free = screens_box(server, screen);
	}
	wl_signal_emit_mutable(&server->events.screen_free, NULL);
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

struct screen *screens_at(struct server *server, double x, double y) {
	wlr_output_layout_closest_point(server->layout, NULL, x, y, &x, &y);
	return screens_of(server, wlr_output_layout_output_at(server->layout, x, y));
}

void screens_start(struct server *server) {
	const float ground[4] = {0.07f, 0.08f, 0.13f, 1.0f};
	wl_list_init(&server->screens);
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
	wlr_scene_node_destroy(&server->scene->tree.node);
}
