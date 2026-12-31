// One window, whether it speaks Wayland or X11: where it is and what it is told. windows.h has all of them together.
#ifndef LUMINUS_WINDOW_H
#define LUMINUS_WINDOW_H

#include <stdbool.h>
#include <stdint.h>
#include <sys/types.h>
#include <wayland-server-core.h>
#include <wlr/util/box.h>

#include "base/server.h"
#include "screen/screen.h"

struct frame;
struct tab;
struct window;

struct space;

// Where a window was when its screen went. It goes back there when that screen comes again.
struct home {
	char screen[SCREEN_NAME]; // empty when it is not away from home
	unsigned number; // of the workspace
	struct wlr_box box, before;
	bool seen; // whether that workspace was the one that the screen showed
};

// How a window lies among those that arrange themselves: see tile.h.
struct tile {
	struct wl_list link; // server.tiles, while it is shown
	const struct space *space; // where it has this place
	unsigned column; // the number of the one that it is in, while they are in a row
	double width; // the part of the screen that its column takes, or 0 while nobody has said anything
	bool on; // it is arranged
	bool loose; // somebody has let it loose
	bool waits; // it has no room on the screen now
	struct wlr_box box; // its place, with its frame
	struct wl_listener change;
	struct wl_listener hidden;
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
	// That of its program, or 0 when nobody knows it.
	pid_t (*process)(const struct window *window);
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

	const char *identifier; // on the list of windows, or NULL
	bool shown;
	bool active;
	bool calls; // somebody should look at it: see attention.h
	bool maximized;
	bool fullscreen;
	bool minimized; // and with it all of its dialogs
	bool seen; // not minimized, and on a workspace that its screen shows
	bool carried; // by the pointer, also to another workspace
	bool on_top; // in front of all windows that are not
	bool on_bottom; // or behind them
	struct tile tile;
	// enum wlr_edges: the half or the quarter of the screen that it takes, or 0. With both ends it goes from one to the
	// other, and is as long as before the other way.
	uint32_t side;
	bool put_away; // to show the desktop
	bool aside; // it is called from any workspace: see aside.h
	bool everywhere; // it comes along to every workspace of its screen, with its dialogs
	bool rolled; // only its title is seen: see window_is_rolled
	struct tab *tab; // or NULL while it shares its place with nobody: see tabs.h
	bool covered; // by another one that has the same place
	bool framed; // we draw its frame, not the program
	bool resized; // by the pointer, right now
	bool fixed; // neither the pointer nor a bar moves it
	bool deaf; // to its program, which wants to be used or to be somewhere else
	bool unlisted; // bars do not hear of it
	bool passed_over; // by Alt+Tab
	bool takes_keys; // also those that belong to the window manager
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
// The one that an action is about: the one that is used, unless somebody has said another one. It may be NULL.
struct window *window_meant(const struct server *server);
// The one that it is a dialog of, or of whose dialog, or itself.
struct window *window_root(struct window *window);
// Whether the screen says where it is, and not the window itself.
bool window_fills(const struct window *window);
// Shows and hides it, and puts it where it is seen, while its workspace moves by.
void window_slide(struct window *window);
// Whether it is put away, or the one that it is a dialog of.
bool window_is_minimized(const struct window *window);
// Whether its workspace is seen, and it as well.
bool window_is_drawn(const struct window *window);
// Whether it has a title of ours.
bool window_is_titled(const struct window *window);
// Whether it can have more than one size.
bool window_can_resize(const struct window *window);
// Whether it has a title that would be left, and does not fill anything.
bool window_can_roll(const struct window *window);
// Whether only its title is seen now. One without a title, or that fills something, is always seen as a whole.
bool window_is_rolled(const struct window *window);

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
