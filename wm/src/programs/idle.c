#include "programs/idle.h"

#include <stdlib.h>
#include <time.h>
#include <wlr/types/wlr_compositor.h>
#include <wlr/types/wlr_cursor.h>
#include <wlr/types/wlr_idle_inhibit_v1.h>
#include <wlr/types/wlr_idle_notify_v1.h>
#include <wlr/types/wlr_output.h>
#include <wlr/types/wlr_output_power_management_v1.h>
#include <wlr/util/log.h>

#include "base/server.h"
#include "draw/scene.h"
#include "programs/trust.h"
#include "screen/screen.h"

enum {
	LOOK = 2000, // milliseconds between two looks at the films that play
	CALM = 500, // milliseconds, in which the key that switched the screens off goes up again
	SIGNALS = 9,
};

static struct {
	struct server *server;
	struct wlr_idle_notifier_v1 *notifier;
	struct wlr_idle_inhibit_manager_v1 *inhibitors;
	struct wlr_output_power_manager_v1 *power;
	struct wl_event_source *look;
	bool inhibited;
	bool asleep; // at least one screen
	int64_t since; // the milliseconds when the last one fell asleep

	struct wl_listener new_inhibitor;
	struct wl_listener set_power;
	struct wl_listener moves[SIGNALS]; // of the pointer and of fingers
} parts;

bool idle_hides(const struct wl_client *client, const struct wl_global *global) {
	return parts.power != NULL && global == parts.power->global && parts.server->has_desktop &&
		!parts.server->trusts_all && !trust_has(client);
}

// Films

struct look {
	const struct wlr_surface *surface;
	bool seen;
};

// Only parts that are shown come here, and one that is covered or beside all screens is on none.
static void look_at(struct wlr_scene_buffer *buffer, int x, int y, void *data) {
	struct look *look = data;
	const struct wlr_scene_surface *surface = wlr_scene_surface_try_from_buffer(buffer);
	look->seen = look->seen || (surface != NULL && surface->surface == look->surface && buffer->primary_output != NULL);
}

// One counts as long as a part of its window is seen on a screen.
static bool is_inhibited(void) {
	const struct wlr_idle_inhibitor_v1 *inhibitor;
	wl_list_for_each(inhibitor, &parts.inhibitors->inhibitors, link) {
		struct look look = {.surface = inhibitor->surface};
		wlr_scene_node_for_each_buffer(&parts.server->scene->tree.node, look_at, &look);
		if (look.seen) {
			return true;
		}
	}
	return false;
}

// Windows are covered and put away in many ways, so it looks from time to time, but only while there is such a program.
static int on_look(void *data) {
	const bool inhibited = is_inhibited();
	if (inhibited != parts.inhibited) {
		parts.inhibited = inhibited;
		wlr_idle_notifier_v1_set_inhibited(parts.notifier, inhibited);
	}
	wl_event_source_timer_update(parts.look, wl_list_empty(&parts.inhibitors->inhibitors) ? 0 : LOOK);
	return 0;
}

static void on_new_inhibitor(struct wl_listener *listener, void *data) {
	wl_event_source_timer_update(parts.look, 1);
}

// Screens

static int64_t now(void) {
	struct timespec time;
	clock_gettime(CLOCK_MONOTONIC, &time);
	return (int64_t)time.tv_sec * 1000 + time.tv_nsec / 1000000;
}

// Everything stays where it is on it meanwhile.
static void set_power(struct screen *screen, bool on) {
	if (screen->output->enabled == on) {
		return;
	}
	struct setup setup = screen->setup;
	setup.on = on;
	if (!mode_set(screen->output, &setup)) {
		wlr_log(WLR_ERROR, "Cannot switch the screen %s %s", screen->output->name, on ? "on" : "off");
	} else if (!on) {
		parts.asleep = true;
		parts.since = now();
	}
}

static void on_set_power(struct wl_listener *listener, void *data) {
	const struct wlr_output_power_v1_set_mode_event *event = data;
	struct screen *screen = screens_of(parts.server, event->output);
	if (screen != NULL) {
		set_power(screen, event->mode == ZWLR_OUTPUT_POWER_V1_MODE_ON);
	}
}

void idle_end(void) {
	wlr_idle_notifier_v1_notify_activity(parts.notifier, parts.server->seat);
	// A program that has broken meanwhile would leave a person with black screens.
	if (parts.asleep && now() - parts.since > CALM) {
		parts.asleep = false;
		struct screen *screen;
		wl_list_for_each(screen, &parts.server->screens, link) {
			set_power(screen, true);
		}
	}
}

static void on_move(struct wl_listener *listener, void *data) {
	idle_end();
}

void idle_start(struct server *server) {
	parts.server = server;
	parts.notifier = wlr_idle_notifier_v1_create(server->display);
	parts.inhibitors = wlr_idle_inhibit_v1_create(server->display);
	parts.power = wlr_output_power_manager_v1_create(server->display);
	parts.look = wl_event_loop_add_timer(server->loop, on_look, NULL);
	if (parts.notifier == NULL || parts.inhibitors == NULL || parts.power == NULL || parts.look == NULL) {
		abort(); // At the start, when nothing is lost.
	}
	parts.new_inhibitor.notify = on_new_inhibitor;
	wl_signal_add(&parts.inhibitors->events.new_inhibitor, &parts.new_inhibitor);
	parts.set_power.notify = on_set_power;
	wl_signal_add(&parts.power->events.set_mode, &parts.set_power);

	struct wlr_cursor *cursor = server->cursor;
	struct wl_signal *signals[SIGNALS] = {&cursor->events.motion, &cursor->events.motion_absolute, &cursor->events.button,
		&cursor->events.axis, &cursor->events.touch_down, &cursor->events.touch_motion, &cursor->events.swipe_begin,
		&cursor->events.pinch_begin, &cursor->events.hold_begin};
	for (int at = 0; at < SIGNALS; at++) {
		parts.moves[at].notify = on_move;
		wl_signal_add(signals[at], &parts.moves[at]);
	}
}

void idle_finish(struct server *server) {
	wl_event_source_remove(parts.look);
	wl_list_remove(&parts.new_inhibitor.link);
	wl_list_remove(&parts.set_power.link);
	for (int at = 0; at < SIGNALS; at++) {
		wl_list_remove(&parts.moves[at].link);
	}
}
