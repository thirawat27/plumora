#include "trial.h"

#include <signal.h>
#include <wlr/backend/headless.h>
#include <wlr/backend/multi.h>
#include <wlr/types/wlr_output.h>

#include "screen.h"
#include "server.h"

static struct wl_event_source *signals[2];

static void plug_in(struct wlr_backend *backend, void *data) {
	if (wlr_backend_is_headless(backend)) {
		wlr_headless_add_output(backend, 1280, 720);
	}
}

static int on_plug_in(int number, void *data) {
	struct server *server = data;
	wlr_multi_for_each_backend(server->backend, plug_in, NULL);
	return 0;
}

static int on_pull_out(int number, void *data) {
	struct server *server = data;
	if (!wl_list_empty(&server->screens)) {
		struct screen *newest = wl_container_of(server->screens.next, newest, link);
		if (wlr_output_is_headless(newest->output)) {
			wlr_output_destroy(newest->output);
		}
	}
	return 0;
}

void trial_start(struct server *server) {
	signals[0] = wl_event_loop_add_signal(server->loop, SIGUSR1, on_plug_in, server);
	signals[1] = wl_event_loop_add_signal(server->loop, SIGUSR2, on_pull_out, server);
}

void trial_finish(struct server *server) {
	for (int at = 0; at < 2; at++) {
		if (signals[at] != NULL) {
			wl_event_source_remove(signals[at]);
		}
	}
}
