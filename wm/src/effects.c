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

void effects_round(struct wlr_scene_buffer *buffer, struct corners corners) {
	wlr_scene_buffer_set_corner_radii(buffer,
		corner_radii_new(corners.top_left, corners.top_right, corners.bottom_right, corners.bottom_left));
}

struct wlr_scene_node *effects_shadow(struct wlr_scene_tree *tree) {
	const float none[4] = {0};
	struct wlr_scene_shadow *shadow = wlr_scene_shadow_create(tree, 0, 0, 0, 1, none);
	if (shadow == NULL) {
		return NULL;
	}
	wlr_scene_node_lower_to_bottom(&shadow->node);
	return &shadow->node;
}

void effects_shadow_place(struct wlr_scene_node *node, struct wlr_box box, int radius, int reach,
		const float color[4]) {
	struct wlr_scene_shadow *shadow = wlr_scene_shadow_from_node(node);
	wlr_scene_node_set_position(node, box.x - reach, box.y - reach);
	wlr_scene_shadow_set_size(shadow, box.width + 2 * reach, box.height + 2 * reach);
	wlr_scene_shadow_set_corner_radius(shadow, radius);
	wlr_scene_shadow_set_blur_sigma(shadow, (float)reach);
	wlr_scene_shadow_set_color(shadow, color);
	wlr_scene_shadow_set_clipped_region(shadow, (struct clipped_region){
		.area = {reach, reach, box.width, box.height},
		.corners = corner_radii_all(radius),
	});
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

void effects_round(struct wlr_scene_buffer *buffer, struct corners corners) {
}

struct wlr_scene_node *effects_shadow(struct wlr_scene_tree *tree) {
	return NULL;
}

void effects_shadow_place(struct wlr_scene_node *node, struct wlr_box box, int radius, int reach,
		const float color[4]) {
}

#endif
