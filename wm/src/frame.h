// The outside of a window: who draws its frame, its shadow and its round corners.
#ifndef PLUMORA_FRAME_H
#define PLUMORA_FRAME_H

struct server;
struct window;
struct wlr_scene_tree;

void frames_start(struct server *server);
void frames_finish(struct server *server);

// From now on the window looks the way it is to look. What it shows itself is in this tree.
void frame_follow(struct window *window, struct wlr_scene_tree *inside);

#endif
