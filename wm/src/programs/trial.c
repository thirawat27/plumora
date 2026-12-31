#include "programs/trial.h"

#include <signal.h>
#include <time.h>
#include <stdio.h>
#include <string.h>
#include <wlr/backend/headless.h>
#include <wlr/backend/multi.h>
#include <wlr/interfaces/wlr_pointer.h>
#include <wlr/interfaces/wlr_tablet_tool.h>
#include <wlr/interfaces/wlr_touch.h>
#include <wlr/types/wlr_output.h>
#include <wlr/types/wlr_output_layout.h>
#include <wlr/util/log.h>

#include "luminus-trial-v1-protocol.h"

#include "base/server.h"
#include "screen/screen.h"

static struct server *owner;
static struct wl_event_source *signals[2];
static struct wl_listener new_output;

static bool is_plugged_in(const char *name) {
	const struct screen *screen;
	wl_list_for_each(screen, &owner->screens, link) {
		if (strcmp(screen->output->name, name) == 0) {
			return true;
		}
	}
	return false;
}

// It has the name of the one that was pulled out before, as if it were the same one.
static void on_new_output(struct wl_listener *listener, void *data) {
	struct wlr_output *output = data;
	char name[32];
	unsigned number = 1;
	do {
		snprintf(name, sizeof(name), "HEADLESS-%u", number++);
	} while (is_plugged_in(name));
	if (wlr_output_is_headless(output)) {
		wlr_output_set_name(output, name);
	}
}

static void plug_in(struct wlr_backend *backend, void *data) {
	if (wlr_backend_is_headless(backend)) {
		wlr_headless_add_output(backend, 1280, 720);
	}
}

static int on_plug_in(int number, void *data) {
	wlr_multi_for_each_backend(owner->backend, plug_in, NULL);
	return 0;
}

// The one with the highest number.
static int on_pull_out(int number, void *data) {
	struct wlr_output *last = NULL;
	const struct screen *screen;
	wl_list_for_each(screen, &owner->screens, link) {
		const char *name = screen->output->name;
		if (wlr_output_is_headless(screen->output) && (last == NULL || strlen(name) > strlen(last->name) ||
				(strlen(name) == strlen(last->name) && strcmp(name, last->name) > 0))) {
			last = screen->output;
		}
	}
	if (last != NULL) {
		wlr_output_destroy(last);
	}
	return 0;
}

// Fingers and a pen

static struct {
	struct wl_global *global;
	bool there;
	struct wlr_touch touch;
	struct wlr_pointer pad;
	struct wlr_tablet tablet;
	struct wlr_tablet_tool pen;
	unsigned fingers; // of a swipe or a pinch
} hands;

static uint32_t now(void) {
	struct timespec time;
	clock_gettime(CLOCK_MONOTONIC, &time);
	return (uint32_t)(time.tv_sec * 1000 + time.tv_nsec / 1000000);
}

// As parts of all screens, as devices tell it.
static double part_x(wl_fixed_t x) {
	struct wlr_box all;
	wlr_output_layout_get_box(owner->layout, NULL, &all);
	return all.width > 0 ? (wl_fixed_to_double(x) - all.x) / all.width : 0;
}

static double part_y(wl_fixed_t y) {
	struct wlr_box all;
	wlr_output_layout_get_box(owner->layout, NULL, &all);
	return all.height > 0 ? (wl_fixed_to_double(y) - all.y) / all.height : 0;
}

static void destroy(struct wl_client *client, struct wl_resource *resource) {
	wl_resource_destroy(resource);
}

static void touch_down(struct wl_client *client, struct wl_resource *resource, int32_t finger, wl_fixed_t x,
		wl_fixed_t y) {
	struct wlr_touch_down_event event = {&hands.touch, now(), finger, part_x(x), part_y(y)};
	wl_signal_emit_mutable(&hands.touch.events.down, &event);
}

static void touch_move(struct wl_client *client, struct wl_resource *resource, int32_t finger, wl_fixed_t x,
		wl_fixed_t y) {
	struct wlr_touch_motion_event event = {&hands.touch, now(), finger, part_x(x), part_y(y)};
	wl_signal_emit_mutable(&hands.touch.events.motion, &event);
}

static void touch_up(struct wl_client *client, struct wl_resource *resource, int32_t finger) {
	struct wlr_touch_up_event event = {&hands.touch, now(), finger};
	wl_signal_emit_mutable(&hands.touch.events.up, &event);
}

static void touch_cancel(struct wl_client *client, struct wl_resource *resource, int32_t finger) {
	struct wlr_touch_cancel_event event = {&hands.touch, now(), finger};
	wl_signal_emit_mutable(&hands.touch.events.cancel, &event);
}

static void touch_frame(struct wl_client *client, struct wl_resource *resource) {
	wl_signal_emit_mutable(&hands.touch.events.frame, NULL);
}

static void swipe_begin(struct wl_client *client, struct wl_resource *resource, uint32_t fingers) {
	hands.fingers = fingers;
	struct wlr_pointer_swipe_begin_event event = {&hands.pad, now(), fingers};
	wl_signal_emit_mutable(&hands.pad.events.swipe_begin, &event);
}

static void swipe_move(struct wl_client *client, struct wl_resource *resource, wl_fixed_t x, wl_fixed_t y) {
	struct wlr_pointer_swipe_update_event event = {
		.pointer = &hands.pad,
		.time_msec = now(),
		.fingers = hands.fingers,
		.dx = wl_fixed_to_double(x),
		.dy = wl_fixed_to_double(y),
	};
	wl_signal_emit_mutable(&hands.pad.events.swipe_update, &event);
}

static void swipe_end(struct wl_client *client, struct wl_resource *resource, uint32_t cancelled) {
	struct wlr_pointer_swipe_end_event event = {&hands.pad, now(), cancelled != 0};
	wl_signal_emit_mutable(&hands.pad.events.swipe_end, &event);
}

static void pinch_begin(struct wl_client *client, struct wl_resource *resource, uint32_t fingers) {
	hands.fingers = fingers;
	struct wlr_pointer_pinch_begin_event event = {&hands.pad, now(), fingers};
	wl_signal_emit_mutable(&hands.pad.events.pinch_begin, &event);
}

static void pinch_move(struct wl_client *client, struct wl_resource *resource, wl_fixed_t scale) {
	struct wlr_pointer_pinch_update_event event = {
		.pointer = &hands.pad,
		.time_msec = now(),
		.fingers = hands.fingers,
		.scale = wl_fixed_to_double(scale),
	};
	wl_signal_emit_mutable(&hands.pad.events.pinch_update, &event);
}

static void pinch_end(struct wl_client *client, struct wl_resource *resource, uint32_t cancelled) {
	struct wlr_pointer_pinch_end_event event = {&hands.pad, now(), cancelled != 0};
	wl_signal_emit_mutable(&hands.pad.events.pinch_end, &event);
}

static void hold_begin(struct wl_client *client, struct wl_resource *resource, uint32_t fingers) {
	struct wlr_pointer_hold_begin_event event = {&hands.pad, now(), fingers};
	wl_signal_emit_mutable(&hands.pad.events.hold_begin, &event);
}

static void hold_end(struct wl_client *client, struct wl_resource *resource, uint32_t cancelled) {
	struct wlr_pointer_hold_end_event event = {&hands.pad, now(), cancelled != 0};
	wl_signal_emit_mutable(&hands.pad.events.hold_end, &event);
}

static void pen_near(struct wl_client *client, struct wl_resource *resource, uint32_t near, wl_fixed_t x, wl_fixed_t y) {
	struct wlr_tablet_tool_proximity_event event = {
		.tablet = &hands.tablet,
		.tool = &hands.pen,
		.time_msec = now(),
		.x = part_x(x),
		.y = part_y(y),
		.state = near != 0 ? WLR_TABLET_TOOL_PROXIMITY_IN : WLR_TABLET_TOOL_PROXIMITY_OUT,
	};
	wl_signal_emit_mutable(&hands.tablet.events.proximity, &event);
}

static void pen_move(struct wl_client *client, struct wl_resource *resource, wl_fixed_t x, wl_fixed_t y,
		wl_fixed_t pressure) {
	struct wlr_tablet_tool_axis_event event = {
		.tablet = &hands.tablet,
		.tool = &hands.pen,
		.time_msec = now(),
		.updated_axes = WLR_TABLET_TOOL_AXIS_X | WLR_TABLET_TOOL_AXIS_Y | WLR_TABLET_TOOL_AXIS_PRESSURE,
		.x = part_x(x),
		.y = part_y(y),
		.pressure = wl_fixed_to_double(pressure),
	};
	wl_signal_emit_mutable(&hands.tablet.events.axis, &event);
}

static void pen_tip(struct wl_client *client, struct wl_resource *resource, uint32_t down) {
	struct wlr_tablet_tool_tip_event event = {
		.tablet = &hands.tablet,
		.tool = &hands.pen,
		.time_msec = now(),
		.state = down != 0 ? WLR_TABLET_TOOL_TIP_DOWN : WLR_TABLET_TOOL_TIP_UP,
	};
	wl_signal_emit_mutable(&hands.tablet.events.tip, &event);
}

static void pen_button(struct wl_client *client, struct wl_resource *resource, uint32_t button, uint32_t down) {
	struct wlr_tablet_tool_button_event event = {
		.tablet = &hands.tablet,
		.tool = &hands.pen,
		.time_msec = now(),
		.button = button,
		.state = down != 0 ? WLR_BUTTON_PRESSED : WLR_BUTTON_RELEASED,
	};
	wl_signal_emit_mutable(&hands.tablet.events.button, &event);
}

static const struct luminus_trial_v1_interface trial_impl = {
	.destroy = destroy,
	.touch_down = touch_down,
	.touch_move = touch_move,
	.touch_up = touch_up,
	.touch_cancel = touch_cancel,
	.touch_frame = touch_frame,
	.swipe_begin = swipe_begin,
	.swipe_move = swipe_move,
	.swipe_end = swipe_end,
	.pinch_begin = pinch_begin,
	.pinch_move = pinch_move,
	.pinch_end = pinch_end,
	.hold_begin = hold_begin,
	.hold_end = hold_end,
	.pen_near = pen_near,
	.pen_move = pen_move,
	.pen_tip = pen_tip,
	.pen_button = pen_button,
};

static void plug_in_hands(void) {
	static const struct wlr_touch_impl touch_impl = {.name = "trial"};
	static const struct wlr_pointer_impl pad_impl = {.name = "trial"};
	static const struct wlr_tablet_impl tablet_impl = {.name = "trial"};
	hands.there = true;
	wlr_touch_init(&hands.touch, &touch_impl, "Trial touchscreen");
	wlr_pointer_init(&hands.pad, &pad_impl, "Trial touchpad");
	wlr_tablet_init(&hands.tablet, &tablet_impl, "Trial tablet");
	hands.pen = (struct wlr_tablet_tool){.type = WLR_TABLET_TOOL_TYPE_PEN, .pressure = true};
	wl_signal_init(&hands.pen.events.destroy);
	wl_signal_emit_mutable(&owner->backend->events.new_input, &hands.touch.base);
	wl_signal_emit_mutable(&owner->backend->events.new_input, &hands.pad.base);
	wl_signal_emit_mutable(&owner->backend->events.new_input, &hands.tablet.base);
}

static void on_bind(struct wl_client *client, void *data, uint32_t version, uint32_t id) {
	struct wl_resource *resource = wl_resource_create(client, &luminus_trial_v1_interface, (int)version, id);
	if (resource == NULL) {
		wl_client_post_no_memory(client);
		return;
	}
	wl_resource_set_implementation(resource, &trial_impl, NULL, NULL);
	if (!hands.there) {
		plug_in_hands();
	}
}

void trial_start(struct server *server) {
	owner = server;
	new_output.notify = on_new_output;
	// Before the part that keeps the screens hears of it.
	wl_list_insert(&server->backend->events.new_output.listener_list, &new_output.link);
	signals[0] = wl_event_loop_add_signal(server->loop, SIGUSR1, on_plug_in, NULL);
	signals[1] = wl_event_loop_add_signal(server->loop, SIGUSR2, on_pull_out, NULL);
	hands.global = wl_global_create(server->display, &luminus_trial_v1_interface, 1, NULL, on_bind);
	if (hands.global == NULL) {
		wlr_log_errno(WLR_ERROR, "Cannot make fingers for the tests");
	}
}

void trial_finish(struct server *server) {
	wl_list_remove(&new_output.link);
	if (hands.there) {
		wl_signal_emit_mutable(&hands.pen.events.destroy, &hands.pen);
		wlr_tablet_finish(&hands.tablet);
		wlr_pointer_finish(&hands.pad);
		wlr_touch_finish(&hands.touch);
	}
	for (int at = 0; at < 2; at++) {
		if (signals[at] != NULL) {
			wl_event_source_remove(signals[at]);
		}
	}
}
