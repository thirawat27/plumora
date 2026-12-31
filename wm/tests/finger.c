#include "finger.h"

#include "luminus-trial-v1-client.h"
#include "program.h"

static void on_down(void *data, struct wl_touch *touch, uint32_t serial, uint32_t time, struct wl_surface *surface,
		int32_t id, wl_fixed_t x, wl_fixed_t y) {
	struct fingers *fingers = data;
	fingers->on = surface;
	fingers->x = wl_fixed_to_int(x);
	fingers->y = wl_fixed_to_int(y);
	fingers->serial = serial;
	fingers->downs++;
}
static void on_up(void *data, struct wl_touch *touch, uint32_t serial, uint32_t time, int32_t id) {
	((struct fingers *)data)->ups++;
}
static void on_motion(void *data, struct wl_touch *touch, uint32_t time, int32_t id, wl_fixed_t x, wl_fixed_t y) {
	((struct fingers *)data)->x = wl_fixed_to_int(x);
	((struct fingers *)data)->y = wl_fixed_to_int(y);
}
static void on_frame(void *data, struct wl_touch *touch) {
	((struct fingers *)data)->frames++;
}
static void on_cancel(void *data, struct wl_touch *touch) {
	((struct fingers *)data)->cancels++;
}
static const struct wl_touch_listener touch_listener = {
	.down = on_down,
	.up = on_up,
	.motion = on_motion,
	.frame = on_frame,
	.cancel = on_cancel,
};

struct fingers *fingers_start(struct program *program, bool knows) {
	struct fingers *fingers = calloc(1, sizeof(*fingers));
	CHECK(fingers != NULL && program->trial_name != 0);
	fingers->trial = wl_registry_bind(program->registry, program->trial_name, &luminus_trial_v1_interface, 1);
	program_settle(program);
	if (knows) {
		fingers->touch = wl_seat_get_touch(program->seat);
		wl_touch_add_listener(fingers->touch, &touch_listener, fingers);
		program_settle(program);
	}
	return fingers;
}

void finger_down(struct program *program, struct fingers *fingers, int finger, int x, int y) {
	luminus_trial_v1_touch_down(fingers->trial, finger, wl_fixed_from_int(x), wl_fixed_from_int(y));
	luminus_trial_v1_touch_frame(fingers->trial);
	program_settle(program);
}

void finger_move(struct program *program, struct fingers *fingers, int finger, int x, int y) {
	luminus_trial_v1_touch_move(fingers->trial, finger, wl_fixed_from_int(x), wl_fixed_from_int(y));
	luminus_trial_v1_touch_frame(fingers->trial);
	program_settle(program);
}

void finger_up(struct program *program, struct fingers *fingers, int finger) {
	luminus_trial_v1_touch_up(fingers->trial, finger);
	luminus_trial_v1_touch_frame(fingers->trial);
	program_settle(program);
}

void fingers_begin(struct program *program, struct fingers *fingers, unsigned count) {
	luminus_trial_v1_swipe_begin(fingers->trial, count);
	program_settle(program);
}

void fingers_go(struct program *program, struct fingers *fingers, int x, int y) {
	for (int step = 0; step < 10; step++) {
		luminus_trial_v1_swipe_move(fingers->trial, wl_fixed_from_double(x / 10.0), wl_fixed_from_double(y / 10.0));
	}
	program_settle(program);
}

void fingers_end(struct program *program, struct fingers *fingers, bool cancelled) {
	luminus_trial_v1_swipe_end(fingers->trial, cancelled);
	program_settle(program);
}

void fingers_swipe(struct program *program, struct fingers *fingers, unsigned count, int x, int y) {
	fingers_begin(program, fingers, count);
	fingers_go(program, fingers, x, y);
	fingers_end(program, fingers, false);
}

void fingers_pinch(struct program *program, struct fingers *fingers, unsigned count, double scale) {
	luminus_trial_v1_pinch_begin(fingers->trial, count);
	for (int step = 1; step <= 10; step++) {
		luminus_trial_v1_pinch_move(fingers->trial, wl_fixed_from_double(1 + (scale - 1) * step / 10));
	}
	luminus_trial_v1_pinch_end(fingers->trial, 0);
	program_settle(program);
}
