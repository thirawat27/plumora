// Fingers for the tests: a touchscreen, a touchpad and a pen, and what a program hears of the first.
#ifndef PLUMORA_TEST_FINGER_H
#define PLUMORA_TEST_FINGER_H

#include <stdbool.h>
#include <stdint.h>
#include <wayland-client.h>

struct program;

struct fingers {
	struct plumora_trial_v1 *trial;
	struct wl_touch *touch; // or NULL when this program does not want to know of fingers
	struct wl_surface *on; // where the last one went down
	int x, y; // of the last one, in that surface
	uint32_t serial;
	unsigned downs, ups, cancels, frames;
};

struct fingers *fingers_start(struct program *program, bool knows);
void finger_down(struct program *program, struct fingers *fingers, int finger, int x, int y);
void finger_move(struct program *program, struct fingers *fingers, int finger, int x, int y);
void finger_up(struct program *program, struct fingers *fingers, int finger);

#endif
