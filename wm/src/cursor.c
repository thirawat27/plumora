#include "cursor.h"

#include <stdlib.h>
#include <wlr/types/wlr_cursor.h>
#include <wlr/types/wlr_xcursor_manager.h>

#include "server.h"

static struct wlr_xcursor_manager *shapes;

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

void cursor_show(struct server *server, const char *name) {
	wlr_cursor_set_xcursor(server->cursor, shapes, name);
}

struct wlr_xcursor_image *cursor_default_image(struct server *server) {
	struct wlr_xcursor *shape =
		wlr_xcursor_manager_load(shapes, 1) ? wlr_xcursor_manager_get_xcursor(shapes, "default", 1) : NULL;
	return shape != NULL ? shape->images[0] : NULL;
}
