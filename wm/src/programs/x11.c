#include "programs/x11.h"

#include <stdlib.h>
#include <wlr/types/wlr_compositor.h>
#include <wlr/util/log.h>
#include <wlr/xcursor.h>
#include <wlr/xwayland/server.h>
#include <wlr/xwayland/shell.h>
#include <wlr/xwayland/xwayland.h>

#include "base/server.h"
#include "draw/scene.h"
#include "input/cursor.h"
#include "input/grab.h"
#include "window/attention.h"
#include "window/desk.h"
#include "window/frame.h"
#include "window/window.h"
#include "window/windows.h"

struct x11_window {
	struct window window;
	struct wlr_xwayland_surface *surface;
	struct wlr_scene_tree *inside; // of the window, with the picture
	struct wlr_scene_tree *menu; // the picture of a menu, which no window manager may touch, or NULL
	bool mapped;
	uint32_t number; // of the last size that it was given

	struct wl_listener associate;
	struct wl_listener dissociate;
	struct wl_listener destroy;
	struct wl_listener map;
	struct wl_listener unmap;
	struct wl_listener commit;
	struct wl_listener placed;
	struct wl_listener request_configure;
	struct wl_listener request_move;
	struct wl_listener request_resize;
	struct wl_listener request_maximize;
	struct wl_listener request_fullscreen;
	struct wl_listener request_minimize;
	struct wl_listener request_activate;
	struct wl_listener request_attention;
	struct wl_listener set_hints;
	struct wl_listener request_close;
	struct wl_listener set_geometry;
	struct wl_listener set_override_redirect;
	struct wl_listener set_decorations;
	struct wl_listener set_parent;
	struct wl_listener set_title;
	struct wl_listener set_class;
};

static struct {
	struct server *server;
	struct wlr_xwayland *xwayland;
	struct wl_listener ready;
	struct wl_listener new_surface;
} parts;

static struct wlr_xwayland_surface *surface_of(const struct window *window) {
	return ((const struct x11_window *)window->own)->surface;
}

static struct wlr_surface *get_surface(const struct window *window) {
	return surface_of(window)->surface;
}

static const char *get_title(const struct window *window) {
	return surface_of(window)->title;
}

static const char *get_program(const struct window *window) {
	return surface_of(window)->class;
}

static struct limits get_limits(const struct window *window) {
	const xcb_size_hints_t *hints = surface_of(window)->size_hints;
	struct limits limits = {0};
	if (hints != NULL && (hints->flags & XCB_ICCCM_SIZE_HINT_P_MIN_SIZE) != 0) {
		limits.least_width = hints->min_width;
		limits.least_height = hints->min_height;
	}
	if (hints != NULL && (hints->flags & XCB_ICCCM_SIZE_HINT_P_MAX_SIZE) != 0) {
		limits.most_width = hints->max_width;
		limits.most_height = hints->max_height;
	}
	return limits;
}

static pid_t get_process(const struct window *window) {
	return surface_of(window)->pid;
}

static uint32_t place(struct window *window, const struct wlr_box *box) {
	struct x11_window *own = window->own;
	const struct wlr_surface *picture = own->surface->surface;
	bool same = picture != NULL && picture->current.width == box->width && picture->current.height == box->height;
	wlr_xwayland_surface_configure(own->surface, (int16_t)box->x, (int16_t)box->y, (uint16_t)box->width,
		(uint16_t)box->height);
	return same ? 0 : ++own->number;
}

static uint32_t tell(struct window *window) {
	struct wlr_xwayland_surface *surface = surface_of(window);
	wlr_xwayland_surface_set_minimized(surface, window->minimized);
	wlr_xwayland_surface_set_maximized(surface, window->maximized, window->maximized);
	wlr_xwayland_surface_set_fullscreen(surface, window->fullscreen);
	wlr_xwayland_surface_activate(surface, window->active);
	if (window->active) {
		wlr_xwayland_surface_set_demands_attention(surface, false);
		// Xwayland itself looks for the window below the pointer.
		wlr_xwayland_surface_restack(surface, NULL, XCB_STACK_MODE_ABOVE);
	}
	return 0;
}

static void ask_to_close(struct window *window) {
	wlr_xwayland_surface_close(surface_of(window));
}

static void draw(struct window *window, struct wlr_scene_tree *tree) {
	wlr_scene_subsurface_tree_create(tree, get_surface(window));
}

static const struct window_kind kind = {
	.surface = get_surface,
	.title = get_title,
	.program = get_program,
	.limits = get_limits,
	.place = place,
	.tell = tell,
	.close = ask_to_close,
	.process = get_process,
	.draw = draw,
};

static void listen(struct wl_signal *signal, struct wl_listener *listener, wl_notify_func_t notify) {
	listener->notify = notify;
	wl_signal_add(signal, listener);
}

// Only a window that is shown keeps its parent, because only then it hears that the parent goes.
static void find_parent(struct x11_window *own) {
	const struct wlr_xwayland_surface *parent = own->surface->parent;
	struct x11_window *other = parent != NULL ? parent->data : NULL;
	own->window.parent = other != NULL && other->window.shown ? &other->window : NULL;
}

static void show(struct x11_window *own) {
	struct wlr_xwayland_surface *surface = own->surface;
	struct window *window = &own->window;
	if (surface->override_redirect) {
		own->menu = wlr_scene_subsurface_tree_create(window->server->depths[DEPTH_POPUPS], surface->surface);
		if (own->menu != NULL) {
			wlr_scene_node_set_position(&own->menu->node, surface->x, surface->y);
		}
		// Such as a program that starts others, which is only a line to type in.
		if (window->server->holder == NULL && wlr_xwayland_surface_override_redirect_wants_focus(surface)) {
			desk_hold_keyboard(window->server, surface->surface);
		}
		return;
	}
	wlr_scene_subsurface_tree_create(own->inside, surface->surface);
	window->box.width = surface->surface->current.width;
	window->box.height = surface->surface->current.height;
	window->maximized = surface->maximized_horz && surface->maximized_vert;
	window->fullscreen = surface->fullscreen;
	windows_set_framed(window, surface->decorations == WLR_XWAYLAND_SURFACE_DECORATIONS_ALL);
	find_parent(own);
	windows_show(window);
}

static void hide(struct x11_window *own) {
	struct server *server = own->window.server;
	if (own->menu != NULL) {
		wlr_scene_node_destroy(&own->menu->node);
		own->menu = NULL;
	}
	if (server->holder == own->surface->surface) {
		desk_hold_keyboard(server, NULL);
	}
	if (own->window.shown) {
		grab_let_go(&own->window);
		windows_hide(&own->window);
		own->window.parent = NULL;
		struct wlr_scene_node *node, *next;
		wl_list_for_each_safe(node, next, &own->inside->children, link) {
			wlr_scene_node_destroy(node);
		}
	}
}

static void on_map(struct wl_listener *listener, void *data) {
	struct x11_window *own = wl_container_of(listener, own, map);
	own->mapped = true;
	show(own);
}

static void on_unmap(struct wl_listener *listener, void *data) {
	struct x11_window *own = wl_container_of(listener, own, unmap);
	own->mapped = false;
	hide(own);
}

static void on_commit(struct wl_listener *listener, void *data) {
	struct x11_window *own = wl_container_of(listener, own, commit);
	const struct wlr_xwayland_surface *surface = own->surface;
	if (!own->window.shown) {
		return;
	}
	// X11 has no answers: the picture has the size that was asked for, or not yet.
	int width = surface->surface->current.width, height = surface->surface->current.height;
	bool answers = width == surface->width && height == surface->height;
	window_answered(&own->window, width, height, answers ? own->number : own->number - 1);
}

// The program has to know where it is, because it places its menus itself.
static void on_placed(struct wl_listener *listener, void *data) {
	struct x11_window *own = wl_container_of(listener, own, placed);
	struct wlr_xwayland_surface *surface = own->surface;
	const struct wlr_box *box = &own->window.box;
	if (own->window.shown && own->window.waiting == 0 && (surface->x != box->x || surface->y != box->y)) {
		wlr_xwayland_surface_configure(surface, (int16_t)box->x, (int16_t)box->y, surface->width, surface->height);
	}
}

static void on_associate(struct wl_listener *listener, void *data) {
	struct x11_window *own = wl_container_of(listener, own, associate);
	struct wlr_surface *surface = own->surface->surface;
	listen(&surface->events.map, &own->map, on_map);
	listen(&surface->events.unmap, &own->unmap, on_unmap);
	listen(&surface->events.commit, &own->commit, on_commit);
}

static void on_dissociate(struct wl_listener *listener, void *data) {
	struct x11_window *own = wl_container_of(listener, own, dissociate);
	wl_list_remove(&own->map.link);
	wl_list_remove(&own->unmap.link);
	wl_list_remove(&own->commit.link);
}

static void on_request_configure(struct wl_listener *listener, void *data) {
	struct x11_window *own = wl_container_of(listener, own, request_configure);
	const struct wlr_xwayland_surface_configure_event *event = data;
	struct window *window = &own->window;
	if (!window->shown) {
		wlr_xwayland_surface_configure(own->surface, event->x, event->y, event->width, event->height);
	} else if (window_fills(window) || window->resized || window->deaf) {
		wlr_xwayland_surface_configure(own->surface, own->surface->x, own->surface->y, own->surface->width,
			own->surface->height);
	} else {
		struct wlr_box box = {event->x, event->y, event->width, event->height};
		window_place(window, windows_reachable(window, box));
		windows_settle(window);
	}
}

static void on_request_move(struct wl_listener *listener, void *data) {
	struct x11_window *own = wl_container_of(listener, own, request_move);
	grab_move(&own->window);
}

static void on_request_resize(struct wl_listener *listener, void *data) {
	struct x11_window *own = wl_container_of(listener, own, request_resize);
	const struct wlr_xwayland_resize_event *event = data;
	grab_resize(&own->window, event->edges);
}

static void on_request_maximize(struct wl_listener *listener, void *data) {
	struct x11_window *own = wl_container_of(listener, own, request_maximize);
	grab_let_go(&own->window);
	windows_maximize(&own->window, own->surface->maximized_horz && own->surface->maximized_vert);
}

static void on_request_fullscreen(struct wl_listener *listener, void *data) {
	struct x11_window *own = wl_container_of(listener, own, request_fullscreen);
	grab_let_go(&own->window);
	windows_fullscreen(&own->window, own->surface->fullscreen, NULL);
}

static void on_request_minimize(struct wl_listener *listener, void *data) {
	struct x11_window *own = wl_container_of(listener, own, request_minimize);
	const struct wlr_xwayland_minimize_event *event = data;
	desk_minimize(&own->window, event->minimize);
}

static void on_request_activate(struct wl_listener *listener, void *data) {
	struct x11_window *own = wl_container_of(listener, own, request_activate);
	if (own->window.shown && own->window.deaf) {
		attention_call(&own->window, true);
	} else if (own->window.shown) {
		desk_use(own->window.server, &own->window);
	}
}

// There are two ways to call: an older one, and that of today.
static void on_request_attention(struct wl_listener *listener, void *data) {
	struct x11_window *own = wl_container_of(listener, own, request_attention);
	attention_call(&own->window, own->surface->demands_attention);
}

static void on_set_hints(struct wl_listener *listener, void *data) {
	struct x11_window *own = wl_container_of(listener, own, set_hints);
	const xcb_icccm_wm_hints_t *hints = own->surface->hints;
	attention_call(&own->window, hints != NULL && (hints->flags & XCB_ICCCM_WM_HINT_X_URGENCY) != 0);
}

static void on_request_close(struct wl_listener *listener, void *data) {
	struct x11_window *own = wl_container_of(listener, own, request_close);
	wlr_xwayland_surface_close(own->surface);
}

static void on_set_geometry(struct wl_listener *listener, void *data) {
	struct x11_window *own = wl_container_of(listener, own, set_geometry);
	if (own->menu != NULL) {
		wlr_scene_node_set_position(&own->menu->node, own->surface->x, own->surface->y);
	}
}

// A window becomes a menu, or the other way round.
static void on_set_override_redirect(struct wl_listener *listener, void *data) {
	struct x11_window *own = wl_container_of(listener, own, set_override_redirect);
	if (own->mapped) {
		hide(own);
		show(own);
	}
}

static void on_set_decorations(struct wl_listener *listener, void *data) {
	struct x11_window *own = wl_container_of(listener, own, set_decorations);
	windows_set_framed(&own->window, own->surface->decorations == WLR_XWAYLAND_SURFACE_DECORATIONS_ALL);
}

static void on_set_parent(struct wl_listener *listener, void *data) {
	struct x11_window *own = wl_container_of(listener, own, set_parent);
	if (own->window.shown) {
		find_parent(own);
	}
}

static void on_set_title(struct wl_listener *listener, void *data) {
	struct x11_window *own = wl_container_of(listener, own, set_title);
	wl_signal_emit_mutable(&own->window.events.change, &own->window);
}

static void on_set_class(struct wl_listener *listener, void *data) {
	struct x11_window *own = wl_container_of(listener, own, set_class);
	wl_signal_emit_mutable(&own->window.events.change, &own->window);
}

static void on_destroy(struct wl_listener *listener, void *data) {
	struct x11_window *own = wl_container_of(listener, own, destroy);
	struct wl_listener *all[] = {&own->associate, &own->dissociate, &own->destroy, &own->placed,
		&own->request_configure, &own->request_move, &own->request_resize, &own->request_maximize,
		&own->request_fullscreen, &own->request_minimize, &own->request_activate, &own->request_attention,
		&own->set_hints, &own->request_close,
		&own->set_geometry, &own->set_override_redirect, &own->set_decorations, &own->set_parent, &own->set_title,
		&own->set_class};
	for (size_t i = 0; i < sizeof(all) / sizeof(all[0]); i++) {
		wl_list_remove(&all[i]->link);
	}
	window_finish(&own->window);
	free(own);
}

static void on_new_surface(struct wl_listener *listener, void *data) {
	struct wlr_xwayland_surface *surface = data;
	struct x11_window *own = calloc(1, sizeof(*own));
	if (own == NULL) {
		wlr_log_errno(WLR_ERROR, "Cannot keep a window");
		return;
	}
	own->surface = surface;
	surface->data = own;
	window_init(&own->window, parts.server, &kind, own);
	own->inside = wlr_scene_tree_create(own->window.tree);
	frame_follow(&own->window, own->inside);

	listen(&surface->events.associate, &own->associate, on_associate);
	listen(&surface->events.dissociate, &own->dissociate, on_dissociate);
	listen(&surface->events.destroy, &own->destroy, on_destroy);
	listen(&own->window.events.placed, &own->placed, on_placed);
	listen(&surface->events.request_configure, &own->request_configure, on_request_configure);
	listen(&surface->events.request_move, &own->request_move, on_request_move);
	listen(&surface->events.request_resize, &own->request_resize, on_request_resize);
	listen(&surface->events.request_maximize, &own->request_maximize, on_request_maximize);
	listen(&surface->events.request_fullscreen, &own->request_fullscreen, on_request_fullscreen);
	listen(&surface->events.request_minimize, &own->request_minimize, on_request_minimize);
	listen(&surface->events.request_activate, &own->request_activate, on_request_activate);
	listen(&surface->events.request_demands_attention, &own->request_attention, on_request_attention);
	listen(&surface->events.set_hints, &own->set_hints, on_set_hints);
	listen(&surface->events.request_close, &own->request_close, on_request_close);
	listen(&surface->events.set_geometry, &own->set_geometry, on_set_geometry);
	listen(&surface->events.set_override_redirect, &own->set_override_redirect, on_set_override_redirect);
	listen(&surface->events.set_decorations, &own->set_decorations, on_set_decorations);
	listen(&surface->events.set_parent, &own->set_parent, on_set_parent);
	listen(&surface->events.set_title, &own->set_title, on_set_title);
	listen(&surface->events.set_class, &own->set_class, on_set_class);
}

static void on_ready(struct wl_listener *listener, void *data) {
	struct wlr_xcursor_image *image = cursor_default_image(parts.server);
	if (image != NULL) {
		wlr_xwayland_set_cursor(parts.xwayland, wlr_xcursor_image_get_buffer(image), (int32_t)image->hotspot_x,
			(int32_t)image->hotspot_y);
	}
}

void x11_start(struct server *server) {
	parts.server = server;
	parts.xwayland = wlr_xwayland_create(server->display, server->compositor, true);
	if (parts.xwayland == NULL) {
		wlr_log(WLR_ERROR, "Programs for X11 cannot be shown");
		return;
	}
	wlr_xwayland_set_seat(parts.xwayland, server->seat);
	listen(&parts.xwayland->events.ready, &parts.ready, on_ready);
	listen(&parts.xwayland->events.new_surface, &parts.new_surface, on_new_surface);
}

void x11_finish(struct server *server) {
	if (parts.xwayland != NULL) {
		wl_list_remove(&parts.ready.link);
		wl_list_remove(&parts.new_surface.link);
		wlr_xwayland_destroy(parts.xwayland);
		parts.xwayland = NULL;
	}
}

const char *x11_display(void) {
	return parts.xwayland != NULL ? parts.xwayland->display_name : NULL;
}

bool x11_hides(const struct wl_client *client, const struct wl_global *global) {
	const struct wlr_xwayland *xwayland = parts.xwayland;
	if (xwayland == NULL || xwayland->shell_v1 == NULL || global != xwayland->shell_v1->global) {
		return false;
	}
	// At the end the server goes first.
	return xwayland->server == NULL || client != xwayland->server->client;
}
