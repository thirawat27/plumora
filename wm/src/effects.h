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
struct wlr_scene_rect;
struct wlr_scene_tree;

bool effects_exist(void);
// NULL when this window manager cannot draw on this computer, or only too slowly.
struct wlr_renderer *effects_renderer(struct wlr_backend *backend);
void effects_start(struct server *server);

struct corners {
	int top_left, top_right, bottom_right, bottom_left;
};

// Blurs what is behind this box of the tree. It ends with the tree.
void effects_blur(struct wlr_scene_tree *tree, struct wlr_box box, struct corners corners);

void effects_round(struct wlr_scene_buffer *buffer, struct corners corners);
void effects_round_rect(struct wlr_scene_rect *rect, struct corners corners);

// A line of one point along the inside of a box.
struct wlr_scene_node *effects_line(struct wlr_scene_tree *tree);
void effects_line_place(struct wlr_scene_node *line, struct wlr_box box, int radius, const float color[4]);

// The shadow of a box, which reaches this far beyond it. There is none inside of the box, so that glass stays clear.
struct wlr_scene_node *effects_shadow(struct wlr_scene_tree *tree);
void effects_shadow_place(struct wlr_scene_node *shadow, struct wlr_box box, int radius, int reach,
	const float color[4]);

#endif
