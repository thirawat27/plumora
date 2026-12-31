#include "programs/popup.h"

#include <stdlib.h>
#include <wlr/types/wlr_compositor.h>
#include <wlr/types/wlr_xdg_shell.h>
#include <wlr/util/log.h>

#include "base/server.h"
#include "draw/background.h"
#include "draw/scene.h"
#include "screen/screen.h"

struct popup {
	struct server *server;
	struct wlr_xdg_popup *popup;
	struct wlr_scene_tree *tree;
	struct wlr_scene_tree *origin;

	struct wl_listener commit;
	struct wl_listener reposition;
	struct wl_listener new_popup;
	struct wl_listener destroy;
};

// Keeps it on the screen where its window begins.
static void keep_on_screen(struct popup *popup) {
	int x, y;
	wlr_scene_node_coords(&popup->origin->node, &x, &y);
	struct screen *screen = screens_at(popup->server, x + popup->popup->scheduled.geometry.x,
		y + popup->popup->scheduled.geometry.y);
	if (screen == NULL) {
		return;
	}
	struct wlr_box box = screens_box(popup->server, screen);
	box.x -= x;
	box.y -= y;
	wlr_xdg_popup_unconstrain_from_box(popup->popup, &box);
}

static void on_commit(struct wl_listener *listener, void *data) {
	struct popup *popup = wl_container_of(listener, popup, commit);
	if (popup->popup->base->initial_commit) {
		keep_on_screen(popup);
		wlr_xdg_surface_schedule_configure(popup->popup->base);
	}
}

static void on_reposition(struct wl_listener *listener, void *data) {
	struct popup *popup = wl_container_of(listener, popup, reposition);
	keep_on_screen(popup);
}

static void on_new_popup(struct wl_listener *listener, void *data) {
	struct popup *popup = wl_container_of(listener, popup, new_popup);
	popup_open(popup->server, data, popup->tree, popup->origin);
}

static void on_destroy(struct wl_listener *listener, void *data) {
	struct popup *popup = wl_container_of(listener, popup, destroy);
	wl_list_remove(&popup->commit.link);
	wl_list_remove(&popup->reposition.link);
	wl_list_remove(&popup->new_popup.link);
	wl_list_remove(&popup->destroy.link);
	free(popup);
}

void popup_open(struct server *server, struct wlr_xdg_popup *xdg_popup, struct wlr_scene_tree *parent,
		struct wlr_scene_tree *origin) {
	struct popup *popup = calloc(1, sizeof(*popup));
	if (popup == NULL) {
		wlr_log_errno(WLR_ERROR, "Cannot keep a menu");
		wlr_xdg_popup_destroy(xdg_popup);
		return;
	}
	popup->server = server;
	popup->popup = xdg_popup;
	popup->origin = origin;
	// It is gone together with the surface.
	popup->tree = wlr_scene_xdg_surface_create(parent, xdg_popup->base);
	background_follow(xdg_popup->base->surface, popup->tree);

	popup->commit.notify = on_commit;
	wl_signal_add(&xdg_popup->base->surface->events.commit, &popup->commit);
	popup->reposition.notify = on_reposition;
	wl_signal_add(&xdg_popup->events.reposition, &popup->reposition);
	popup->new_popup.notify = on_new_popup;
	wl_signal_add(&xdg_popup->base->events.new_popup, &popup->new_popup);
	popup->destroy.notify = on_destroy;
	wl_signal_add(&xdg_popup->events.destroy, &popup->destroy);
}
