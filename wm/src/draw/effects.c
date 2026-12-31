#include "draw/effects.h"

#include <stdlib.h>
#include <wlr/render/pixman.h>
#include <wlr/render/wlr_renderer.h>

#include "base/server.h"
#include "draw/card.h"
#include "draw/scene.h"

#if LUMINUS_EFFECTS

#include <scenefx/render/fx_renderer/fx_renderer.h>

bool effects_exist(void) {
	return true;
}

struct wlr_renderer *effects_renderer(struct wlr_backend *backend) {
	return card_draws(backend) ? fx_renderer_create(backend) : NULL;
}

void effects_start(struct server *server) {
	// Soft enough that no letter behind it can be read, and with a little grain against stripes.
	wlr_scene_set_blur_data(server->scene, 3, 6, 0.02f, 1.0f, 1.0f, 1.2f);
}

static struct fx_corner_radii radii(struct corners corners) {
	return corner_radii_new(corners.top_left, corners.top_right, corners.bottom_right, corners.bottom_left);
}

void effects_blur(struct wlr_scene_tree *tree, struct wlr_box box, struct corners corners) {
	struct wlr_scene_blur *blur = wlr_scene_blur_create(tree, box.width, box.height);
	if (blur != NULL) {
		wlr_scene_node_set_position(&blur->node, box.x, box.y);
		wlr_scene_blur_set_corner_radii(blur, radii(corners));
	}
}

void effects_round(struct wlr_scene_buffer *buffer, struct corners corners) {
	wlr_scene_buffer_set_corner_radii(buffer, radii(corners));
}

void effects_round_rect(struct wlr_scene_rect *rect, struct corners corners) {
	wlr_scene_rect_set_corner_radii(rect, radii(corners));
}

struct wlr_scene_node *effects_line(struct wlr_scene_tree *tree) {
	const float none[4] = {0};
	struct wlr_scene_rect *line = wlr_scene_rect_create(tree, 0, 0, none);
	return line != NULL ? &line->node : NULL;
}

void effects_line_place(struct wlr_scene_node *node, struct wlr_box box, int radius, const float color[4]) {
	struct wlr_scene_rect *line = wlr_scene_rect_from_node(node);
	wlr_scene_node_set_position(node, box.x, box.y);
	wlr_scene_rect_set_size(line, box.width, box.height);
	wlr_scene_rect_set_corner_radius(line, radius);
	wlr_scene_rect_set_clipped_region(line, (struct clipped_region){
		.area = {1, 1, box.width - 2, box.height - 2},
		.corners = corner_radii_all(radius - 1),
	});
	wlr_scene_rect_set_color(line, color);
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
	// Without 3D its own drawing is faster than OpenGL.
	if (getenv("WLR_RENDERER") == NULL && !card_draws(backend)) {
		return wlr_pixman_renderer_create();
	}
	return wlr_renderer_autocreate(backend);
}

void effects_start(struct server *server) {
}

void effects_blur(struct wlr_scene_tree *tree, struct wlr_box box, struct corners corners) {
}

// Our wlroots can do this much: see package/patches.
void effects_round(struct wlr_scene_buffer *buffer, struct corners corners) {
	wlr_scene_buffer_set_corner_radii(buffer,
		(int[]){corners.top_left, corners.top_right, corners.bottom_right, corners.bottom_left});
}

void effects_round_rect(struct wlr_scene_rect *rect, struct corners corners) {
	wlr_scene_rect_set_corner_radii(rect,
		(int[]){corners.top_left, corners.top_right, corners.bottom_right, corners.bottom_left});
}

struct wlr_scene_node *effects_line(struct wlr_scene_tree *tree) {
	const float none[4] = {0};
	struct wlr_scene_rect *line = wlr_scene_rect_create(tree, 0, 0, none);
	if (line == NULL) {
		return NULL;
	}
	wlr_scene_rect_set_border(line, 1);
	return &line->node;
}

void effects_line_place(struct wlr_scene_node *node, struct wlr_box box, int radius, const float color[4]) {
	struct wlr_scene_rect *line = wlr_scene_rect_from_node(node);
	wlr_scene_node_set_position(node, box.x, box.y);
	wlr_scene_rect_set_size(line, box.width, box.height);
	effects_round_rect(line, (struct corners){radius, radius, radius, radius});
	wlr_scene_rect_set_color(line, color);
}

struct wlr_scene_node *effects_shadow(struct wlr_scene_tree *tree) {
	return NULL;
}

void effects_shadow_place(struct wlr_scene_node *node, struct wlr_box box, int radius, int reach,
		const float color[4]) {
}

#endif
