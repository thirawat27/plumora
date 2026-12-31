// How one screen is set up: its size, how large things are on it, which way it is turned, and where it lies.
#ifndef LUMINUS_MODE_H
#define LUMINUS_MODE_H

#include <stdbool.h>
#include <wayland-server-protocol.h>

struct wlr_output;

struct setup {
	bool on;
	int width, height, refresh; // in dots and mHz
	float scale;
	enum wl_output_transform transform;
	bool adaptive; // it waits for the pictures of a game, and not the other way around
	bool placed; // otherwise it goes to the right of the others
	int x, y;
};

// For a screen that nobody has set up yet.
struct setup mode_first(const struct wlr_output *output);
// How large things are with this size, when nobody has said it.
float mode_scale(const struct wlr_output *output, int width, int height);
bool mode_same(const struct setup *one, const struct setup *other);
// As it is now, without its place.
struct setup mode_now(const struct wlr_output *output);
// False when the screen cannot do it. Then nothing has changed.
bool mode_set(struct wlr_output *output, const struct setup *setup);

#endif
