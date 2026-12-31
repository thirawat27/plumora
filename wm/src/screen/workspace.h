// A workspace: windows that are seen together. Each screen has its own ones and shows one of them.
#ifndef LUMINUS_WORKSPACE_H
#define LUMINUS_WORKSPACE_H

#include <wayland-server-core.h>

#include "window/place.h"

struct screen;
struct wlr_ext_workspace_handle_v1;

struct space {
	struct wl_list link; // screen.spaces, from the left to the right
	struct screen *screen;
	char *name; // or NULL, when it is called by its number
	struct wlr_ext_workspace_handle_v1 *handle; // what programs see of it, or NULL

	enum way way; // how its windows are arranged
	double first; // the part of the first window, or 0 while nobody has said anything
	int along; // where the screen begins in a row

	// While fingers move the workspaces of its screen: see slide.h.
	int away; // so many points to the right of its place
	bool passes; // it is seen as well, beside the one that the screen shows
};

#endif
