// A title without a program that draws it: a button to hide the window, one to fill the screen and one to close it, and
// the tabs of windows that share a place. It has no names, since letters need more than a window manager has.
#ifndef LUMINUS_PLAIN_H
#define LUMINUS_PLAIN_H

#include <stdbool.h>
#include <stdint.h>

#include "window/strip.h"

struct wlr_buffer;

// All that a picture depends on.
struct plain_look {
	int width, height; // of the title
	double scale;
	uint32_t signs; // the color of the buttons, 0xrrggbb
	bool active, filled, calls;
	int tabs, own; // how many, and the number of its own from 0 on
	uint32_t calling; // a bit for each tab whose window calls
	int button, tab; // below the pointer: the number of the button, and that of the tab from 1 on
	bool down;
};

struct plain_picture {
	struct wlr_buffer *buffer; // NULL when there was no memory for it. Whoever gets it drops it.
	int left, name, right; // as in luminus_frame_v1
	struct strip_place buttons[3];
	int tab; // the width of each
};

bool plain_same(const struct plain_look *one, const struct plain_look *other);
struct plain_picture plain_draw(const struct plain_look *look);

#endif
