#include "programs/lock.h"

#include <stdlib.h>
#include <wlr/types/wlr_compositor.h>
#include <wlr/types/wlr_cursor.h>
#include <wlr/types/wlr_output.h>
#include <wlr/types/wlr_output_layout.h>
#include <wlr/types/wlr_seat.h>
#include <wlr/types/wlr_session_lock_v1.h>
#include <wlr/util/log.h>

#include "base/server.h"
#include "base/tap.h"
#include "draw/scene.h"
#include "input/grab.h"
#include "programs/trust.h"
#include "screen/screen.h"
#include "screen/stage.h"
#include "window/choice.h"
#include "window/desk.h"

enum {
	LATEST = 1000, // milliseconds, after which nobody waits any longer for a screen that shows no picture
};

// A screen that perhaps still shows what was there before.
struct wait {
	struct wl_list link; // parts.waits
	uint32_t last; // the number of the picture that it had then
	struct wl_listener present;
	struct wl_listener destroy;
};

// What the program shows on one screen.
struct cover {
	struct wl_list link; // parts.covers
	struct wlr_session_lock_surface_v1 *surface;
	struct wlr_scene_tree *tree;
	struct wl_listener map;
	struct wl_listener destroy;
};

static struct {
	struct server *server;
	struct wlr_session_lock_manager_v1 *manager;
	struct wlr_session_lock_v1 *lock; // NULL also while the screens are locked and the program is gone
	struct wl_list waits;
	struct wl_list covers;
	struct wl_event_source *latest;

	struct wl_listener new_lock;
	struct wl_listener new_surface;
	struct wl_listener unlock;
	struct wl_listener lock_destroy;
	struct wl_listener screens_change;
	struct wl_listener pointer_grab;
	struct wl_listener keyboard_grab;
	struct wl_listener touch_grab;
} parts;

bool lock_hides(const struct wl_client *client, const struct wl_global *global) {
	return parts.manager != NULL && global == parts.manager->global && parts.server->has_desktop &&
		!parts.server->trusts_all && !trust_has(client);
}

// The program may show who is there once nothing else is on any screen

static void stop_waiting(struct wait *wait) {
	wl_list_remove(&wait->present.link);
	wl_list_remove(&wait->destroy.link);
	wl_list_remove(&wait->link);
	free(wait);
}

static void say_locked(void) {
	struct wait *wait, *next;
	wl_list_for_each_safe(wait, next, &parts.waits, link) {
		stop_waiting(wait);
	}
	wl_event_source_timer_update(parts.latest, 0);
	if (parts.lock != NULL) {
		wlr_session_lock_v1_send_locked(parts.lock);
	}
}

static int on_latest(void *data) {
	say_locked();
	return 0;
}

static void on_present(struct wl_listener *listener, void *data) {
	struct wait *wait = wl_container_of(listener, wait, present);
	const struct wlr_output_event_present *event = data;
	if (event->presented && (int32_t)(event->commit_seq - wait->last) > 0) {
		stop_waiting(wait);
		if (wl_list_empty(&parts.waits)) {
			say_locked();
		}
	}
}

static void on_wait_destroy(struct wl_listener *listener, void *data) {
	struct wait *wait = wl_container_of(listener, wait, destroy);
	stop_waiting(wait);
	if (wl_list_empty(&parts.waits)) {
		say_locked();
	}
}

static void wait_for(struct wlr_output *output) {
	struct wait *wait = output->enabled ? calloc(1, sizeof(*wait)) : NULL;
	if (wait == NULL) {
		return;
	}
	wait->last = output->commit_seq;
	wait->present.notify = on_present;
	wl_signal_add(&output->events.present, &wait->present);
	wait->destroy.notify = on_wait_destroy;
	wl_signal_add(&output->events.destroy, &wait->destroy);
	wl_list_insert(&parts.waits, &wait->link);
	wlr_output_schedule_frame(output);
}

// What the program shows

static void lay(const struct cover *cover) {
	const struct screen *screen = screens_of(parts.server, cover->surface->output);
	wlr_scene_node_set_enabled(&cover->tree->node, screen != NULL);
	if (screen == NULL) {
		return;
	}
	const struct wlr_box box = screens_box(parts.server, screen);
	const struct wlr_session_lock_surface_v1 *surface = cover->surface;
	wlr_scene_node_set_position(&cover->tree->node, box.x, box.y);
	if (!surface->configured || surface->pending.width != (uint32_t)box.width ||
			surface->pending.height != (uint32_t)box.height) {
		wlr_session_lock_surface_v1_configure(cover->surface, (uint32_t)box.width, (uint32_t)box.height);
	}
}

// One of them has the keyboard, on whichever screen it is.
static void give_keyboard(void) {
	const struct cover *cover;
	struct wlr_surface *surface = NULL;
	wl_list_for_each(cover, &parts.covers, link) {
		if (cover->surface->surface->mapped && cover->tree->node.enabled &&
				(surface == NULL || cover->surface->surface == parts.server->holder)) {
			surface = cover->surface->surface;
		}
	}
	desk_lock_keyboard(parts.server, surface);
}

static void on_map(struct wl_listener *listener, void *data) {
	give_keyboard();
	wl_signal_emit_mutable(&parts.server->events.let_go, NULL);
}

static void on_cover_destroy(struct wl_listener *listener, void *data) {
	struct cover *cover = wl_container_of(listener, cover, destroy);
	wl_list_remove(&cover->map.link);
	wl_list_remove(&cover->destroy.link);
	wl_list_remove(&cover->link);
	wlr_scene_node_destroy(&cover->tree->node);
	free(cover);
	if (parts.server->locked) {
		give_keyboard();
	}
}

static void on_new_surface(struct wl_listener *listener, void *data) {
	struct wlr_session_lock_surface_v1 *surface = data;
	struct cover *cover = calloc(1, sizeof(*cover));
	if (cover == NULL) {
		wlr_log_errno(WLR_ERROR, "Cannot show what locks a screen");
		return;
	}
	cover->surface = surface;
	cover->tree = wlr_scene_subsurface_tree_create(parts.server->depths[DEPTH_LOCK], surface->surface);
	cover->map.notify = on_map;
	wl_signal_add(&surface->surface->events.map, &cover->map);
	cover->destroy.notify = on_cover_destroy;
	wl_signal_add(&surface->events.destroy, &cover->destroy);
	wl_list_insert(&parts.covers, &cover->link);
	lay(cover);
}

static void on_screens_change(struct wl_listener *listener, void *data) {
	const struct cover *cover;
	wl_list_for_each(cover, &parts.covers, link) {
		lay(cover);
	}
	if (parts.server->locked) {
		give_keyboard();
	}
}

// Locking

// Menus and what is dragged would keep the pointer and the keyboard.
static void end_grabs(void *data) {
	struct wlr_seat *seat = parts.server->seat;
	if (parts.server->locked) {
		wlr_seat_pointer_end_grab(seat);
		wlr_seat_keyboard_end_grab(seat);
		wlr_seat_touch_end_grab(seat);
		wlr_seat_pointer_notify_clear_focus(seat);
		give_keyboard();
		wl_signal_emit_mutable(&parts.server->events.let_go, NULL);
	}
}

// The library is in the middle of it now.
static void on_grab(struct wl_listener *listener, void *data) {
	if (parts.server->locked) {
		wl_event_loop_add_idle(parts.server->loop, end_grabs, NULL);
	}
}

// Everything but what locks the screens. Behind it all is black.
static void show_others(bool shown) {
	for (int depth = 0; depth < DEPTH_COUNT; depth++) {
		wlr_scene_node_set_enabled(&parts.server->depths[depth]->node, shown != (depth == DEPTH_LOCK));
	}
}

static void lock_screens(void) {
	struct server *server = parts.server;
	server->locked = true;
	tap_spoil();
	choice_cancel();
	if (grab_is_on()) {
		grab_end(server->cursor->x, server->cursor->y);
	}
	stage_let_go(server);
	show_others(false);
	end_grabs(NULL);
	wl_signal_emit_mutable(&server->events.lock_change, NULL);
}

static void forget_lock(void) {
	wl_list_remove(&parts.new_surface.link);
	wl_list_remove(&parts.unlock.link);
	wl_list_remove(&parts.lock_destroy.link);
	parts.lock = NULL;
}

static void on_unlock(struct wl_listener *listener, void *data) {
	struct server *server = parts.server;
	forget_lock();
	server->locked = false;
	show_others(true);
	desk_hold_keyboard(server, NULL);
	wl_signal_emit_mutable(&server->events.lock_change, NULL);
	wlr_seat_pointer_notify_clear_focus(server->seat);
	wl_signal_emit_mutable(&server->events.let_go, NULL);
}

static void on_lock_destroy(struct wl_listener *listener, void *data) {
	forget_lock();
	if (!parts.server->ends) {
		wlr_log(WLR_ERROR, "The program that has locked the screens is gone, and they stay locked");
	}
}

static void on_new_lock(struct wl_listener *listener, void *data) {
	struct wlr_session_lock_v1 *lock = data;
	if (parts.lock != NULL) {
		wlr_session_lock_v1_destroy(lock); // It hears that it is not the one.
		return;
	}
	parts.lock = lock;
	parts.new_surface.notify = on_new_surface;
	wl_signal_add(&lock->events.new_surface, &parts.new_surface);
	parts.unlock.notify = on_unlock;
	wl_signal_add(&lock->events.unlock, &parts.unlock);
	parts.lock_destroy.notify = on_lock_destroy;
	wl_signal_add(&lock->events.destroy, &parts.lock_destroy);
	if (parts.server->locked) {
		say_locked();
		return;
	}
	lock_screens();
	const struct screen *screen;
	wl_list_for_each(screen, &parts.server->screens, link) {
		wait_for(screen->output);
	}
	if (wl_list_empty(&parts.waits)) {
		say_locked();
	} else {
		wl_event_source_timer_update(parts.latest, LATEST);
	}
}

void lock_start(struct server *server) {
	parts.server = server;
	wl_list_init(&parts.waits);
	wl_list_init(&parts.covers);
	parts.latest = wl_event_loop_add_timer(server->loop, on_latest, NULL);
	parts.manager = wlr_session_lock_manager_v1_create(server->display);
	if (parts.latest == NULL || parts.manager == NULL) {
		abort(); // At the start, when nothing is lost.
	}
	parts.new_lock.notify = on_new_lock;
	wl_signal_add(&parts.manager->events.new_lock, &parts.new_lock);
	parts.screens_change.notify = on_screens_change;
	wl_signal_add(&server->events.screens_change, &parts.screens_change);
	parts.pointer_grab.notify = on_grab;
	wl_signal_add(&server->seat->events.pointer_grab_begin, &parts.pointer_grab);
	parts.keyboard_grab.notify = on_grab;
	wl_signal_add(&server->seat->events.keyboard_grab_begin, &parts.keyboard_grab);
	parts.touch_grab.notify = on_grab;
	wl_signal_add(&server->seat->events.touch_grab_begin, &parts.touch_grab);
}

void lock_finish(struct server *server) {
	struct wait *wait, *next;
	wl_list_for_each_safe(wait, next, &parts.waits, link) {
		stop_waiting(wait);
	}
	wl_event_source_remove(parts.latest);
	wl_list_remove(&parts.new_lock.link);
	wl_list_remove(&parts.screens_change.link);
	wl_list_remove(&parts.pointer_grab.link);
	wl_list_remove(&parts.keyboard_grab.link);
	wl_list_remove(&parts.touch_grab.link);
}
