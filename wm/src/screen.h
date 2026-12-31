// The screens: they are switched on as they come, side by side.
#ifndef PLUMORA_SCREEN_H
#define PLUMORA_SCREEN_H

#include <wayland-server-core.h>
#include <wlr/util/box.h>

#include "mode.h"

struct server;
struct wlr_output;

enum {
	SCREEN_NAME = 128, // the longest name with its end
};

// A workspace: windows that are seen together. Each screen has its own ones and shows one of them.
struct space {
	struct wl_list link; // screen.spaces, from the left to the right
	struct screen *screen;
	char *name; // or NULL, when it is called by its number
	struct wlr_ext_workspace_handle_v1 *handle; // what programs see of it, or NULL
};

// Whether the picture of a screen stands still.
enum held {
	HELD_NOT,
	HELD_SOON, // after one more picture, without the pointer of the card
	HELD,
};

struct screen {
	struct wl_list link; // server.screens, or server.screens_off
	struct wlr_output *output;
	struct wlr_scene_output *scene_output; // NULL while it is off
	struct setup setup;
	bool stage; // others look at it: see stage.h
	enum held held;
	double pointer_x, pointer_y; // where the pointer was last, as parts of the size
	struct wl_list spaces; // struct space.link, never empty
	struct space *space; // the one that it shows
	struct wlr_ext_workspace_group_handle_v1 *group; // what programs see of all of them, or NULL
	char name[SCREEN_NAME]; // the same one whenever this screen is plugged in
	struct server *server;
	struct wlr_box free; // without the bars, in the coordinates of the layout

	struct wl_listener frame;
	struct wl_listener request_state;
	struct wl_listener destroy;
};

void screens_start(struct server *server);
void screens_finish(struct server *server);

// Turns it on or off, or changes its size or its place. False when it cannot do that, and then nothing has changed.
bool screens_set(struct screen *screen, const struct setup *setup);

// Also one that is off.
struct screen *screens_any(struct server *server, const struct wlr_output *output);
// The one at this place, or the nearest one. NULL only without any screen.
struct screen *screens_at(struct server *server, double x, double y);
struct screen *screens_of(struct server *server, const struct wlr_output *output);
// The one that a person has used last. NULL only without any screen.
struct screen *screens_used(struct server *server);
// The same, but not one that others look at, as long as there is another one.
struct screen *screens_own(struct server *server);
// The workspace with this number, from 1 on, or the last one.
struct space *screens_space(const struct screen *screen, unsigned number);
unsigned screens_number(const struct space *space);
// At the end. NULL when there is no memory.
struct space *screens_add_space(struct screen *screen, const char *name);
// Its windows are somewhere else by now, and the screen shows another one.
void screens_remove_space(struct space *space);
struct wlr_box screens_box(struct server *server, const struct screen *screen);

#endif
