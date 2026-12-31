#include "frame.h"

#include <stdlib.h>
#include <wlr/types/wlr_compositor.h>
#include <wlr/types/wlr_server_decoration.h>
#include <wlr/types/wlr_xdg_decoration_v1.h>
#include <wlr/types/wlr_xdg_shell.h>
#include <wlr/util/log.h>

#include "effects.h"
#include "scene.h"
#include "server.h"
#include "window.h"

enum {
	RADIUS = 12,
	SHADOW_ACTIVE = 28,
	SHADOW_OTHER = 18,
};
static const float shadow_active[4] = {0x1e / 255.0f, 0x1c / 255.0f, 0x3c / 255.0f, 0x60 / 255.0f};
static const float shadow_other[4] = {0x1e / 255.0f, 0x1c / 255.0f, 0x3c / 255.0f, 0x40 / 255.0f};

struct frame {
	struct window *window;
	struct wlr_scene_tree *inside;
	struct wlr_scene_node *shadow; // NULL without effects

	struct wl_listener change;
	struct wl_listener placed;
	struct wl_listener destroy;
};

// What a program has said about who draws the frame. There are two protocols for it: GTK 3 knows only the older one.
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

struct rounding {
	struct wlr_box box;
	int radius;
};

// Only the corners of the window are round, and not those of a video in its middle.
static void round_buffer(struct wlr_scene_buffer *buffer, int x, int y, void *data) {
	const struct rounding *rounding = data;
	const struct wlr_box *box = &rounding->box;
	int width = buffer->dst_width, height = buffer->dst_height;
	bool left = x <= box->x, right = x + width >= box->x + box->width;
	bool top = y <= box->y, bottom = y + height >= box->y + box->height;
	int radius = rounding->radius;
	struct corners corners = {
		.top_left = top && left ? radius : 0,
		.top_right = top && right ? radius : 0,
		.bottom_right = bottom && right ? radius : 0,
		.bottom_left = bottom && left ? radius : 0,
	};
	effects_round(buffer, corners);
}

static void update(struct frame *frame) {
	const struct window *window = frame->window;
	bool loose = window->framed && !window->maximized && !window->fullscreen;
	int radius = loose ? RADIUS : 0;
	struct rounding rounding = {.box = {0, 0, window->box.width, window->box.height}, .radius = radius};
	// The walk begins at the place of the tree in its parent.
	wlr_scene_node_for_each_buffer(&frame->inside->node, round_buffer, &rounding);
	if (frame->shadow != NULL) {
		wlr_scene_node_set_enabled(frame->shadow, loose);
		effects_shadow_place(frame->shadow, rounding.box, radius, window->active ? SHADOW_ACTIVE : SHADOW_OTHER,
			window->active ? shadow_active : shadow_other);
	}
}

static void on_change(struct wl_listener *listener, void *data) {
	struct frame *frame = wl_container_of(listener, frame, change);
	update(frame);
}

static void on_placed(struct wl_listener *listener, void *data) {
	struct frame *frame = wl_container_of(listener, frame, placed);
	update(frame);
}

static void on_destroy(struct wl_listener *listener, void *data) {
	struct frame *frame = wl_container_of(listener, frame, destroy);
	wl_list_remove(&frame->change.link);
	wl_list_remove(&frame->placed.link);
	wl_list_remove(&frame->destroy.link);
	free(frame);
}

static void listen(struct wl_signal *signal, struct wl_listener *listener, wl_notify_func_t notify) {
	listener->notify = notify;
	wl_signal_add(signal, listener);
}

void frame_follow(struct window *window, struct wlr_scene_tree *inside) {
	struct frame *frame = calloc(1, sizeof(*frame));
	if (frame == NULL) {
		wlr_log_errno(WLR_ERROR, "Cannot keep the frame of a window");
		return;
	}
	frame->window = window;
	frame->inside = inside;
	frame->shadow = effects_shadow(window->tree);
	listen(&window->events.change, &frame->change, on_change);
	listen(&window->events.placed, &frame->placed, on_placed);
	listen(&window->tree->node.events.destroy, &frame->destroy, on_destroy);
	update(frame);
}

static void set_framed(struct wlr_surface *surface, bool framed) {
	struct wlr_xdg_toplevel *toplevel = wlr_xdg_toplevel_try_from_wlr_surface(surface);
	struct window *window = toplevel != NULL ? toplevel->base->data : NULL;
	if (window != NULL && window->framed != framed) {
		window->framed = framed;
		wl_signal_emit_mutable(&window->events.change, window);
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

void frames_start(struct server *server) {
	struct wlr_xdg_decoration_manager_v1 *manager = wlr_xdg_decoration_manager_v1_create(server->display);
	listen(&manager->events.new_toplevel_decoration, &parts.new_decoration, on_new_decoration);
	struct wlr_server_decoration_manager *older = wlr_server_decoration_manager_create(server->display);
	wlr_server_decoration_manager_set_default_mode(older, WLR_SERVER_DECORATION_MANAGER_MODE_SERVER);
	listen(&older->events.new_decoration, &parts.new_older, on_new_older);
}

void frames_finish(struct server *server) {
	wl_list_remove(&parts.new_decoration.link);
	wl_list_remove(&parts.new_older.link);
}
