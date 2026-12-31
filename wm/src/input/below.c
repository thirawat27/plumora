#include "input/below.h"

#include "draw/scene.h"
#include "window/window.h"

struct below below_at(struct server *server, double x, double y) {
	struct below below = {0};
	struct wlr_scene_node *node = NULL;
	// What is dragged lies in front of everything, but what counts is where it would fall.
	for (int depth = DEPTH_DRAG - 1; depth >= 0 && node == NULL; depth--) {
		node = wlr_scene_node_at(&server->depths[depth]->node, x, y, &below.x, &below.y);
	}
	if (node == NULL) {
		return below;
	}
	if (node->type == WLR_SCENE_NODE_BUFFER) {
		struct wlr_scene_surface *surface = wlr_scene_surface_try_from_buffer(wlr_scene_buffer_from_node(node));
		below.surface = surface != NULL ? surface->surface : NULL;
	}
	while (node != NULL && node->data == NULL) {
		node = node->parent != NULL ? &node->parent->node : NULL;
	}
	below.owner = node != NULL ? node->data : NULL;
	return below;
}

struct window *below_window(const struct below *below) {
	struct window *window = NULL;
	if (below->owner != NULL && *below->owner == OWNER_WINDOW) {
		window = wl_container_of(below->owner, window, owner);
	}
	return window;
}
