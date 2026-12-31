// The pictures that a program of the tests takes: see program.h.
#include <math.h>
#include <poll.h>

#include "ext-image-capture-source-v1-client.h"
#include "ext-image-copy-capture-v1-client.h"
#include "program.h"

struct camera {
	int width, height;
	bool ready, failed, stopped;
};

static void on_size(void *data, struct ext_image_copy_capture_session_v1 *session, uint32_t width, uint32_t height) {
	((struct camera *)data)->width = (int)width;
	((struct camera *)data)->height = (int)height;
}
static void on_shm(void *data, struct ext_image_copy_capture_session_v1 *session, uint32_t format) {
}
static void on_device(void *data, struct ext_image_copy_capture_session_v1 *session, struct wl_array *device) {
}
static void on_dmabuf(void *data, struct ext_image_copy_capture_session_v1 *session, uint32_t format,
		struct wl_array *modifiers) {
}
static void on_done(void *data, struct ext_image_copy_capture_session_v1 *session) {
}
static void on_stopped(void *data, struct ext_image_copy_capture_session_v1 *session) {
	((struct camera *)data)->stopped = true;
}
static const struct ext_image_copy_capture_session_v1_listener session_listener = {
	.buffer_size = on_size,
	.shm_format = on_shm,
	.dmabuf_device = on_device,
	.dmabuf_format = on_dmabuf,
	.done = on_done,
	.stopped = on_stopped,
};

static void on_transform(void *data, struct ext_image_copy_capture_frame_v1 *frame, uint32_t transform) {
}
static void on_damage(void *data, struct ext_image_copy_capture_frame_v1 *frame, int32_t x, int32_t y, int32_t width,
		int32_t height) {
}
static void on_time(void *data, struct ext_image_copy_capture_frame_v1 *frame, uint32_t high, uint32_t low,
		uint32_t rest) {
}
static void on_frame_ready(void *data, struct ext_image_copy_capture_frame_v1 *frame) {
	((struct camera *)data)->ready = true;
}
static void on_failed(void *data, struct ext_image_copy_capture_frame_v1 *frame, uint32_t why) {
	((struct camera *)data)->failed = true;
}
static const struct ext_image_copy_capture_frame_v1_listener frame_listener = {
	.transform = on_transform,
	.damage = on_damage,
	.presentation_time = on_time,
	.ready = on_frame_ready,
	.failed = on_failed,
};

// Without dots when nothing new is drawn for this long, in milliseconds. With 0 it waits.
static struct shot shoot(struct program *program, struct ext_image_capture_source_v1 *source, int patience) {
	struct camera camera = {0};
	struct ext_image_copy_capture_session_v1 *session =
		ext_image_copy_capture_manager_v1_create_session(program->cameras, source, 0);
	ext_image_copy_capture_session_v1_add_listener(session, &session_listener, &camera);
	program_settle(program);
	CHECK(!camera.stopped && camera.width > 0 && camera.height > 0);

	struct shot shot = {.width = camera.width, .height = camera.height};
	struct wl_buffer *buffer = program_buffer(program, shot.width, shot.height, WL_SHM_FORMAT_XRGB8888, &shot.dots);
	struct ext_image_copy_capture_frame_v1 *frame = ext_image_copy_capture_session_v1_create_frame(session);
	ext_image_copy_capture_frame_v1_add_listener(frame, &frame_listener, &camera);
	ext_image_copy_capture_frame_v1_attach_buffer(frame, buffer);
	ext_image_copy_capture_frame_v1_damage_buffer(frame, 0, 0, shot.width, shot.height);
	ext_image_copy_capture_frame_v1_capture(frame);
	for (int waited = 0; !camera.ready && !camera.failed && (patience == 0 || waited < patience); waited += 5) {
		CHECK(patience == 0 ? wl_display_dispatch(program->display) >= 0 : wl_display_roundtrip(program->display) >= 0);
		poll(NULL, 0, patience == 0 ? 0 : 5);
	}
	CHECK(camera.ready || (patience != 0 && !camera.failed));
	if (!camera.ready) {
		shot.dots = NULL;
	}
	ext_image_copy_capture_frame_v1_destroy(frame);
	ext_image_copy_capture_session_v1_destroy(session);
	ext_image_capture_source_v1_destroy(source);
	wl_buffer_destroy(buffer);
	program_settle(program);
	return shot;
}

struct shot shot_screen(struct program *program) {
	return shoot(program, ext_output_image_capture_source_manager_v1_create_source(program->screens, program->output), 0);
}

bool shot_waits(struct program *program) {
	return shoot(program, ext_output_image_capture_source_manager_v1_create_source(program->screens, program->output), 300)
		.dots == NULL;
}

struct shot shot_window(struct program *program, struct ext_foreign_toplevel_handle_v1 *name) {
	return shoot(program, ext_foreign_toplevel_image_capture_source_manager_v1_create_source(program->pictures, name), 0);
}

uint32_t shot_dot(const struct shot *shot, int x, int y) {
	CHECK(x >= 0 && y >= 0 && x < shot->width && y < shot->height);
	return shot->dots[y * shot->width + x] | 0xff000000;
}

bool shot_find(const struct shot *shot, uint32_t color, int box[4]) {
	bool found = false;
	for (int y = 0; y < shot->height; y++) {
		for (int x = 0; x < shot->width; x++) {
			if (shot_dot(shot, x, y) != color) {
				continue;
			}
			if (!found) {
				box[0] = box[2] = x;
				box[1] = box[3] = y;
				found = true;
			}
			box[0] = x < box[0] ? x : box[0];
			box[2] = x > box[2] ? x : box[2];
			box[3] = y;
		}
	}
	return found;
}

bool shot_is_round(const struct shot *shot, uint32_t color, const int box[4], int radius) {
	for (int corner = 0; corner < 4; corner++) {
		bool right = corner % 2 == 1, bottom = corner / 2 == 1;
		int wrong = 0, mixed = 0;
		for (int at = 0; at < (radius + 1) * (radius + 1); at++) {
			int across = at % (radius + 1), down = at / (radius + 1);
			uint32_t dot = shot_dot(shot, right ? box[2] - across : box[0] + across, bottom ? box[3] - down : box[1] + down);
			double x = radius - across - 0.5, y = radius - down - 0.5;
			double beyond = across < radius && down < radius ? sqrt(x * x + y * y) - radius : -1;
			// A dot right on the edge may be either.
			wrong += beyond > 0.8 ? dot == color : beyond < -0.8 && dot != color;
			mixed += dot != color && dot != shot_dot(shot, right ? box[2] + 1 : box[0] - 1, bottom ? box[3] : box[1]);
		}
		if (wrong > 0 || (radius > 0 && mixed == 0)) {
			fprintf(stderr, "corner %d: %d dots are wrong, %d are at the edge\n", corner, wrong, mixed);
			return false;
		}
	}
	return true;
}
