#include "draw/background.h"

#include <pixman.h>
#include <stdlib.h>
#include <wlr/types/wlr_compositor.h>
#include <wlr/util/addon.h>
#include <wlr/util/log.h>

#include "base/server.h"
#include "draw/effects.h"
#include "draw/scene.h"
#include "draw/shape.h"
#include "ext-background-effect-v1-protocol.h"

// What a program has said about a surface.
struct wish {
	struct wl_resource *resource;
	struct wlr_surface *surface; // NULL when it is gone
	struct wlr_surface_synced synced;
	pixman_region32_t pending, current;
	struct wlr_addon addon; // surface.addons
};

// The blur behind a surface where it is shown.
struct follower {
	struct wlr_surface *surface;
	struct wlr_scene_tree *tree;
	// The blurred pieces, behind everything else in the tree. NULL when there are none.
	struct wlr_scene_tree *blur;
	pixman_region32_t blurred; // what they show, in the tree

	struct wl_listener commit;
	struct wl_listener surface_destroy;
	struct wl_listener tree_destroy;
};

static void init_state(void *state) {
	pixman_region32_init(state);
}

static void finish_state(void *state) {
	pixman_region32_fini(state);
}

static void move_state(void *to, void *from) {
	pixman_region32_copy(to, from);
}

static const struct wlr_surface_synced_impl synced_impl = {
	.state_size = sizeof(pixman_region32_t),
	.init_state = init_state,
	.finish_state = finish_state,
	.move_state = move_state,
};

static void forget_surface(struct wish *wish) {
	if (wish->surface != NULL) {
		wlr_surface_synced_finish(&wish->synced);
		wlr_addon_finish(&wish->addon);
		wish->surface = NULL;
	}
}

static void on_addon_destroy(struct wlr_addon *addon) {
	struct wish *wish = wl_container_of(addon, wish, addon);
	forget_surface(wish);
}

static const struct wlr_addon_interface addon_impl = {
	.name = "plumora_background",
	.destroy = on_addon_destroy,
};

static struct wish *wish_for(struct wlr_surface *surface) {
	struct wish *wish = NULL;
	struct wlr_addon *addon = wlr_addon_find(&surface->addons, NULL, &addon_impl);
	return addon != NULL ? wl_container_of(addon, wish, addon) : NULL;
}

static void on_wish_destroy(struct wl_resource *resource) {
	struct wish *wish = wl_resource_get_user_data(resource);
	forget_surface(wish);
	free(wish);
}

static void destroy(struct wl_client *client, struct wl_resource *resource) {
	wl_resource_destroy(resource);
}

static void set_blur_region(struct wl_client *client, struct wl_resource *resource, struct wl_resource *region) {
	struct wish *wish = wl_resource_get_user_data(resource);
	if (wish->surface == NULL) {
		wl_resource_post_error(resource, EXT_BACKGROUND_EFFECT_SURFACE_V1_ERROR_SURFACE_DESTROYED,
			"the surface is gone");
		return;
	}
	if (region != NULL) {
		pixman_region32_copy(&wish->pending, wlr_region_from_resource(region));
	} else {
		pixman_region32_clear(&wish->pending);
	}
}

static const struct ext_background_effect_surface_v1_interface wish_impl = {
	.destroy = destroy,
	.set_blur_region = set_blur_region,
};

static void get_background_effect(struct wl_client *client, struct wl_resource *manager, uint32_t id,
		struct wl_resource *surface_resource) {
	struct wlr_surface *surface = wlr_surface_from_resource(surface_resource);
	if (wish_for(surface) != NULL) {
		wl_resource_post_error(manager, EXT_BACKGROUND_EFFECT_MANAGER_V1_ERROR_BACKGROUND_EFFECT_EXISTS,
			"the surface has one already");
		return;
	}
	struct wish *wish = calloc(1, sizeof(*wish));
	struct wl_resource *resource = wish != NULL ? wl_resource_create(client,
		&ext_background_effect_surface_v1_interface, wl_resource_get_version(manager), id) : NULL;
	if (resource == NULL ||
			!wlr_surface_synced_init(&wish->synced, surface, &synced_impl, &wish->pending, &wish->current)) {
		// The resource has nothing to clean up yet.
		free(wish);
		wl_client_post_no_memory(client);
		return;
	}
	wish->resource = resource;
	wish->surface = surface;
	wlr_addon_init(&wish->addon, &surface->addons, NULL, &addon_impl);
	wl_resource_set_implementation(resource, &wish_impl, wish, on_wish_destroy);
}

static const struct ext_background_effect_manager_v1_interface manager_impl = {
	.destroy = destroy,
	.get_background_effect = get_background_effect,
};

static void on_bind(struct wl_client *client, void *data, uint32_t version, uint32_t id) {
	struct wl_resource *resource =
		wl_resource_create(client, &ext_background_effect_manager_v1_interface, (int)version, id);
	if (resource == NULL) {
		wl_client_post_no_memory(client);
		return;
	}
	wl_resource_set_implementation(resource, &manager_impl, NULL, NULL);
	ext_background_effect_manager_v1_send_capabilities(resource, EXT_BACKGROUND_EFFECT_MANAGER_V1_CAPABILITY_BLUR);
}

void background_start(struct server *server) {
	if (effects_exist()) {
		wl_global_create(server->display, &ext_background_effect_manager_v1_interface, 1, NULL, on_bind);
	}
}

// Where the surface lies in the tree: a window begins behind its own shadow, for example.
struct search {
	const struct wlr_surface *surface;
	struct wlr_scene_buffer *buffer;
	int x, y;
};

static void look_at(struct wlr_scene_buffer *buffer, int x, int y, void *data) {
	struct search *search = data;
	struct wlr_scene_surface *shown = wlr_scene_surface_try_from_buffer(buffer);
	if (shown != NULL && shown->surface == search->surface) {
		search->buffer = buffer;
		search->x = x;
		search->y = y;
	}
}

// Another region than one box, or one box with round corners, is rare.
#define MOST_PIECES 16

static void show_blur(struct follower *follower, const pixman_region32_t *region) {
	if (pixman_region32_equal(&follower->blurred, region)) {
		return;
	}
	pixman_region32_copy(&follower->blurred, region);
	if (follower->blur != NULL) {
		wlr_scene_node_destroy(&follower->blur->node);
		follower->blur = NULL;
	}
	struct piece pieces[MOST_PIECES];
	int count = shape_pieces(region, pieces, MOST_PIECES);
	if (count == 0 || (follower->blur = wlr_scene_tree_create(follower->tree)) == NULL) {
		return;
	}
	wlr_scene_node_lower_to_bottom(&follower->blur->node);
	for (int at = 0; at < count; at++) {
		effects_blur(follower->blur, pieces[at].box, pieces[at].corners);
	}
}

static void on_commit(struct wl_listener *listener, void *data) {
	struct follower *follower = wl_container_of(listener, follower, commit);
	struct wlr_surface *surface = follower->surface;
	struct wish *wish = wish_for(surface);
	struct search search = {.surface = surface};
	pixman_region32_t region;
	pixman_region32_init(&region);
	if (wish != NULL) {
		pixman_region32_intersect_rect(&region, &wish->current, 0, 0, (unsigned)surface->current.width,
			(unsigned)surface->current.height);
	}
	if (!pixman_region32_empty(&region)) {
		wlr_scene_node_for_each_buffer(&follower->tree->node, look_at, &search);
		// The search counts from the place of the tree in its own parent.
		pixman_region32_translate(&region, search.x - follower->tree->node.x, search.y - follower->tree->node.y);
	}
	if (search.buffer == NULL) {
		pixman_region32_clear(&region);
	}
	show_blur(follower, &region);
	pixman_region32_fini(&region);
}

static void stop_following(struct follower *follower) {
	wl_list_remove(&follower->commit.link);
	wl_list_remove(&follower->surface_destroy.link);
	wl_list_remove(&follower->tree_destroy.link);
	pixman_region32_fini(&follower->blurred);
	free(follower);
}

static void on_surface_destroy(struct wl_listener *listener, void *data) {
	struct follower *follower = wl_container_of(listener, follower, surface_destroy);
	if (follower->blur != NULL) {
		wlr_scene_node_destroy(&follower->blur->node);
	}
	stop_following(follower);
}

static void on_tree_destroy(struct wl_listener *listener, void *data) {
	struct follower *follower = wl_container_of(listener, follower, tree_destroy);
	stop_following(follower);
}

void background_follow(struct wlr_surface *surface, struct wlr_scene_tree *tree) {
	struct follower *follower = effects_exist() ? calloc(1, sizeof(*follower)) : NULL;
	if (follower == NULL) {
		return;
	}
	follower->surface = surface;
	follower->tree = tree;
	pixman_region32_init(&follower->blurred);
	follower->commit.notify = on_commit;
	wl_signal_add(&surface->events.commit, &follower->commit);
	follower->surface_destroy.notify = on_surface_destroy;
	wl_signal_add(&surface->events.destroy, &follower->surface_destroy);
	follower->tree_destroy.notify = on_tree_destroy;
	wl_signal_add(&tree->node.events.destroy, &follower->tree_destroy);
}
