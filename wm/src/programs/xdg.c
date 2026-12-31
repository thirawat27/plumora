#include "programs/xdg.h"

#include <stdlib.h>
#include <wlr/types/wlr_compositor.h>
#include <wlr/types/wlr_seat.h>
#include <wlr/types/wlr_xdg_shell.h>
#include <wlr/util/edges.h>
#include <wlr/util/log.h>

#include "base/server.h"
#include "draw/background.h"
#include "draw/scene.h"
#include "input/grab.h"
#include "programs/desktop.h"
#include "programs/popup.h"
#include "screen/screen.h"
#include "window/desk.h"
#include "window/frame.h"
#include "window/window.h"
#include "window/windows.h"

struct xdg_window {
	struct window window;
	struct wlr_xdg_toplevel *toplevel;

	struct wl_listener map;
	struct wl_listener unmap;
	struct wl_listener commit;
	struct wl_listener new_popup;
	struct wl_listener destroy;
	struct wl_listener request_maximize;
	struct wl_listener request_fullscreen;
	struct wl_listener request_minimize;
	struct wl_listener request_move;
	struct wl_listener request_resize;
	struct wl_listener request_menu;
	struct wl_listener set_parent;
	struct wl_listener set_title;
	struct wl_listener set_app_id;
};

static struct {
	struct server *server;
	struct wl_listener new_toplevel;
} parts;

static struct wlr_xdg_toplevel *toplevel_of(const struct window *window) {
	return ((const struct xdg_window *)window->own)->toplevel;
}

static struct wlr_surface *get_surface(const struct window *window) {
	return toplevel_of(window)->base->surface;
}

static const char *get_title(const struct window *window) {
	return toplevel_of(window)->title;
}

static const char *get_program(const struct window *window) {
	return toplevel_of(window)->app_id;
}

static struct limits get_limits(const struct window *window) {
	const struct wlr_xdg_toplevel_state *state = &toplevel_of(window)->current;
	return (struct limits){state->min_width, state->min_height, state->max_width, state->max_height};
}

static pid_t get_process(const struct window *window) {
	pid_t process = 0;
	wl_client_get_credentials(toplevel_of(window)->base->client->client, &process, NULL, NULL);
	return process;
}

static uint32_t place(struct window *window, const struct wlr_box *box) {
	return wlr_xdg_toplevel_set_size(toplevel_of(window), box->width, box->height);
}

static uint32_t tell(struct window *window) {
	struct wlr_xdg_toplevel *toplevel = toplevel_of(window);
	if (!toplevel->base->initialized) {
		return 0;
	}
	wlr_xdg_toplevel_set_activated(toplevel, window->active);
	wlr_xdg_toplevel_set_maximized(toplevel, window->maximized);
	wlr_xdg_toplevel_set_fullscreen(toplevel, window->fullscreen);
	// It has neighbors on all sides, so it draws no shadow and no round corners there.
	const uint32_t sides = WLR_EDGE_TOP | WLR_EDGE_BOTTOM | WLR_EDGE_LEFT | WLR_EDGE_RIGHT;
	wlr_xdg_toplevel_set_tiled(toplevel, window->side != 0 || window->tile.on ? sides : 0);
	wlr_xdg_toplevel_set_suspended(toplevel, window->shown && (!window_is_drawn(window) || window_is_rolled(window)));
	return wlr_xdg_toplevel_set_resizing(toplevel, window->resized);
}

static void ask_to_close(struct window *window) {
	wlr_xdg_toplevel_send_close(toplevel_of(window));
}

static void draw(struct window *window, struct wlr_scene_tree *tree) {
	wlr_scene_xdg_surface_create(tree, toplevel_of(window)->base);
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

static void on_map(struct wl_listener *listener, void *data) {
	struct xdg_window *own = wl_container_of(listener, own, map);
	own->window.box.width = own->toplevel->base->geometry.width;
	own->window.box.height = own->toplevel->base->geometry.height;
	windows_show(&own->window);
}

static void on_unmap(struct wl_listener *listener, void *data) {
	struct xdg_window *own = wl_container_of(listener, own, unmap);
	grab_let_go(&own->window);
	windows_hide(&own->window);
}

static void on_commit(struct wl_listener *listener, void *data) {
	struct xdg_window *own = wl_container_of(listener, own, commit);
	struct wlr_xdg_surface *base = own->toplevel->base;
	if (base->initial_commit) {
		struct screen *screen = screens_used(own->window.server);
		wlr_xdg_toplevel_set_wm_capabilities(own->toplevel, WLR_XDG_TOPLEVEL_WM_CAPABILITIES_MAXIMIZE |
			WLR_XDG_TOPLEVEL_WM_CAPABILITIES_FULLSCREEN | WLR_XDG_TOPLEVEL_WM_CAPABILITIES_MINIMIZE);
		if (screen != NULL) {
			wlr_xdg_toplevel_set_bounds(own->toplevel, screen->free.width, screen->free.height);
		}
		// It chooses its size itself, unless it begins in a large one.
		struct wlr_box box = {0};
		if (screen != NULL && own->window.fullscreen) {
			box = screens_box(own->window.server, screen);
		} else if (screen != NULL && own->window.maximized) {
			box = window_inside(&own->window, screen->free);
		}
		wlr_xdg_toplevel_set_size(own->toplevel, box.width, box.height);
		tell(&own->window);
		return;
	}
	if (own->window.shown) {
		window_answered(&own->window, base->geometry.width, base->geometry.height, base->current.configure_serial);
	}
}

static void on_new_popup(struct wl_listener *listener, void *data) {
	struct xdg_window *own = wl_container_of(listener, own, new_popup);
	popup_open(own->window.server, data, own->window.tree, own->window.tree);
}

static void on_destroy(struct wl_listener *listener, void *data) {
	struct xdg_window *own = wl_container_of(listener, own, destroy);
	wl_list_remove(&own->map.link);
	wl_list_remove(&own->unmap.link);
	wl_list_remove(&own->commit.link);
	wl_list_remove(&own->new_popup.link);
	wl_list_remove(&own->destroy.link);
	wl_list_remove(&own->request_maximize.link);
	wl_list_remove(&own->request_fullscreen.link);
	wl_list_remove(&own->request_minimize.link);
	wl_list_remove(&own->request_move.link);
	wl_list_remove(&own->request_resize.link);
	wl_list_remove(&own->request_menu.link);
	wl_list_remove(&own->set_parent.link);
	wl_list_remove(&own->set_title.link);
	wl_list_remove(&own->set_app_id.link);
	window_finish(&own->window);
	free(own);
}

static void on_request_maximize(struct wl_listener *listener, void *data) {
	struct xdg_window *own = wl_container_of(listener, own, request_maximize);
	grab_let_go(&own->window);
	windows_maximize(&own->window, own->toplevel->requested.maximized);
}

static void on_request_fullscreen(struct wl_listener *listener, void *data) {
	struct xdg_window *own = wl_container_of(listener, own, request_fullscreen);
	grab_let_go(&own->window);
	windows_fullscreen(&own->window, own->toplevel->requested.fullscreen, own->toplevel->requested.fullscreen_output);
}

static void on_request_minimize(struct wl_listener *listener, void *data) {
	struct xdg_window *own = wl_container_of(listener, own, request_minimize);
	desk_minimize(&own->window, own->toplevel->requested.minimized);
}

// Only while a button or a finger is really held down on this window: no program may take hold of them by itself.
static bool is_held(const struct xdg_window *own, uint32_t serial) {
	struct wlr_seat *seat = own->window.server->seat;
	struct wlr_surface *focused = seat->pointer_state.focused_surface;
	struct wlr_touch_point *finger;
	const struct wlr_surface *surface = own->toplevel->base->surface;
	if (wlr_seat_validate_touch_grab_serial(seat, NULL, serial, &finger)) {
		return wlr_surface_get_root_surface(finger->surface) == surface;
	}
	return focused != NULL && wlr_surface_get_root_surface(focused) == surface &&
		wlr_seat_validate_pointer_grab_serial(seat, focused, serial);
}

static void on_request_move(struct wl_listener *listener, void *data) {
	struct xdg_window *own = wl_container_of(listener, own, request_move);
	const struct wlr_xdg_toplevel_move_event *event = data;
	if (is_held(own, event->serial)) {
		grab_move(&own->window);
	}
}

static void on_request_resize(struct wl_listener *listener, void *data) {
	struct xdg_window *own = wl_container_of(listener, own, request_resize);
	const struct wlr_xdg_toplevel_resize_event *event = data;
	if (is_held(own, event->serial)) {
		grab_resize(&own->window, event->edges);
	}
}

// Programs that draw their titles themselves have no menu of their own there.
static void on_request_menu(struct wl_listener *listener, void *data) {
	struct xdg_window *own = wl_container_of(listener, own, request_menu);
	const struct wlr_xdg_toplevel_show_window_menu_event *event = data;
	if (own->window.active) {
		desktop_ask_menu(&own->window, own->window.box.x + event->x, own->window.box.y + event->y);
	}
}

static void on_set_parent(struct wl_listener *listener, void *data) {
	struct xdg_window *own = wl_container_of(listener, own, set_parent);
	struct wlr_xdg_toplevel *parent = own->toplevel->parent;
	own->window.parent = parent != NULL ? parent->base->data : NULL;
	wl_signal_emit_mutable(&own->window.events.change, &own->window);
}

static void on_set_title(struct wl_listener *listener, void *data) {
	struct xdg_window *own = wl_container_of(listener, own, set_title);
	wl_signal_emit_mutable(&own->window.events.change, &own->window);
}

static void on_set_app_id(struct wl_listener *listener, void *data) {
	struct xdg_window *own = wl_container_of(listener, own, set_app_id);
	wl_signal_emit_mutable(&own->window.events.change, &own->window);
}

static void listen(struct wl_signal *signal, struct wl_listener *listener, wl_notify_func_t notify) {
	listener->notify = notify;
	wl_signal_add(signal, listener);
}

static void on_new_toplevel(struct wl_listener *listener, void *data) {
	struct wlr_xdg_toplevel *toplevel = data;
	struct xdg_window *own = calloc(1, sizeof(*own));
	if (own == NULL) {
		wlr_log_errno(WLR_ERROR, "Cannot keep a window");
		wl_client_post_no_memory(toplevel->base->client->client);
		return;
	}
	own->toplevel = toplevel;
	window_init(&own->window, parts.server, &kind, own);
	toplevel->base->data = &own->window;
	struct wlr_scene_tree *inside = wlr_scene_xdg_surface_create(own->window.tree, toplevel->base);
	background_follow(toplevel->base->surface, inside);
	frame_follow(&own->window, inside);

	struct wlr_surface *surface = toplevel->base->surface;
	listen(&surface->events.map, &own->map, on_map);
	listen(&surface->events.unmap, &own->unmap, on_unmap);
	listen(&surface->events.commit, &own->commit, on_commit);
	listen(&toplevel->base->events.new_popup, &own->new_popup, on_new_popup);
	listen(&toplevel->events.destroy, &own->destroy, on_destroy);
	listen(&toplevel->events.request_maximize, &own->request_maximize, on_request_maximize);
	listen(&toplevel->events.request_fullscreen, &own->request_fullscreen, on_request_fullscreen);
	listen(&toplevel->events.request_minimize, &own->request_minimize, on_request_minimize);
	listen(&toplevel->events.request_move, &own->request_move, on_request_move);
	listen(&toplevel->events.request_resize, &own->request_resize, on_request_resize);
	listen(&toplevel->events.request_show_window_menu, &own->request_menu, on_request_menu);
	listen(&toplevel->events.set_parent, &own->set_parent, on_set_parent);
	listen(&toplevel->events.set_title, &own->set_title, on_set_title);
	listen(&toplevel->events.set_app_id, &own->set_app_id, on_set_app_id);
}

void xdg_start(struct server *server) {
	parts.server = server;
	struct wlr_xdg_shell *shell = wlr_xdg_shell_create(server->display, 6);
	parts.new_toplevel.notify = on_new_toplevel;
	wl_signal_add(&shell->events.new_toplevel, &parts.new_toplevel);
}

void xdg_finish(struct server *server) {
	wl_list_remove(&parts.new_toplevel.link);
}
