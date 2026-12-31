#include "cursor.h"

#include <stdbool.h>
#include <stdlib.h>
#include <wlr/types/wlr_cursor.h>
#include <wlr/types/wlr_xcursor_manager.h>

#include "server.h"

static struct wlr_xcursor_manager *shapes;
static bool hidden;

void cursor_start(struct server *server) {
	server->cursor = wlr_cursor_create();
	wlr_cursor_attach_output_layout(server->cursor, server->layout);
	shapes = wlr_xcursor_manager_create(getenv("XCURSOR_THEME"), 24);
}

void cursor_finish(struct server *server) {
	wlr_xcursor_manager_destroy(shapes);
	wlr_cursor_destroy(server->cursor);
	server->cursor = NULL;
}

void cursor_hide(struct server *server) {
	hidden = true;
	wlr_cursor_unset_image(server->cursor);
}

void cursor_reveal(struct server *server) {
	if (hidden) {
		hidden = false;
		cursor_show(server, "default");
	}
}

void cursor_show(struct server *server, const char *name) {
	if (!hidden) {
		wlr_cursor_set_xcursor(server->cursor, shapes, name);
	}
}

void cursor_show_surface(struct server *server, struct wlr_surface *surface, int x, int y) {
	if (!hidden) {
		wlr_cursor_set_surface(server->cursor, surface, x, y);
	}
}

struct wlr_xcursor_image *cursor_default_image(struct server *server) {
	struct wlr_xcursor *shape =
		wlr_xcursor_manager_load(shapes, 1) ? wlr_xcursor_manager_get_xcursor(shapes, "default", 1) : NULL;
	return shape != NULL ? shape->images[0] : NULL;
}
