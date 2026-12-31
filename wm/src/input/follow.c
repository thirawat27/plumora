#include "input/follow.h"

#include "base/server.h"
#include "settings/settings.h"
#include "window/adjust.h"
#include "window/choice.h"
#include "window/desk.h"
#include "window/window.h"

static struct wl_event_source *raise;
static const struct window *raised; // the one that is to come to the front, only to compare it

static int on_raise(void *data) {
	struct server *server = data;
	if (server->active != NULL && server->active == raised) {
		desk_use(server, server->active);
	}
	raised = NULL;
	return 0;
}

void follow_start(struct server *server) {
	raise = wl_event_loop_add_timer(server->loop, on_raise, server);
}

void follow_finish(struct server *server) {
	wl_event_source_remove(raise);
}

void follow_pointer(struct server *server, struct window *window) {
	// Beside all windows the last one keeps the keyboard.
	if (settings()->focus != FOCUS_POINTER || window == NULL || window == server->active || server->holder != NULL ||
			choice_is_open() || adjust_is_on()) {
		return;
	}
	desk_use_behind(server, window);
	raised = window;
	wl_event_source_timer_update(raise, settings()->raise);
}
