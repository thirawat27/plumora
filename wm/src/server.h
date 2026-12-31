// What all parts of the window manager share. This is only data: each part has its functions in a file of its own, and
// main.c puts them together.
#ifndef PLUMORA_SERVER_H
#define PLUMORA_SERVER_H

#include <wayland-server-core.h>

struct server {
	struct wl_display *display;
	struct wl_event_loop *loop;
	struct wl_event_source *asked_to_end[2]; // SIGTERM and SIGINT

	struct wlr_backend *backend;
	struct wlr_session *session; // NULL without a console, such as in a test
	struct wlr_renderer *renderer;
	struct wlr_allocator *allocator;
	struct wlr_seat *seat;

	struct wlr_scene *scene;
	struct wlr_output_layout *layout;
	struct wlr_scene_output_layout *scene_layout;
	struct wlr_scene_rect *ground; // the color behind everything

	struct wl_list screens; // struct screen.link
	struct wl_list keyboards; // struct keyboard.link

	struct wl_listener new_output;
	struct wl_listener layout_change;
	struct wl_listener new_input;
	struct wl_listener backend_destroy;
};

#endif
