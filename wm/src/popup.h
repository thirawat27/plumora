// The menus that a window or a layer opens, and the menus of those.
#ifndef LUMINUS_POPUP_H
#define LUMINUS_POPUP_H

struct server;
struct wlr_scene_tree;
struct wlr_xdg_popup;

// The menu lies in the tree `parent`. The tree `origin` begins where the window or the layer begins.
void popup_open(struct server *server, struct wlr_xdg_popup *popup, struct wlr_scene_tree *parent,
	struct wlr_scene_tree *origin);

#endif
