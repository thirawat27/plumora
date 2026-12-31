// Everything that SceneFX can do and wlroots cannot. In the plain window manager there is nothing of it, and what cannot
// be done is simply left out.
#ifndef PLUMORA_EFFECTS_H
#define PLUMORA_EFFECTS_H

#include <stdbool.h>
#include <wlr/util/box.h>

struct server;
struct wlr_backend;
struct wlr_renderer;
struct wlr_scene_buffer;
struct wlr_scene_node;
struct wlr_scene_tree;

bool effects_exist(void);
struct wlr_renderer *effects_renderer(struct wlr_backend *backend);
void effects_start(struct server *server);

// Blurs what is behind this part of the tree, but only where the picture in front of it is not empty. NULL without
// effects.
struct wlr_scene_node *effects_blur(struct wlr_scene_tree *tree);
void effects_blur_place(struct wlr_scene_node *blur, struct wlr_box box, struct wlr_scene_buffer *front);

struct corners {
	int top_left, top_right, bottom_right, bottom_left;
};
void effects_round(struct wlr_scene_buffer *buffer, struct corners corners);

// The shadow of a box, which reaches this far beyond it. There is none inside of the box, so that glass stays clear.
struct wlr_scene_node *effects_shadow(struct wlr_scene_tree *tree);
void effects_shadow_place(struct wlr_scene_node *shadow, struct wlr_box box, int radius, int reach,
	const float color[4]);

#endif
