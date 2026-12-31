#include "screen/mode.h"

#include <math.h>
#include <wlr/types/wlr_output.h>

// Texts are about as large as on a common screen: 110 dots for each inch, or 135 on a laptop, which is nearer to the
// eyes. Some screens say nonsense about their size, such as 160 to 90 for "16 to 9".
static float first_scale(int width, int height, int across, int down) {
	if (width <= 0 || height <= 0 || across < 100 || down < 60 || (across == 160 && (down == 90 || down == 100))) {
		return 1;
	}
	const double inches = hypot(across, down) / 25.4;
	const double dots = hypot(width, height) / inches;
	double scale = round(dots / (inches < 20 ? 135 : 110) * 4) / 4;
	// Settings and dialogs need this much room.
	while (scale > 1 && (width / scale < 1024 || height / scale < 600)) {
		scale -= 0.25;
	}
	return (float)(scale < 1 ? 1 : scale > 3 ? 3 : scale);
}

struct setup mode_first(const struct wlr_output *output) {
	struct setup setup = mode_now(output);
	const struct wlr_output_mode *mode = wlr_output_preferred_mode((struct wlr_output *)output);
	if (mode != NULL) {
		setup.width = mode->width;
		setup.height = mode->height;
		setup.refresh = mode->refresh;
	}
	setup.on = true;
	setup.scale = mode_scale(output, setup.width, setup.height);
	return setup;
}

float mode_scale(const struct wlr_output *output, int width, int height) {
	return first_scale(width, height, output->phys_width, output->phys_height);
}

bool mode_same(const struct setup *one, const struct setup *other) {
	return one->on == other->on && one->width == other->width && one->height == other->height &&
		one->refresh == other->refresh && one->scale == other->scale && one->transform == other->transform &&
		one->adaptive == other->adaptive && one->placed == other->placed && one->x == other->x && one->y == other->y;
}

struct setup mode_now(const struct wlr_output *output) {
	return (struct setup){
		.on = output->enabled,
		.width = output->width,
		.height = output->height,
		.refresh = output->refresh,
		.scale = output->scale,
		.transform = output->transform,
		.adaptive = output->adaptive_sync_status == WLR_OUTPUT_ADAPTIVE_SYNC_ENABLED,
	};
}

static bool commit(struct wlr_output *output, const struct setup *setup, struct wlr_output_mode *mode) {
	struct wlr_output_state state;
	wlr_output_state_init(&state);
	wlr_output_state_set_enabled(&state, setup->on);
	if (setup->on) {
		if (mode != NULL) {
			wlr_output_state_set_mode(&state, mode);
		} else if (setup->width > 0 && setup->height > 0) {
			wlr_output_state_set_custom_mode(&state, setup->width, setup->height, setup->refresh);
		}
		wlr_output_state_set_scale(&state, setup->scale);
		wlr_output_state_set_transform(&state, setup->transform);
		if (output->adaptive_sync_supported || !setup->adaptive) {
			wlr_output_state_set_adaptive_sync_enabled(&state, setup->adaptive);
		}
	}
	const bool done = wlr_output_commit_state(output, &state);
	wlr_output_state_finish(&state);
	return done;
}

bool mode_set(struct wlr_output *output, const struct setup *setup) {
	struct wlr_output_mode *mode, *same = NULL;
	wl_list_for_each(mode, &output->modes, link) {
		if (same == NULL && mode->width == setup->width && mode->height == setup->height &&
				mode->refresh == setup->refresh) {
			same = mode;
		}
	}
	return commit(output, setup, same);
}
