#include "input/pointer.h"

#include <linux/input-event-codes.h>
#include <math.h>
#include <stdlib.h>
#include <wlr/types/wlr_cursor.h>
#include <wlr/types/wlr_cursor_shape_v1.h>
#include <wlr/types/wlr_data_device.h>
#include <wlr/types/wlr_input_device.h>
#include <wlr/types/wlr_pointer.h>
#include <wlr/types/wlr_seat.h>
#include <wlr/types/wlr_subcompositor.h>

#include "base/server.h"
#include "base/tap.h"
#include "draw/scene.h"
#include "input/corner.h"
#include "input/cursor.h"
#include "input/grab.h"
#include "input/point.h"
#include "input/press.h"
#include "input/wheel.h"
#include "settings/settings.h"
#include "window/frame.h"

struct pointer {
	struct server *server;
	struct wlr_cursor *cursor;

	struct wl_listener motion;
	struct wl_listener motion_absolute;
	struct wl_listener button;
	struct wl_listener axis;
	struct wl_listener frame;
	struct wl_listener request_cursor;
	struct wl_listener request_shape;
	struct wl_listener focus_change;
	struct wl_listener request_start_drag;
	struct wl_listener start_drag;
	struct wl_listener let_go;
};

static void on_motion(struct wl_listener *listener, void *data) {
	struct pointer *pointer = wl_container_of(listener, pointer, motion);
	const struct wlr_pointer_motion_event *event = data;
	cursor_reveal(pointer->server);
	if (wheel_turn(pointer->server, event)) {
		return;
	}
	wlr_cursor_move(pointer->cursor, &event->pointer->base, event->delta_x, event->delta_y);
	point_moved(pointer->server, event->time_msec);
	corners_pointer();
}

static void on_motion_absolute(struct wl_listener *listener, void *data) {
	struct pointer *pointer = wl_container_of(listener, pointer, motion_absolute);
	const struct wlr_pointer_motion_absolute_event *event = data;
	cursor_reveal(pointer->server);
	wlr_cursor_warp_absolute(pointer->cursor, &event->pointer->base, event->x, event->y);
	point_moved(pointer->server, event->time_msec);
	corners_pointer();
}

void pointer_button(struct server *server, uint32_t button, bool down, uint32_t time) {
	struct pointer *pointer = server->pointer;
	const enum wl_pointer_button_state state = down ? WL_POINTER_BUTTON_STATE_PRESSED : WL_POINTER_BUTTON_STATE_RELEASED;
	if (!down && grab_is_on()) {
		grab_end(pointer->cursor->x, pointer->cursor->y);
		// The program has seen the button go down, so it has to see it go up.
		wlr_seat_pointer_notify_button(server->seat, time, button, state);
		point_pass(server, time);
		return;
	}
	if (!down && frame_held() != NULL) {
		if (button == BTN_LEFT) {
			frame_release();
			point_pass(server, time);
		}
		return;
	}
	if (down && press(server, button, time)) {
		return;
	}
	wlr_seat_pointer_notify_button(server->seat, time, button, state);
	if (!down) {
		point_pass(server, time);
	}
}

static void on_button(struct wl_listener *listener, void *data) {
	struct pointer *pointer = wl_container_of(listener, pointer, button);
	const struct wlr_pointer_button_event *event = data;
	cursor_reveal(pointer->server);
	tap_spoil();
	corners_button();
	pointer_button(pointer->server, event->button, event->state == WL_POINTER_BUTTON_STATE_PRESSED, event->time_msec);
}

static void on_axis(struct wl_listener *listener, void *data) {
	struct pointer *pointer = wl_container_of(listener, pointer, axis);
	const struct wlr_pointer_axis_event *event = data;
	tap_spoil();
	if (press_scroll(pointer->server, event)) {
		return;
	}
	const bool by_fingers = event->source == WL_POINTER_AXIS_SOURCE_FINGER;
	const double times = (by_fingers ? settings()->touchpad_scroll : settings()->mouse_scroll) / 100.0;
	wlr_seat_pointer_notify_axis(pointer->server->seat, event->time_msec, event->orientation, event->delta * times,
		(int32_t)lround(event->delta_discrete * times), event->source, event->relative_direction);
}

static void on_frame(struct wl_listener *listener, void *data) {
	struct pointer *pointer = wl_container_of(listener, pointer, frame);
	wlr_seat_pointer_notify_frame(pointer->server->seat);
}

static void on_request_cursor(struct wl_listener *listener, void *data) {
	struct pointer *pointer = wl_container_of(listener, pointer, request_cursor);
	const struct wlr_seat_pointer_request_set_cursor_event *event = data;
	if (!grab_is_on() && event->seat_client == pointer->server->seat->pointer_state.focused_client) {
		cursor_show_surface(pointer->server, event->surface, event->hotspot_x, event->hotspot_y);
	}
}

static void on_request_shape(struct wl_listener *listener, void *data) {
	struct pointer *pointer = wl_container_of(listener, pointer, request_shape);
	const struct wlr_cursor_shape_manager_v1_request_set_shape_event *event = data;
	if (!grab_is_on() && event->device_type == WLR_CURSOR_SHAPE_MANAGER_V1_DEVICE_TYPE_POINTER &&
			event->seat_client == pointer->server->seat->pointer_state.focused_client) {
		cursor_show(pointer->server, wlr_cursor_shape_v1_name(event->shape));
	}
}

static void on_focus_change(struct wl_listener *listener, void *data) {
	struct pointer *pointer = wl_container_of(listener, pointer, focus_change);
	const struct wlr_seat_pointer_focus_change_event *event = data;
	if (event->new_surface == NULL && !grab_is_on()) {
		cursor_show(pointer->server, "default");
	}
}

static void on_request_start_drag(struct wl_listener *listener, void *data) {
	struct pointer *pointer = wl_container_of(listener, pointer, request_start_drag);
	const struct wlr_seat_request_start_drag_event *event = data;
	struct wlr_touch_point *finger;
	if (wlr_seat_validate_pointer_grab_serial(pointer->server->seat, event->origin, event->serial)) {
		wlr_seat_start_pointer_drag(pointer->server->seat, event->drag, event->serial);
	} else if (wlr_seat_validate_touch_grab_serial(pointer->server->seat, event->origin, event->serial, &finger)) {
		wlr_seat_start_touch_drag(pointer->server->seat, event->drag, event->serial, finger);
	} else {
		wlr_data_source_destroy(event->drag->source);
	}
}

static void on_start_drag(struct wl_listener *listener, void *data) {
	struct pointer *pointer = wl_container_of(listener, pointer, start_drag);
	const struct wlr_drag *drag = data;
	if (drag->icon != NULL) {
		// It is gone together with the icon.
		wlr_scene_drag_icon_create(pointer->server->depths[DEPTH_DRAG], drag->icon);
		point_carry(pointer->server);
	}
}

static void on_let_go(struct wl_listener *listener, void *data) {
	struct pointer *pointer = wl_container_of(listener, pointer, let_go);
	point_pass(pointer->server, 0);
}

static void listen(struct wl_signal *signal, struct wl_listener *listener, wl_notify_func_t notify) {
	listener->notify = notify;
	wl_signal_add(signal, listener);
}

void pointer_start(struct server *server) {
	struct pointer *pointer = calloc(1, sizeof(*pointer));
	if (pointer == NULL) {
		abort(); // At the start, when nothing is lost.
	}
	server->pointer = pointer;
	pointer->server = server;
	pointer->cursor = server->cursor;

	struct wlr_cursor_shape_manager_v1 *shapes = wlr_cursor_shape_manager_v1_create(server->display, 1);
	listen(&shapes->events.request_set_shape, &pointer->request_shape, on_request_shape);
	listen(&pointer->cursor->events.motion, &pointer->motion, on_motion);
	listen(&pointer->cursor->events.motion_absolute, &pointer->motion_absolute, on_motion_absolute);
	listen(&pointer->cursor->events.button, &pointer->button, on_button);
	listen(&pointer->cursor->events.axis, &pointer->axis, on_axis);
	listen(&pointer->cursor->events.frame, &pointer->frame, on_frame);
	listen(&server->seat->events.request_set_cursor, &pointer->request_cursor, on_request_cursor);
	listen(&server->seat->pointer_state.events.focus_change, &pointer->focus_change, on_focus_change);
	listen(&server->seat->events.request_start_drag, &pointer->request_start_drag, on_request_start_drag);
	listen(&server->seat->events.start_drag, &pointer->start_drag, on_start_drag);
	listen(&server->events.let_go, &pointer->let_go, on_let_go);
}

void pointer_finish(struct server *server) {
	struct pointer *pointer = server->pointer;
	wl_list_remove(&pointer->motion.link);
	wl_list_remove(&pointer->motion_absolute.link);
	wl_list_remove(&pointer->button.link);
	wl_list_remove(&pointer->axis.link);
	wl_list_remove(&pointer->frame.link);
	wl_list_remove(&pointer->request_cursor.link);
	wl_list_remove(&pointer->request_shape.link);
	wl_list_remove(&pointer->focus_change.link);
	wl_list_remove(&pointer->request_start_drag.link);
	wl_list_remove(&pointer->start_drag.link);
	wl_list_remove(&pointer->let_go.link);
	free(pointer);
	server->pointer = NULL;
}
