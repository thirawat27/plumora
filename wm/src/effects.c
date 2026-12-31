#include "effects.h"

#include <wlr/render/wlr_renderer.h>

#include "scene.h"
#include "server.h"

#if PLUMORA_EFFECTS

#include <scenefx/render/fx_renderer/fx_renderer.h>

bool effects_exist(void) {
	return true;
}

struct wlr_renderer *effects_renderer(struct wlr_backend *backend) {
	return fx_renderer_create(backend);
}

void effects_start(struct server *server) {
	// Soft enough that no letter behind it can be read, and with a little grain against stripes.
	wlr_scene_set_blur_data(server->scene, 3, 6, 0.02f, 1.0f, 1.0f, 1.2f);
}

struct wlr_scene_node *effects_blur(struct wlr_scene_tree *tree) {
	struct wlr_scene_blur *blur = wlr_scene_blur_create(tree, 0, 0);
	if (blur == NULL) {
		return NULL;
	}
	wlr_scene_node_lower_to_bottom(&blur->node);
	return &blur->node;
}

void effects_blur_place(struct wlr_scene_node *node, struct wlr_box box, struct wlr_scene_buffer *front) {
	struct wlr_scene_blur *blur = wlr_scene_blur_from_node(node);
	wlr_scene_node_set_position(node, box.x, box.y);
	wlr_scene_blur_set_size(blur, box.width, box.height);
	wlr_scene_blur_set_transparency_mask_source(blur, front);
}

#else

bool effects_exist(void) {
	return false;
}

struct wlr_renderer *effects_renderer(struct wlr_backend *backend) {
	return wlr_renderer_autocreate(backend);
}

void effects_start(struct server *server) {
}

struct wlr_scene_node *effects_blur(struct wlr_scene_tree *tree) {
	return NULL;
}

void effects_blur_place(struct wlr_scene_node *node, struct wlr_box box, struct wlr_scene_buffer *front) {
}

#endif
