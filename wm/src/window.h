// One window, whether it speaks Wayland or X11: where it is and what it is told. windows.h has all of them together.
#ifndef PLUMORA_WINDOW_H
#define PLUMORA_WINDOW_H

#include <stdbool.h>
#include <stdint.h>
#include <wayland-server-core.h>
#include <wlr/util/box.h>

#include "screen.h"
#include "server.h"

struct frame;
struct window;

struct space;

// Where a window was when its screen went. It goes back there when that screen comes again.
struct home {
	char screen[SCREEN_NAME]; // empty when it is not away from home
	unsigned number; // of the workspace
	struct wlr_box box, before;
	bool seen; // whether that workspace was the one that the screen showed
};

struct limits {
	int least_width, least_height;
	int most_width, most_height; // 0 is no limit
};

// How a window of one kind is spoken to.
struct window_kind {
	struct wlr_surface *(*surface)(const struct window *window);
	const char *(*title)(const struct window *window);
	const char *(*program)(const struct window *window);
	struct limits (*limits)(const struct window *window);
	// The number that its answer will have, or 0 when it does not answer.
	uint32_t (*place)(struct window *window, const struct wlr_box *box);
	uint32_t (*tell)(struct window *window); // that it is active, maximized, fullscreen or being resized
	void (*close)(struct window *window);
	// Puts what it shows into another tree as well.
	void (*draw)(struct window *window, struct wlr_scene_tree *tree);
};

struct window {
	enum owner owner; // OWNER_WINDOW
	struct wl_list link; // server.windows, while it is shown
	struct server *server;
	const struct window_kind *kind;
	void *own; // of its kind

	struct wlr_scene_tree *tree;
	struct space *space; // NULL only without any screen
	struct home home;
	struct wlr_box box; // where it is, without its frame and shadow
	struct wlr_box wanted; // where it will be once it has answered
	struct wlr_box before; // where it was before it filled something, or took a part of the screen
	uint32_t waiting; // the number of the answer, or 0
	uint32_t edges; // enum wlr_edges that move while it is resized

	bool shown;
	bool active;
	bool maximized;
	bool fullscreen;
	bool minimized;
	bool seen; // not minimized, and on a workspace that its screen shows
	bool carried; // by the pointer, also to another workspace
	bool on_top; // in front of all windows that are not
	uint32_t side; // enum wlr_edges: the half or the quarter of the screen that it takes, or 0
	bool put_away; // to show the desktop
	bool framed; // we draw its frame, not the program
	bool resized; // by the pointer, right now
	struct frame *frame; // or NULL

	struct {
		struct wl_signal change; // its title, its program or its state
		struct wl_signal placed; // it has another place or a new picture
		struct wl_signal hidden;
	} events;
	struct window *parent; // for a dialog, or NULL
};

void window_init(struct window *window, struct server *server, const struct window_kind *kind, void *own);
// Without its events nobody may listen any more.
void window_finish(struct window *window);

// Asks it to take this place. It moves when it has a picture of the new size, so that nothing flickers.
void window_place(struct window *window, struct wlr_box box);
// Moves it at once.
void window_move(struct window *window, int x, int y);
// It has a new picture of this size, as the answer to this number.
void window_answered(struct window *window, int width, int height, uint32_t number);

void window_tell(struct window *window);

// What the frame takes around the window.
struct margins {
	int left, top, right, bottom;
};
struct margins window_margins(const struct window *window);
// From the place of the window to that of its frame, and back.
struct wlr_box window_outside(const struct window *window, struct wlr_box box);
struct wlr_box window_inside(const struct window *window, struct wlr_box box);

struct wlr_box window_within_limits(const struct window *window, struct wlr_box box, uint32_t edges);

#endif
