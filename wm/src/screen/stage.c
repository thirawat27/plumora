#include "screen/stage.h"

#include <time.h>
#include <wlr/types/wlr_output.h>

#include "base/server.h"
#include "draw/scene.h"
#include "screen/screen.h"

enum {
	REST = 100, // milliseconds
};

static struct {
	struct server *server;
	struct wl_event_source *timer; // while the picture stands still
	struct wl_listener screens_change;
} parts;

static struct screen *find(struct server *server) {
	struct screen *screen;
	wl_list_for_each(screen, &server->screens, link) {
		if (screen->stage) {
			return screen;
		}
	}
	return NULL;
}

// The programs go on meanwhile, so that all of it is right when the picture goes on as well.
static int on_timer(void *data) {
	struct screen *screen = find(parts.server);
	if (screen != NULL && screen->held != HELD_NOT) {
		struct timespec now;
		clock_gettime(CLOCK_MONOTONIC, &now);
		wlr_scene_output_send_frame_done(screen->scene_output, &now);
		wl_event_source_timer_update(parts.timer, REST);
	}
	return 0;
}

static void hold(struct screen *screen, bool still) {
	if ((screen->held != HELD_NOT) == still) {
		return;
	}
	screen->held = still ? HELD_SOON : HELD_NOT;
	// Otherwise the card would go on to draw the pointer on it.
	wlr_output_lock_software_cursors(screen->output, still);
	wlr_output_schedule_frame(screen->output);
	wl_event_source_timer_update(parts.timer, still ? REST : 0);
}

static void end(struct screen *screen) {
	hold(screen, false);
	screen->stage = false;
	wl_signal_emit_mutable(&parts.server->events.stage_change, screen);
}

void stage_change(struct server *server, uint32_t value) {
	struct screen *last = find(server), *screen = screens_used(server);
	if (last != NULL) {
		end(last);
	}
	if (screen != NULL && screen != last && wl_list_length(&server->screens) > 1) {
		screen->stage = true;
		wl_signal_emit_mutable(&server->events.stage_change, screen);
	}
}

void stage_hold(struct server *server, uint32_t value) {
	struct screen *screen = find(server);
	if (screen != NULL) {
		hold(screen, screen->held == HELD_NOT);
	}
}

// Without another screen, its owner would have no bar any more.
static void on_screens_change(struct wl_listener *listener, void *data) {
	struct screen *screen = find(parts.server);
	if (screen != NULL && wl_list_length(&parts.server->screens) < 2) {
		end(screen);
	}
}

void stage_let_go(struct server *server) {
	struct screen *screen = find(server);
	if (screen != NULL) {
		hold(screen, false);
	}
}

void stage_start(struct server *server) {
	parts.server = server;
	parts.timer = wl_event_loop_add_timer(server->loop, on_timer, NULL);
	parts.screens_change.notify = on_screens_change;
	wl_signal_add(&server->events.screens_change, &parts.screens_change);
}

void stage_finish(struct server *server) {
	wl_list_remove(&parts.screens_change.link);
	wl_event_source_remove(parts.timer);
}
