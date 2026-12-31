#include "screen/zoom.h"

#include <wlr/render/allocator.h>
#include <wlr/render/pass.h>
#include <wlr/render/swapchain.h>
#include <wlr/render/wlr_renderer.h>
#include <wlr/render/wlr_texture.h>
#include <wlr/types/wlr_cursor.h>
#include <wlr/types/wlr_output.h>
#include <wlr/types/wlr_output_layout.h>
#include <wlr/util/log.h>
#include <wlr/util/transform.h>

#include "base/server.h"
#include "draw/scene.h"

static const double step = 1.25, most = 16;

static struct {
	struct server *server;
	double times; // how much larger, or 1 while it is off
	double last; // before it was turned off
	struct wlr_output *output; // the screen with the glass, or NULL
	struct wlr_swapchain *pictures; // of that screen as it would be without the glass, or NULL
	struct wl_listener gone;
	struct wl_listener move;
} parts = {.times = 1, .last = 2};

static void let_go(void) {
	if (parts.output != NULL) {
		wl_list_remove(&parts.gone.link);
	}
	wlr_swapchain_destroy(parts.pictures);
	parts.pictures = NULL;
	parts.output = NULL;
}

static void on_gone(struct wl_listener *listener, void *data) {
	let_go();
}

// Every dot of it changes, and whoever takes pictures of this screen hears of it.
static void draw_again(struct wlr_output *output) {
	pixman_region32_t all;
	pixman_region32_init_rect(&all, 0, 0, (unsigned)output->width, (unsigned)output->height);
	struct wlr_output_event_damage event = {.output = output, .damage = &all};
	wl_signal_emit_mutable(&output->events.damage, &event);
	pixman_region32_fini(&all);
}

static void lay_down(void) {
	struct wlr_output *output = parts.output;
	if (output != NULL) {
		let_go();
		wlr_output_lock_software_cursors(output, false);
		draw_again(output);
	}
}

// To the screen where the pointer is now.
static void follow(void) {
	const struct wlr_cursor *cursor = parts.server->cursor;
	struct wlr_output *output = wlr_output_layout_output_at(parts.server->layout, cursor->x, cursor->y);
	if (output == NULL || output == parts.output) {
		return;
	}
	lay_down();
	parts.output = output;
	parts.gone.notify = on_gone;
	wl_signal_add(&output->events.destroy, &parts.gone);
	// The card would draw the pointer as small as ever.
	wlr_output_lock_software_cursors(output, true);
	draw_again(output);
}

bool zoom_is_on(void) {
	return parts.times > 1;
}

// Also when the pointer itself is not seen.
static void on_move(struct wl_listener *listener, void *data) {
	if (!zoom_is_on()) {
		return;
	}
	follow();
	if (parts.output != NULL) {
		draw_again(parts.output);
	}
}

static void set(double times) {
	parts.times = times < 1 ? 1 : times > most ? most : times;
	if (!zoom_is_on()) {
		lay_down();
		return;
	}
	parts.last = parts.times;
	on_move(NULL, NULL);
}

void zoom_set(bool on) {
	set(on ? parts.last : 1);
}

void zoom_step(struct server *server, uint32_t back) {
	const double times = back != 0 ? parts.times / step : parts.times * step;
	set(times < 1.01 ? 1 : times); // After as many steps back as there were steps nearer all is as usual.
}

// The part that is seen. The pointer stays at the same place of the screen, so that it reaches every corner.
static struct wlr_fbox part_of(struct wlr_output *output) {
	const struct wlr_cursor *cursor = parts.server->cursor;
	struct wlr_box place;
	int width, height;
	wlr_output_layout_get_box(parts.server->layout, output, &place);
	wlr_output_transformed_resolution(output, &width, &height);
	const double rest = 1 - 1 / parts.times;
	struct wlr_fbox part = {
		.x = (cursor->x - place.x) / place.width * width * rest,
		.y = (cursor->y - place.y) / place.height * height * rest,
		.width = width / parts.times,
		.height = height / parts.times,
	};
	wlr_fbox_transform(&part, &part, wlr_output_transform_invert(output->transform), width, height);
	return part;
}

// Without its first picture nobody knows yet what a picture of this screen is like.
static bool find_pictures(const struct wlr_output *output) {
	if (parts.pictures != NULL &&
			(parts.pictures->width != output->width || parts.pictures->height != output->height)) {
		wlr_swapchain_destroy(parts.pictures);
		parts.pictures = NULL;
	}
	if (parts.pictures == NULL && output->swapchain != NULL) {
		parts.pictures = wlr_swapchain_create(parts.server->allocator, output->width, output->height,
			&output->swapchain->format);
	}
	return parts.pictures != NULL;
}

static bool enlarge(struct wlr_output *output, struct wlr_buffer *picture) {
	struct wlr_texture *texture = wlr_texture_from_buffer(output->renderer, picture);
	if (texture == NULL) {
		return false;
	}
	struct wlr_output_state state;
	wlr_output_state_init(&state);
	struct wlr_render_pass *pass = wlr_output_begin_render_pass(output, &state, NULL);
	bool done = pass != NULL;
	if (done) {
		wlr_render_pass_add_texture(pass, &(struct wlr_render_texture_options){
			.texture = texture,
			.src_box = part_of(output),
			.dst_box = {0, 0, output->width, output->height},
			.filter_mode = WLR_SCALE_FILTER_BILINEAR,
			.blend_mode = WLR_RENDER_BLEND_MODE_NONE,
		});
		done = wlr_render_pass_submit(pass) && wlr_output_commit_state(output, &state);
	}
	wlr_output_state_finish(&state);
	wlr_texture_destroy(texture);
	return done;
}

bool zoom_draw(struct wlr_scene_output *scene_output) {
	struct wlr_output *output = scene_output->output;
	if (parts.output == output) {
		follow(); // The pointer has left it, and that is why it is drawn.
	}
	if (parts.output != output || !find_pictures(output)) {
		return false;
	}
	if (!wlr_scene_output_needs_frame(scene_output)) {
		return true;
	}
	struct wlr_output_state state;
	wlr_output_state_init(&state);
	const struct wlr_scene_output_state_options options = {.swapchain = parts.pictures};
	const bool done = wlr_scene_output_build_state(scene_output, &state, &options) && state.buffer != NULL &&
		enlarge(output, state.buffer);
	wlr_output_state_finish(&state);
	if (!done) {
		wlr_log(WLR_ERROR, "Cannot show the screen %s larger", output->name);
		parts.times = 1;
		lay_down();
	}
	return done;
}

void zoom_start(struct server *server) {
	parts.server = server;
	parts.move.notify = on_move;
	wl_signal_add(&server->cursor->events.frame, &parts.move);
}

void zoom_finish(struct server *server) {
	wl_list_remove(&parts.move.link);
	parts.times = 1;
	let_go();
}
