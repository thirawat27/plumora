#include "input/touch.h"

#include <linux/input-event-codes.h>
#include <math.h>
#include <stdlib.h>
#include <wlr/types/wlr_cursor.h>
#include <wlr/types/wlr_data_device.h>
#include <wlr/types/wlr_seat.h>
#include <wlr/types/wlr_touch.h>
#include <wlr/util/log.h>

#include "base/server.h"
#include "draw/scene.h"
#include "input/below.h"
#include "input/cursor.h"
#include "input/grab.h"
#include "input/point.h"
#include "input/pointer.h"
#include "input/press.h"
#include "screen/screen.h"
#include "settings/trigger.h"
#include "window/frame.h"

enum {
	REST = 500, // milliseconds, until a finger that does not move means the right button
	STILL = 8, // points that a finger that rests may move
	EDGE = 16, // points from the edge of the screen where a swipe into it begins
	INTO = 60, // points that are such a swipe
	UNSURE = 200, // milliseconds, until a finger there that does not move is an ordinary one
};

enum role {
	ROLE_NONE, // nothing that it does means anything any more
	ROLE_EDGE, // it may become a swipe from the edge, and nobody has heard of it yet
	ROLE_TOUCH, // it belongs to a program
	ROLE_TAP, // it may become a click
	ROLE_MOUSE, // it does what a mouse with its button held down does
	ROLE_HOLD, // it holds a window
};

struct finger {
	struct wl_list link;
	int32_t id;
	enum role role;
	int edge; // that it came from
	double from_x, from_y, x, y;
	double origin_x, origin_y; // of the surface where it went down
};

static struct {
	struct server *server;
	struct wl_list fingers;
	struct finger *first; // the one that the cursor is with, or NULL
	struct wl_event_source *rest;
	uint32_t time; // of the last event

	struct wl_listener down;
	struct wl_listener motion;
	struct wl_listener up;
	struct wl_listener cancel;
	struct wl_listener frame;
} parts;

static struct finger *finger_of(int32_t id) {
	struct finger *finger;
	wl_list_for_each(finger, &parts.fingers, link) {
		if (finger->id == id) {
			return finger;
		}
	}
	return NULL;
}

// A program must not think that the finger is still there.
static void take_from_program(struct finger *finger) {
	struct wlr_seat *seat = parts.server->seat;
	const struct wlr_touch_point *point = wlr_seat_touch_get_point(seat, finger->id);
	if (point != NULL) {
		wlr_seat_touch_notify_cancel(seat, point->client);
	}
}

static void leave(struct finger *finger) {
	if (parts.first == finger) {
		parts.first = NULL;
		wl_event_source_timer_update(parts.rest, 0);
		// No button and no part of a window stays lit where no pointer is.
		frame_point(NULL, 0, 0);
		wlr_seat_pointer_notify_clear_focus(parts.server->seat);
	}
	wl_list_remove(&finger->link);
	free(finger);
}

// Something hears of it now, at the place where it went down.
static void land(struct finger *finger, uint32_t time, bool alone) {
	struct server *server = parts.server;
	const double x = finger->from_x, y = finger->from_y;
	const struct below below = below_at(server, x, y);
	finger->role = ROLE_NONE;
	if (below.surface != NULL && wlr_surface_accepts_touch(below.surface, server->seat)) {
		if (alone) {
			press_use(server, &below);
		}
		finger->origin_x = x - below.x;
		finger->origin_y = y - below.y;
		if (wlr_seat_touch_notify_down(server->seat, below.surface, time, finger->id, below.x, below.y) != 0) {
			finger->role = ROLE_TOUCH;
		}
	} else if (alone) {
		finger->role = ROLE_TAP;
		point_put(server, x, y, time);
		wl_event_source_timer_update(parts.rest, REST);
	}
}

// The edge that it came from, if a swipe from there means something, or -1.
static int edge_at(double x, double y) {
	const struct screen *screen = screens_at(parts.server, x, y);
	if (screen == NULL || parts.server->holder != NULL || parts.server->locked) {
		return -1;
	}
	const struct wlr_box box = screens_box(parts.server, screen);
	const double away[] = {
		[TOUCH_LEFT] = x - box.x,
		[TOUCH_RIGHT] = box.x + box.width - x,
		[TOUCH_TOP] = y - box.y,
		[TOUCH_BOTTOM] = box.y + box.height - y,
	};
	int nearest = -1;
	for (int edge = TOUCH_LEFT; edge <= TOUCH_BOTTOM; edge++) {
		if (away[edge] < EDGE && (nearest < 0 || away[edge] < away[nearest]) &&
				trigger_is_set((struct trigger){.kind = TRIGGER_TOUCH, .which = edge})) {
			nearest = edge;
		}
	}
	return nearest;
}

// It was no swipe from the edge.
static void leave_edge(struct finger *finger, uint32_t time) {
	wl_event_source_timer_update(parts.rest, 0);
	land(finger, time, true);
	wlr_seat_touch_notify_frame(parts.server->seat);
}

static void follow_from_edge(struct finger *finger, uint32_t time) {
	const double across = finger->x - finger->from_x, down = finger->y - finger->from_y;
	const bool lies = finger->edge == TOUCH_LEFT || finger->edge == TOUCH_RIGHT;
	const bool back = finger->edge == TOUCH_RIGHT || finger->edge == TOUCH_BOTTOM;
	const double into = (lies ? across : down) * (back ? -1 : 1), along = fabs(lies ? down : across);
	if (into >= INTO && into > along) {
		finger->role = ROLE_NONE;
		wl_event_source_timer_update(parts.rest, 0);
		trigger_do(parts.server, (struct trigger){.kind = TRIGGER_TOUCH, .which = finger->edge});
	} else if (along > STILL && along > into) {
		leave_edge(finger, time);
	}
}

static int on_rest(void *data) {
	struct finger *finger = parts.first;
	if (finger != NULL && finger->role == ROLE_EDGE) {
		// One that is on its way is only slow.
		if (hypot(finger->x - finger->from_x, finger->y - finger->from_y) <= STILL) {
			leave_edge(finger, parts.time + UNSURE);
		}
		return 0;
	}
	if (finger != NULL && finger->role == ROLE_TAP) {
		finger->role = ROLE_NONE;
		pointer_button(parts.server, BTN_RIGHT, true, parts.time + REST);
		pointer_button(parts.server, BTN_RIGHT, false, parts.time + REST);
		wlr_seat_pointer_notify_frame(parts.server->seat);
	}
	return 0;
}

static void follow(struct finger *finger, struct wlr_input_device *device, double x, double y) {
	wlr_cursor_absolute_to_layout_coords(parts.server->cursor, device, x, y, &finger->x, &finger->y);
}

static void on_down(struct wl_listener *listener, void *data) {
	const struct wlr_touch_down_event *event = data;
	struct server *server = parts.server;
	struct finger *finger = finger_of(event->touch_id) == NULL ? calloc(1, sizeof(*finger)) : NULL;
	if (finger == NULL) {
		wlr_log(WLR_ERROR, "Cannot follow a finger");
		return;
	}
	if (parts.first != NULL && parts.first->role == ROLE_EDGE) {
		leave_edge(parts.first, event->time_msec); // Two of them are no swipe.
	}
	const bool alone = wl_list_empty(&parts.fingers) && !grab_is_on();
	finger->id = event->touch_id;
	wl_list_insert(&parts.fingers, &finger->link);
	follow(finger, &event->touch->base, event->x, event->y);
	finger->from_x = finger->x;
	finger->from_y = finger->y;
	parts.time = event->time_msec;
	if (alone) {
		parts.first = finger;
		wlr_seat_pointer_notify_clear_focus(server->seat);
		cursor_hide(server);
		wlr_cursor_warp_closest(server->cursor, NULL, finger->x, finger->y);
	}
	finger->edge = alone ? edge_at(finger->x, finger->y) : -1;
	if (finger->edge >= 0) {
		finger->role = ROLE_EDGE;
		wl_event_source_timer_update(parts.rest, UNSURE);
	} else {
		land(finger, event->time_msec, alone);
	}
}

// What it drags falls into the surface that is below the finger, not into the one where it went down.
static void drag(const struct finger *finger, uint32_t time) {
	struct wlr_seat *seat = parts.server->seat;
	const struct below below = below_at(parts.server, finger->x, finger->y);
	wlr_scene_node_set_position(&parts.server->depths[DEPTH_DRAG]->node, (int)finger->x, (int)finger->y);
	if (below.surface != NULL) {
		wlr_seat_touch_point_focus(seat, below.surface, time, finger->id, below.x, below.y);
	} else {
		wlr_seat_touch_notify_clear_focus(seat, time, finger->id);
		wlr_seat_touch_point_clear_focus(seat, time, finger->id);
	}
	wlr_seat_touch_notify_motion(seat, time, finger->id, below.x, below.y);
}

static bool drags(const struct finger *finger) {
	const struct wlr_drag *drag = parts.server->seat->drag;
	return drag != NULL && drag->grab_type == WLR_DRAG_GRAB_KEYBOARD_TOUCH && drag->touch_id == finger->id;
}

// It is somewhere else now, and does there what it does.
static void move(struct finger *finger, uint32_t time) {
	struct server *server = parts.server;
	if (finger->role == ROLE_TOUCH && finger == parts.first && grab_is_on()) {
		// The program has asked to be moved with it.
		take_from_program(finger);
		finger->role = ROLE_HOLD;
	}
	if (finger->role == ROLE_TAP && hypot(finger->x - finger->from_x, finger->y - finger->from_y) > STILL) {
		finger->role = ROLE_MOUSE;
		pointer_button(server, BTN_LEFT, true, time);
	}
	switch (finger->role) {
	case ROLE_NONE:
	case ROLE_EDGE:
	case ROLE_TAP:
		break;
	case ROLE_TOUCH:
		if (finger == parts.first) {
			wlr_cursor_warp_closest(server->cursor, NULL, finger->x, finger->y);
		}
		if (drags(finger)) {
			drag(finger, time);
		} else {
			wlr_seat_touch_notify_motion(server->seat, time, finger->id, finger->x - finger->origin_x,
				finger->y - finger->origin_y);
		}
		break;
	case ROLE_MOUSE:
	case ROLE_HOLD:
		point_put(server, finger->x, finger->y, time);
		break;
	}
}

static void on_motion(struct wl_listener *listener, void *data) {
	const struct wlr_touch_motion_event *event = data;
	struct finger *finger = finger_of(event->touch_id);
	if (finger == NULL) {
		return;
	}
	parts.time = event->time_msec;
	follow(finger, &event->touch->base, event->x, event->y);
	if (finger->role == ROLE_EDGE) {
		follow_from_edge(finger, event->time_msec);
	}
	move(finger, event->time_msec);
}

static void on_up(struct wl_listener *listener, void *data) {
	const struct wlr_touch_up_event *event = data;
	struct server *server = parts.server;
	struct finger *finger = finger_of(event->touch_id);
	if (finger == NULL) {
		return;
	}
	parts.time = event->time_msec;
	if (finger->role == ROLE_EDGE) {
		leave_edge(finger, event->time_msec);
		move(finger, event->time_msec); // It may have gone a little way.
	}
	switch (finger->role) {
	case ROLE_NONE:
	case ROLE_EDGE:
		break;
	case ROLE_TOUCH:
		wlr_seat_touch_notify_up(server->seat, event->time_msec, finger->id);
		if (finger == parts.first && grab_is_on()) {
			grab_end(server->cursor->x, server->cursor->y);
		}
		break;
	case ROLE_TAP:
		pointer_button(server, BTN_LEFT, true, event->time_msec);
		pointer_button(server, BTN_LEFT, false, event->time_msec);
		break;
	case ROLE_MOUSE:
	case ROLE_HOLD:
		pointer_button(server, BTN_LEFT, false, event->time_msec);
		break;
	}
	wlr_seat_pointer_notify_frame(server->seat);
	leave(finger);
}

static void on_cancel(struct wl_listener *listener, void *data) {
	const struct wlr_touch_cancel_event *event = data;
	struct finger *finger = finger_of(event->touch_id);
	if (finger == NULL) {
		return;
	}
	if (finger->role == ROLE_TOUCH) {
		take_from_program(finger);
	}
	if (finger->role == ROLE_MOUSE || finger->role == ROLE_HOLD || (finger == parts.first && grab_is_on())) {
		pointer_button(parts.server, BTN_LEFT, false, event->time_msec);
	}
	leave(finger);
}

static void on_frame(struct wl_listener *listener, void *data) {
	wlr_seat_touch_notify_frame(parts.server->seat);
	wlr_seat_pointer_notify_frame(parts.server->seat);
}

static void listen(struct wl_signal *signal, struct wl_listener *listener, wl_notify_func_t notify) {
	listener->notify = notify;
	wl_signal_add(signal, listener);
}

void touch_start(struct server *server) {
	parts.server = server;
	wl_list_init(&parts.fingers);
	parts.rest = wl_event_loop_add_timer(server->loop, on_rest, NULL);
	listen(&server->cursor->events.touch_down, &parts.down, on_down);
	listen(&server->cursor->events.touch_motion, &parts.motion, on_motion);
	listen(&server->cursor->events.touch_up, &parts.up, on_up);
	listen(&server->cursor->events.touch_cancel, &parts.cancel, on_cancel);
	listen(&server->cursor->events.touch_frame, &parts.frame, on_frame);
}

void touch_finish(struct server *server) {
	struct finger *finger, *next;
	wl_list_for_each_safe(finger, next, &parts.fingers, link) {
		leave(finger);
	}
	wl_event_source_remove(parts.rest);
	wl_list_remove(&parts.down.link);
	wl_list_remove(&parts.motion.link);
	wl_list_remove(&parts.up.link);
	wl_list_remove(&parts.cancel.link);
	wl_list_remove(&parts.frame.link);
}
