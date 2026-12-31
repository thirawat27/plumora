// The outside of a window: its shadow, its round corners, its line and its title, and what the pointer does there.
#ifndef LUMINUS_FRAME_H
#define LUMINUS_FRAME_H

#include <stdbool.h>
#include <stdint.h>

struct window;
struct wlr_scene_tree;

// How round the corners of a window are, and of everything that stands for one.
enum { WINDOW_RADIUS = 12 };

// From now on the window looks the way it is to look. What it shows itself is in this tree.
void frame_follow(struct window *window, struct wlr_scene_tree *inside);

// The pointer is on the frame of this window, or with NULL on no frame. Returns the name of its shape.
const char *frame_point(struct window *window, double x, double y);

// What begins when the button goes down where the pointer is.
struct grip {
	enum {
		GRIP_NONE,
		GRIP_MOVE,
		GRIP_RESIZE,
		GRIP_TAB,
	} kind;
	uint32_t edges;
	struct window *window; // of the tab
};
struct grip frame_press(uint32_t time);
// Asks for the menu of the window, or of the one whose tab is here. Beside the title nothing happens.
void frame_ask_menu(struct window *window, double x, double y);
// The window whose tab is here on the title of this one, or NULL.
struct window *frame_tab_at(const struct window *window, double x, double y);
// The window of which a button is held down, or NULL.
struct window *frame_held(void);
// The button does what it says if the pointer is still on it.
void frame_release(void);

#endif
