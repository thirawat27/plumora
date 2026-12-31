// The screens: they are switched on as they come, side by side.
#ifndef PLUMORA_SCREEN_H
#define PLUMORA_SCREEN_H

#include <wayland-server-core.h>
#include <wlr/util/box.h>

struct server;
struct wlr_output;

struct screen {
	struct wl_list link; // server.screens
	struct wlr_output *output;
	struct wlr_scene_output *scene_output;
	struct wlr_box free; // without the bars, in the coordinates of the layout

	struct wl_listener frame;
	struct wl_listener request_state;
	struct wl_listener destroy;
};

void screens_start(struct server *server);
void screens_finish(struct server *server);

// The one at this place, or the nearest one. NULL only without any screen.
struct screen *screens_at(struct server *server, double x, double y);
struct screen *screens_of(struct server *server, const struct wlr_output *output);
struct wlr_box screens_box(struct server *server, const struct screen *screen);

#endif
