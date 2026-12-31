#include "programs/wish.h"

#include <stdlib.h>
#include <wlr/types/wlr_compositor.h>
#include <wlr/types/wlr_server_decoration.h>
#include <wlr/types/wlr_xdg_decoration_v1.h>
#include <wlr/types/wlr_xdg_shell.h>
#include <wlr/util/log.h>

#include "base/server.h"
#include "window/window.h"
#include "window/windows.h"

// There are two protocols for it: GTK 3 knows only the older one.
struct wish {
	struct wlr_xdg_toplevel_decoration_v1 *decoration; // one of both is NULL
	struct wlr_server_decoration *older;

	struct wl_listener commit;
	struct wl_listener mode;
	struct wl_listener destroy;
};

static struct {
	struct wl_listener new_decoration;
	struct wl_listener new_older;
} parts;

static void listen(struct wl_signal *signal, struct wl_listener *listener, wl_notify_func_t notify) {
	listener->notify = notify;
	wl_signal_add(signal, listener);
}

static void set_framed(struct wlr_surface *surface, bool framed) {
	struct wlr_xdg_toplevel *toplevel = wlr_xdg_toplevel_try_from_wlr_surface(surface);
	struct window *window = toplevel != NULL ? toplevel->base->data : NULL;
	if (window != NULL) {
		windows_set_framed(window, framed);
	}
}

// Whoever does not say what it wants gets a frame from us.
static void answer(struct wish *wish) {
	if (wish->older != NULL) {
		set_framed(wish->older->surface, wish->older->mode == WLR_SERVER_DECORATION_MANAGER_MODE_SERVER);
		return;
	}
	struct wlr_xdg_toplevel_decoration_v1 *decoration = wish->decoration;
	bool framed = decoration->requested_mode != WLR_XDG_TOPLEVEL_DECORATION_V1_MODE_CLIENT_SIDE;
	set_framed(decoration->toplevel->base->surface, framed);
	// Before its first commit nothing may be sent.
	if (decoration->toplevel->base->initialized) {
		wlr_xdg_toplevel_decoration_v1_set_mode(decoration, framed ?
			WLR_XDG_TOPLEVEL_DECORATION_V1_MODE_SERVER_SIDE : WLR_XDG_TOPLEVEL_DECORATION_V1_MODE_CLIENT_SIDE);
	}
}

static void on_mode(struct wl_listener *listener, void *data) {
	struct wish *wish = wl_container_of(listener, wish, mode);
	answer(wish);
}

static void on_wish_commit(struct wl_listener *listener, void *data) {
	struct wish *wish = wl_container_of(listener, wish, commit);
	// The older protocol may speak of a surface before it is a window.
	if (wish->older != NULL || wish->decoration->toplevel->base->initial_commit) {
		answer(wish);
	}
}

static void on_wish_destroy(struct wl_listener *listener, void *data) {
	struct wish *wish = wl_container_of(listener, wish, destroy);
	wl_list_remove(&wish->commit.link);
	wl_list_remove(&wish->mode.link);
	wl_list_remove(&wish->destroy.link);
	free(wish);
}

static struct wish *new_wish(struct wlr_surface *surface, struct wl_signal *mode, struct wl_signal *destroy) {
	struct wish *wish = calloc(1, sizeof(*wish));
	if (wish == NULL) {
		wlr_log_errno(WLR_ERROR, "Cannot keep who draws a frame");
		return NULL;
	}
	listen(&surface->events.commit, &wish->commit, on_wish_commit);
	listen(mode, &wish->mode, on_mode);
	listen(destroy, &wish->destroy, on_wish_destroy);
	return wish;
}

static void on_new_decoration(struct wl_listener *listener, void *data) {
	struct wlr_xdg_toplevel_decoration_v1 *decoration = data;
	struct wish *wish = new_wish(decoration->toplevel->base->surface, &decoration->events.request_mode,
		&decoration->events.destroy);
	if (wish != NULL) {
		wish->decoration = decoration;
		answer(wish);
	}
}

static void on_new_older(struct wl_listener *listener, void *data) {
	struct wlr_server_decoration *older = data;
	struct wish *wish = new_wish(older->surface, &older->events.mode, &older->events.destroy);
	if (wish != NULL) {
		wish->older = older;
		answer(wish);
	}
}

void wishes_start(struct server *server) {
	struct wlr_xdg_decoration_manager_v1 *manager = wlr_xdg_decoration_manager_v1_create(server->display);
	listen(&manager->events.new_toplevel_decoration, &parts.new_decoration, on_new_decoration);
	struct wlr_server_decoration_manager *older = wlr_server_decoration_manager_create(server->display);
	wlr_server_decoration_manager_set_default_mode(older, WLR_SERVER_DECORATION_MANAGER_MODE_SERVER);
	listen(&older->events.new_decoration, &parts.new_older, on_new_older);
}

void wishes_finish(struct server *server) {
	wl_list_remove(&parts.new_decoration.link);
	wl_list_remove(&parts.new_older.link);
}
