#include "screen/extra.h"

#include <stdlib.h>
#include <wlr/backend.h>
#include <wlr/backend/headless.h>
#include <wlr/backend/multi.h>
#include <wlr/types/wlr_output.h>
#include <wlr/util/log.h>

#include "base/server.h"

enum {
	MOST = 8, // each takes memory for its pictures
};

struct extra {
	struct wl_list link; // all, the last one first
	struct wlr_output *output;
	struct wl_listener destroy;
};

static struct wl_list all;
static struct wlr_backend *backend; // that all of them come from. It goes together with that of the server.

static bool begin(struct server *server) {
	if (backend != NULL) {
		return true;
	}
	backend = wlr_headless_backend_create(server->loop);
	if (backend == NULL || !wlr_multi_backend_add(server->backend, backend) || !wlr_backend_start(backend)) {
		wlr_backend_destroy(backend);
		backend = NULL;
		return false;
	}
	wl_list_init(&all);
	return true;
}

static void on_destroy(struct wl_listener *listener, void *data) {
	struct extra *extra = wl_container_of(listener, extra, destroy);
	wl_list_remove(&extra->link);
	wl_list_remove(&extra->destroy.link);
	free(extra);
}

void extra_add(struct server *server, int width, int height) {
	if (server->backend == NULL || !begin(server) || wl_list_length(&all) == MOST) {
		wlr_log(WLR_ERROR, "Cannot add another screen");
		return;
	}
	struct extra *extra = calloc(1, sizeof(*extra));
	struct wlr_output *output = extra != NULL ?
		wlr_headless_add_output(backend, (unsigned)width, (unsigned)height) : NULL;
	if (output == NULL) {
		free(extra);
		wlr_log(WLR_ERROR, "Cannot add another screen");
		return;
	}
	extra->output = output;
	extra->destroy.notify = on_destroy;
	wl_signal_add(&output->events.destroy, &extra->destroy);
	wl_list_insert(&all, &extra->link);
}

void extra_remove(struct server *server, uint32_t value) {
	if (backend != NULL && !wl_list_empty(&all)) {
		struct extra *last = wl_container_of(all.next, last, link);
		wlr_output_destroy(last->output);
	}
}
