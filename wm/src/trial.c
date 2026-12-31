#include "trial.h"

#include <signal.h>
#include <stdio.h>
#include <string.h>
#include <wlr/backend/headless.h>
#include <wlr/backend/multi.h>
#include <wlr/types/wlr_output.h>

#include "screen.h"
#include "server.h"

static struct server *owner;
static struct wl_event_source *signals[2];
static struct wl_listener new_output;

static bool is_plugged_in(const char *name) {
	const struct screen *screen;
	wl_list_for_each(screen, &owner->screens, link) {
		if (strcmp(screen->output->name, name) == 0) {
			return true;
		}
	}
	return false;
}

// It has the name of the one that was pulled out before, as if it were the same one.
static void on_new_output(struct wl_listener *listener, void *data) {
	struct wlr_output *output = data;
	char name[32];
	unsigned number = 1;
	do {
		snprintf(name, sizeof(name), "HEADLESS-%u", number++);
	} while (is_plugged_in(name));
	if (wlr_output_is_headless(output)) {
		wlr_output_set_name(output, name);
	}
}

static void plug_in(struct wlr_backend *backend, void *data) {
	if (wlr_backend_is_headless(backend)) {
		wlr_headless_add_output(backend, 1280, 720);
	}
}

static int on_plug_in(int number, void *data) {
	wlr_multi_for_each_backend(owner->backend, plug_in, NULL);
	return 0;
}

// The one with the highest number.
static int on_pull_out(int number, void *data) {
	struct wlr_output *last = NULL;
	const struct screen *screen;
	wl_list_for_each(screen, &owner->screens, link) {
		const char *name = screen->output->name;
		if (wlr_output_is_headless(screen->output) && (last == NULL || strlen(name) > strlen(last->name) ||
				(strlen(name) == strlen(last->name) && strcmp(name, last->name) > 0))) {
			last = screen->output;
		}
	}
	if (last != NULL) {
		wlr_output_destroy(last);
	}
	return 0;
}

void trial_start(struct server *server) {
	owner = server;
	new_output.notify = on_new_output;
	// Before the part that keeps the screens hears of it.
	wl_list_insert(&server->backend->events.new_output.listener_list, &new_output.link);
	signals[0] = wl_event_loop_add_signal(server->loop, SIGUSR1, on_plug_in, NULL);
	signals[1] = wl_event_loop_add_signal(server->loop, SIGUSR2, on_pull_out, NULL);
}

void trial_finish(struct server *server) {
	wl_list_remove(&new_output.link);
	for (int at = 0; at < 2; at++) {
		if (signals[at] != NULL) {
			wl_event_source_remove(signals[at]);
		}
	}
}
