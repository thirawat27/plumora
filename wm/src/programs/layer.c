#include "programs/layer.h"

#include <stdlib.h>
#include <wlr/types/wlr_compositor.h>
#include <wlr/types/wlr_layer_shell_v1.h>
#include <wlr/types/wlr_output_layout.h>
#include <wlr/types/wlr_xdg_shell.h>
#include <wlr/util/log.h>

#include "base/server.h"
#include "draw/background.h"
#include "draw/scene.h"
#include "programs/popup.h"
#include "screen/screen.h"
#include "window/desk.h"
#include "window/window.h"

struct layer {
	enum owner owner; // OWNER_LAYER
	struct wl_list link; // server.layers
	struct server *server;
	struct wlr_layer_surface_v1 *surface;
	struct wlr_scene_layer_surface_v1 *scene;
	struct wlr_scene_tree *popups; // at the same place, in front of everything
	bool mapped;
	bool clicked; // it wants the keyboard only then

	struct wl_listener map;
	struct wl_listener unmap;
	struct wl_listener commit;
	struct wl_listener new_popup;
	struct wl_listener destroy;
};

static struct {
	struct server *server;
	struct wl_listener new_surface;
	struct wl_listener layout_change;
	struct wl_listener screen_gone;
	struct wl_listener stage_change;
	struct wl_listener lock_change;
} parts;

static struct wlr_scene_tree *tree_for(struct server *server, enum zwlr_layer_shell_v1_layer layer) {
	switch (layer) {
	case ZWLR_LAYER_SHELL_V1_LAYER_BACKGROUND:
		return server->depths[DEPTH_BACKGROUND];
	case ZWLR_LAYER_SHELL_V1_LAYER_BOTTOM:
		return server->depths[DEPTH_BOTTOM];
	case ZWLR_LAYER_SHELL_V1_LAYER_TOP:
		return server->depths[DEPTH_TOP];
	default:
		return server->depths[DEPTH_OVERLAY];
	}
}

// On a stage only the picture behind the windows is seen.
static bool is_seen(const struct layer *layer) {
	const struct screen *screen = screens_of(layer->server, layer->surface->output);
	return screen != NULL && (!screen->stage || layer->surface->current.layer == ZWLR_LAYER_SHELL_V1_LAYER_BACKGROUND);
}

// Those that keep a place for themselves come first, so that the others know what is left.
static void arrange_some(struct screen *screen, struct server *server, bool keeps_place, struct wlr_box *free) {
	const struct wlr_box all = screens_box(server, screen);
	struct layer *layer;
	wl_list_for_each_reverse(layer, &server->layers, link) {
		if (layer->surface->output != screen->output || !layer->surface->initialized ||
				(layer->surface->current.exclusive_zone > 0) != keeps_place) {
			continue;
		}
		const bool seen = is_seen(layer);
		wlr_scene_node_set_enabled(&layer->popups->node, seen);
		wlr_scene_node_set_enabled(&layer->scene->tree->node, seen);
		if (!seen) {
			// It gets a size, but no place.
			struct wlr_box none = all;
			wlr_scene_layer_surface_v1_configure(layer->scene, &all, &none);
			continue;
		}
		wlr_scene_layer_surface_v1_configure(layer->scene, &all, free);
		wlr_scene_node_set_position(&layer->popups->node, layer->scene->tree->node.x, layer->scene->tree->node.y);
	}
}

static void arrange(struct server *server, const struct wlr_output *output) {
	struct screen *screen = screens_of(server, output);
	if (screen == NULL) {
		return;
	}
	struct wlr_box free = screens_box(server, screen);
	arrange_some(screen, server, true, &free);
	arrange_some(screen, server, false, &free);
	if (!wlr_box_equal(&free, &screen->free)) {
		screen->free = free;
		wl_signal_emit_mutable(&server->events.screen_free, screen);
	}
}

// The foremost layer that keeps the keyboard gets it. One that was only clicked keeps it until something else is.
static void share_keyboard(struct server *server) {
	struct layer *layer, *holder = NULL;
	if (server->locked) {
		return;
	}
	wl_list_for_each(layer, &server->layers, link) {
		const struct wlr_layer_surface_v1_state *state = &layer->surface->current;
		bool keeps = state->keyboard_interactive == ZWLR_LAYER_SURFACE_V1_KEYBOARD_INTERACTIVITY_EXCLUSIVE &&
			state->layer >= ZWLR_LAYER_SHELL_V1_LAYER_TOP;
		bool asks = state->keyboard_interactive != ZWLR_LAYER_SURFACE_V1_KEYBOARD_INTERACTIVITY_NONE && layer->clicked;
		if (layer->mapped && is_seen(layer) && (keeps || asks) &&
				(holder == NULL || state->layer > holder->surface->current.layer)) {
			holder = layer;
		}
	}
	struct wlr_surface *surface = holder != NULL ? holder->surface->surface : NULL;
	if (surface != server->holder) {
		desk_hold_keyboard(server, surface);
	}
}

void layers_clicked(struct server *server, struct wlr_surface *surface) {
	struct wlr_surface *root = surface != NULL ? wlr_surface_get_root_surface(surface) : NULL;
	struct layer *layer;
	wl_list_for_each(layer, &server->layers, link) {
		layer->clicked = layer->surface->surface == root;
	}
	share_keyboard(server);
}

static void on_map(struct wl_listener *listener, void *data) {
	struct layer *layer = wl_container_of(listener, layer, map);
	layer->mapped = true;
	// Only what is seen takes a place.
	arrange(layer->server, layer->surface->output);
	share_keyboard(layer->server);
}

static void on_unmap(struct wl_listener *listener, void *data) {
	struct layer *layer = wl_container_of(listener, layer, unmap);
	layer->mapped = false;
	layer->clicked = false;
	arrange(layer->server, layer->surface->output);
	share_keyboard(layer->server);
}

static void on_commit(struct wl_listener *listener, void *data) {
	struct layer *layer = wl_container_of(listener, layer, commit);
	struct wlr_layer_surface_v1 *surface = layer->surface;
	if (surface->initial_commit || surface->current.committed != 0) {
		struct wlr_scene_tree *tree = tree_for(layer->server, surface->current.layer);
		if (layer->scene->tree->node.parent != tree) {
			wlr_scene_node_reparent(&layer->scene->tree->node, tree);
		}
		arrange(layer->server, surface->output);
		share_keyboard(layer->server);
	}
}

static void on_new_popup(struct wl_listener *listener, void *data) {
	struct layer *layer = wl_container_of(listener, layer, new_popup);
	popup_open(layer->server, data, layer->popups, layer->popups);
}

static void on_destroy(struct wl_listener *listener, void *data) {
	struct layer *layer = wl_container_of(listener, layer, destroy);
	struct server *server = layer->server;
	struct wlr_output *output = layer->surface->output;
	wl_list_remove(&layer->link);
	wl_list_remove(&layer->map.link);
	wl_list_remove(&layer->unmap.link);
	wl_list_remove(&layer->commit.link);
	wl_list_remove(&layer->new_popup.link);
	wl_list_remove(&layer->destroy.link);
	wlr_scene_node_destroy(&layer->popups->node);
	free(layer);
	if (output != NULL) {
		arrange(server, output);
	}
}

// The program hears of it and opens it again on another screen, if it wants to.
static void on_screen_gone(struct wl_listener *listener, void *data) {
	const struct screen *screen = data;
	struct layer *layer, *next;
	wl_list_for_each_safe(layer, next, &parts.server->layers, link) {
		if (layer->surface->output == screen->output) {
			layer->surface->output = NULL;
			wlr_layer_surface_v1_destroy(layer->surface);
		}
	}
}

static void on_stage_change(struct wl_listener *listener, void *data) {
	const struct screen *screen = data;
	arrange(parts.server, screen->output);
	share_keyboard(parts.server);
}

static void on_lock_change(struct wl_listener *listener, void *data) {
	share_keyboard(parts.server);
}

static void on_new_surface(struct wl_listener *listener, void *data) {
	struct server *server = parts.server;
	struct wlr_layer_surface_v1 *surface = data;
	if (surface->output == NULL) {
		// On the screen that is used.
		const struct screen *screen = screens_own(server);
		surface->output = screen != NULL ? screen->output : NULL;
	}
	struct layer *layer = screens_of(server, surface->output) != NULL ? calloc(1, sizeof(*layer)) : NULL;
	if (layer == NULL) {
		wlr_log(WLR_ERROR, "There is no place for the layer %s", surface->namespace);
		wlr_layer_surface_v1_destroy(surface);
		return;
	}
	layer->owner = OWNER_LAYER;
	layer->server = server;
	layer->surface = surface;
	layer->scene = wlr_scene_layer_surface_v1_create(tree_for(server, surface->pending.layer), surface);
	layer->scene->tree->node.data = layer;
	background_follow(surface->surface, layer->scene->tree);
	layer->popups = wlr_scene_tree_create(server->depths[DEPTH_POPUPS]);
	layer->popups->node.data = layer;
	wl_list_insert(&server->layers, &layer->link);

	layer->map.notify = on_map;
	wl_signal_add(&surface->surface->events.map, &layer->map);
	layer->unmap.notify = on_unmap;
	wl_signal_add(&surface->surface->events.unmap, &layer->unmap);
	layer->commit.notify = on_commit;
	wl_signal_add(&surface->surface->events.commit, &layer->commit);
	layer->new_popup.notify = on_new_popup;
	wl_signal_add(&surface->events.new_popup, &layer->new_popup);
	layer->destroy.notify = on_destroy;
	wl_signal_add(&surface->events.destroy, &layer->destroy);
}

static void on_layout_change(struct wl_listener *listener, void *data) {
	struct screen *screen;
	wl_list_for_each(screen, &parts.server->screens, link) {
		arrange(parts.server, screen->output);
	}
}

void layers_start(struct server *server) {
	wl_list_init(&server->layers);
	parts.server = server;
	struct wlr_layer_shell_v1 *shell = wlr_layer_shell_v1_create(server->display, 5);
	parts.new_surface.notify = on_new_surface;
	wl_signal_add(&shell->events.new_surface, &parts.new_surface);
	parts.screen_gone.notify = on_screen_gone;
	wl_signal_add(&server->events.screen_gone, &parts.screen_gone);
	parts.stage_change.notify = on_stage_change;
	wl_signal_add(&server->events.stage_change, &parts.stage_change);
	parts.lock_change.notify = on_lock_change;
	wl_signal_add(&server->events.lock_change, &parts.lock_change);
	parts.layout_change.notify = on_layout_change;
	wl_signal_add(&server->layout->events.change, &parts.layout_change);
}

void layers_finish(struct server *server) {
	wl_list_remove(&parts.new_surface.link);
	wl_list_remove(&parts.layout_change.link);
	wl_list_remove(&parts.screen_gone.link);
	wl_list_remove(&parts.stage_change.link);
	wl_list_remove(&parts.lock_change.link);
}
