// What all parts of the window manager share. This is only data: each part has its functions in a file of its own, and
// main.c puts them together.
#ifndef LUMINUS_SERVER_H
#define LUMINUS_SERVER_H

#include <stdbool.h>
#include <wayland-server-core.h>

// From the back to the front.
enum depth {
	DEPTH_BACKGROUND,
	DEPTH_BOTTOM,
	DEPTH_WINDOWS_ON_BOTTOM,
	DEPTH_WINDOWS,
	DEPTH_WINDOWS_ON_TOP,
	DEPTH_TOP,
	DEPTH_FULLSCREEN,
	DEPTH_OVERLAY,
	DEPTH_POPUPS, // of the layers; those of a window belong to the window
	DEPTH_LOCK, // the only one that is seen while the screens are locked
	DEPTH_DRAG,
	DEPTH_COUNT,
};

// What a tree of the scene belongs to: node.data points to it, and it begins with this.
enum owner {
	OWNER_WINDOW,
	OWNER_LAYER,
};

struct server {
	struct wl_display *display;
	struct wl_event_loop *loop;
	struct wl_event_source *asked_to_end[2]; // SIGTERM and SIGINT

	bool ends; // it cleans up, and nothing new is begun
	bool has_desktop; // which was started before, and has settings and commands of its own
	bool draws_titles; // those of its own, as long as no program does and the settings want them
	bool trusts_all; // every program may type, click and look at the screen: only for tests

	struct wlr_backend *backend;
	struct wlr_session *session; // NULL without a console, such as in a test
	struct wlr_renderer *renderer;
	struct wlr_allocator *allocator;
	struct wlr_seat *seat;
	struct wlr_compositor *compositor;

	struct wlr_scene *scene;
	struct wlr_scene_tree *depths[DEPTH_COUNT];
	struct wlr_output_layout *layout;
	struct wlr_scene_output_layout *scene_layout;
	struct wlr_scene_rect *ground; // the color behind everything

	struct wl_list screens; // struct screen.link, those that are on
	struct wl_list screens_off;
	struct wl_list keyboards; // struct keyboard.link
	struct wl_list windows; // struct window.link, the one used last comes first
	struct wl_list tiles; // struct window.tile.link, in the order of their places
	struct wl_list layers; // struct layer.link

	struct screen *screen; // the one that was used last, or NULL: see screens_used
	struct window *active; // the window that has the keyboard, or gets it back
	struct window *meant; // the one that an action is about, or NULL when that is the one that is used
	struct wlr_surface *holder; // a layer that keeps the keyboard for itself, or NULL
	bool locked; // the screens: see lock.h

	struct wlr_cursor *cursor;
	struct pointer *pointer;
	int title_height; // of the windows whose title we draw, or 0 while nobody draws any

	struct {
		struct wl_signal window_shown; // struct window
		struct wl_signal window_ready; // the same, once it has its place and perhaps the keyboard
		struct wl_signal screen_gone; // struct screen, whose workspaces are still there
		struct wl_signal screens_change; // one came, went, moved or was set up
		struct wl_signal stage_change; // struct screen, which became a stage or ended to be one
		struct wl_signal space_gone; // struct space, which has no windows any more
		struct wl_signal spaces_change; // there are others, or a screen shows another one
		struct wl_signal screen_free; // the free part of the screens has changed
		struct wl_signal lock_change; // the screens were locked or unlocked
		struct wl_signal choice_change; // somebody chooses another window, or no longer
		struct wl_signal let_go; // the pointer holds nothing any more, without a button that went up
		struct wl_signal settings_change; // somebody has written other ones: see settings.h
		struct wl_signal reload; // somebody wants them to be read again
		struct wl_signal titles_change; // the titles have another height or other colors
	} events;
};

#endif
