// A workspace: windows that are seen together. Each screen has its own ones and shows one of them.
#ifndef PLUMORA_WORKSPACE_H
#define PLUMORA_WORKSPACE_H

#include <wayland-server-core.h>

struct screen;
struct wlr_ext_workspace_handle_v1;

struct space {
	struct wl_list link; // screen.spaces, from the left to the right
	struct screen *screen;
	char *name; // or NULL, when it is called by its number
	struct wlr_ext_workspace_handle_v1 *handle; // what programs see of it, or NULL
};

#endif
