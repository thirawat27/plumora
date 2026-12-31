// Fingers for the tests: a touchscreen, a touchpad and a pen, and what a program hears of the first.
#ifndef LUMINUS_TEST_FINGER_H
#define LUMINUS_TEST_FINGER_H

#include <stdbool.h>
#include <stdint.h>
#include <wayland-client.h>

struct program;

struct fingers {
	struct luminus_trial_v1 *trial;
	struct wl_touch *touch; // or NULL when this program does not want to know of fingers
	struct wl_surface *on; // where the last one went down
	int x, y; // of the last one, in that surface
	uint32_t serial;
	unsigned downs, ups, cancels, frames;
};

struct fingers *fingers_start(struct program *program, bool knows);
void finger_down(struct program *program, struct fingers *fingers, int finger, int x, int y);
void finger_move(struct program *program, struct fingers *fingers, int finger, int x, int y);
// Fingers on the touchpad, from the beginning to the end, in small steps. With less than 0 to the left or up.
void fingers_swipe(struct program *program, struct fingers *fingers, unsigned count, int x, int y);
void fingers_pinch(struct program *program, struct fingers *fingers, unsigned count, double scale);
// Only a part of it.
void fingers_begin(struct program *program, struct fingers *fingers, unsigned count);
void fingers_go(struct program *program, struct fingers *fingers, int x, int y);
void fingers_end(struct program *program, struct fingers *fingers, bool cancelled);
void finger_up(struct program *program, struct fingers *fingers, int finger);

#endif
