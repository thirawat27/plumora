// The picture of a title in three pieces beside each other: one at the left end of the window, the name, which gives way
// when the window is narrow, and one at the right end. It also knows where its buttons and tabs are.
#ifndef LUMINUS_STRIP_H
#define LUMINUS_STRIP_H

#include "window/tabs.h"

struct wlr_buffer;
struct wlr_scene_buffer;
struct wlr_scene_tree;

enum {
	STRIP_PIECES = 3,
	STRIP_BUTTONS = 4, // and the first one is none
};

struct strip_place {
	int x, width;
};

struct strip {
	struct wlr_scene_buffer *pieces[STRIP_PIECES];
	int height; // in points
	int pixels[2]; // the size of the picture
	double scale; // how many of them a point has
	int widths[STRIP_PIECES];
	// Counted from the left end of the picture. The next ones belong to the picture that comes next.
	struct strip_place buttons[STRIP_BUTTONS], next_buttons[STRIP_BUTTONS];
	struct strip_place tabs[TABS_MOST], next_tabs[TABS_MOST];
};

void strip_create(struct strip *strip, struct wlr_scene_tree *tree);
void strip_clear(struct strip *strip);
// These are the widths of the pieces. The picture is as high as the title.
void strip_show(struct strip *strip, struct wlr_buffer *picture, const int widths[STRIP_PIECES], int height);
// The window is as wide as this.
void strip_put(struct strip *strip, int width);
// The button or the tab, from 1 on, this far from the left end of a window as wide as this, or 0.
int strip_button_at(const struct strip *strip, int width, double x);
int strip_tab_at(const struct strip *strip, int width, double x);

#endif
