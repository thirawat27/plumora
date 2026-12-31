#include "draw/picture.h"

#include <stdio.h>
#include <stdlib.h>
#include <time.h>
#include <wlr/backend/interface.h>
#include <wlr/interfaces/wlr_ext_image_capture_source_v1.h>
#include <wlr/interfaces/wlr_output.h>
#include <wlr/render/allocator.h>
#include <wlr/render/swapchain.h>
#include <wlr/types/wlr_buffer.h>
#include <wlr/types/wlr_ext_image_copy_capture_v1.h>
#include <wlr/util/log.h>

#include "base/server.h"
#include "draw/scene.h"
#include "window/window.h"

// It has a scene of its own with nothing but the window, and a screen that nobody sees, just as large as the window.
struct picture {
	struct wlr_ext_image_capture_source_v1 source;
	struct window *window;
	struct wlr_scene *scene;
	struct wlr_scene_output *scene_output;
	struct wlr_backend backend;
	struct wlr_output output;
	unsigned watched; // how many look at it

	struct wl_listener frame;
};

struct picture_event {
	struct wlr_ext_image_capture_source_v1_frame_event base;
	struct wlr_buffer *buffer;
	struct timespec when;
};

static void draw(struct picture *picture) {
	const struct wlr_box *box = &picture->window->box;
	if (box->width <= 0 || box->height <= 0) {
		return;
	}
	struct wlr_output_state state;
	wlr_output_state_init(&state);
	wlr_output_state_set_enabled(&state, true);
	if (!picture->output.enabled || picture->output.width != box->width || picture->output.height != box->height) {
		wlr_output_state_set_custom_mode(&state, box->width, box->height, 0);
	}
	if (!wlr_scene_output_build_state(picture->scene_output, &state, NULL) ||
			!wlr_output_commit_state(&picture->output, &state)) {
		wlr_log(WLR_ERROR, "Cannot take a picture of a window");
	}
	wlr_output_state_finish(&state);
}

// So that the program goes on drawing, even when its window is not on any screen.
static void say_done(struct picture *picture) {
	struct timespec now;
	clock_gettime(CLOCK_MONOTONIC, &now);
	wlr_scene_output_send_frame_done(picture->scene_output, &now);
}

static void on_frame(struct wl_listener *listener, void *data) {
	struct picture *picture = wl_container_of(listener, picture, frame);
	if (picture->watched > 0 && wlr_scene_output_needs_frame(picture->scene_output)) {
		draw(picture);
		say_done(picture);
	}
}

static void source_start(struct wlr_ext_image_capture_source_v1 *source, bool with_cursors) {
	struct picture *picture = wl_container_of(source, picture, source);
	picture->watched++;
	if (picture->watched == 1) {
		draw(picture);
		say_done(picture);
	}
}

static void source_stop(struct wlr_ext_image_capture_source_v1 *source) {
	struct picture *picture = wl_container_of(source, picture, source);
	picture->watched--;
	if (picture->watched == 0) {
		struct wlr_output_state state;
		wlr_output_state_init(&state);
		wlr_output_state_set_enabled(&state, false);
		wlr_output_commit_state(&picture->output, &state);
		wlr_output_state_finish(&state);
	}
}

static void source_request_frame(struct wlr_ext_image_capture_source_v1 *source, bool schedule_frame) {
	struct picture *picture = wl_container_of(source, picture, source);
	if (picture->output.frame_pending) {
		wlr_output_send_frame(&picture->output);
	}
	if (schedule_frame) {
		wlr_output_update_needs_frame(&picture->output);
	}
}

static void source_copy_frame(struct wlr_ext_image_capture_source_v1 *source,
		struct wlr_ext_image_copy_capture_frame_v1 *frame, struct wlr_ext_image_capture_source_v1_frame_event *base) {
	struct picture *picture = wl_container_of(source, picture, source);
	struct picture_event *event = wl_container_of(base, event, base);
	if (wlr_ext_image_copy_capture_frame_v1_copy_buffer(frame, event->buffer, picture->output.renderer)) {
		wlr_ext_image_copy_capture_frame_v1_ready(frame, picture->output.transform, &event->when);
	}
}

static const struct wlr_ext_image_capture_source_v1_interface source_impl = {
	.start = source_start,
	.stop = source_stop,
	.request_frame = source_request_frame,
	.copy_frame = source_copy_frame,
};

static bool output_test(struct wlr_output *output, const struct wlr_output_state *state) {
	const uint32_t known = WLR_OUTPUT_STATE_BACKEND_OPTIONAL | WLR_OUTPUT_STATE_BUFFER | WLR_OUTPUT_STATE_ENABLED |
		WLR_OUTPUT_STATE_MODE;
	return (state->committed & ~known) == 0;
}

static bool output_commit(struct wlr_output *output, const struct wlr_output_state *state) {
	struct picture *picture = wl_container_of(output, picture, output);
	if ((state->committed & WLR_OUTPUT_STATE_ENABLED) != 0 && !state->enabled) {
		return true;
	}
	if ((state->committed & WLR_OUTPUT_STATE_MODE) != 0 &&
			wlr_output_configure_primary_swapchain(output, state, &output->swapchain)) {
		wlr_ext_image_capture_source_v1_set_constraints_from_swapchain(&picture->source, output->swapchain,
			output->renderer);
	}
	if ((state->committed & WLR_OUTPUT_STATE_BUFFER) == 0) {
		return false;
	}
	pixman_region32_t all;
	pixman_region32_init_rect(&all, 0, 0, state->buffer->width, state->buffer->height);
	struct picture_event event = {
		.base = {.damage = (state->committed & WLR_OUTPUT_STATE_DAMAGE) != 0 ? &state->damage : &all},
		.buffer = state->buffer,
	};
	clock_gettime(CLOCK_MONOTONIC, &event.when);
	wl_signal_emit_mutable(&picture->source.events.frame, &event.base);
	pixman_region32_fini(&all);
	return true;
}

static const struct wlr_output_impl output_impl = {
	.test = output_test,
	.commit = output_commit,
};

static const struct wlr_backend_impl backend_impl = {0};

struct picture *picture_create(struct window *window) {
	static unsigned last;
	struct server *server = window->server;
	struct picture *picture = calloc(1, sizeof(*picture));
	if (picture == NULL) {
		return NULL;
	}
	picture->window = window;
	wlr_ext_image_capture_source_v1_init(&picture->source, &source_impl);
	wlr_backend_init(&picture->backend, &backend_impl);
	picture->backend.buffer_caps = WLR_BUFFER_CAP_DMABUF | WLR_BUFFER_CAP_SHM;
	wlr_output_init(&picture->output, &picture->backend, &output_impl, server->loop, NULL);
	char name[32];
	snprintf(name, sizeof(name), "picture-%u", ++last);
	wlr_output_set_name(&picture->output, name);
	wlr_output_init_render(&picture->output, server->allocator, server->renderer);

	picture->scene = wlr_scene_create();
	window->kind->draw(window, &picture->scene->tree);
	picture->scene_output = wlr_scene_output_create(picture->scene, &picture->output);
	picture->frame.notify = on_frame;
	wl_signal_add(&picture->output.events.frame, &picture->frame);
	return picture;
}

void picture_destroy(struct picture *picture) {
	wl_list_remove(&picture->frame.link);
	wlr_ext_image_capture_source_v1_finish(&picture->source);
	wlr_scene_node_destroy(&picture->scene->tree.node);
	wlr_output_finish(&picture->output);
	wlr_backend_finish(&picture->backend);
	free(picture);
}

struct wlr_ext_image_capture_source_v1 *picture_source(struct picture *picture) {
	return &picture->source;
}
