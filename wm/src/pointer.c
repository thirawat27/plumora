#include "pointer.h"

#include <linux/input-event-codes.h>
#include <stdlib.h>
#include <time.h>
#include <wlr/types/wlr_cursor.h>
#include <wlr/types/wlr_cursor_shape_v1.h>
#include <wlr/types/wlr_data_device.h>
#include <wlr/types/wlr_input_device.h>
#include <wlr/types/wlr_keyboard.h>
#include <wlr/types/wlr_pointer.h>
#include <wlr/types/wlr_seat.h>
#include <wlr/types/wlr_subcompositor.h>
#include <wlr/util/edges.h>

#include "adjust.h"
#include "below.h"
#include "choice.h"
#include "cursor.h"
#include "desk.h"
#include "frame.h"
#include "grab.h"
#include "layer.h"
#include "scene.h"
#include "server.h"
#include "window.h"
#include "windows.h"

struct pointer {
	struct server *server;
	struct wlr_cursor *cursor;

	double origin_x, origin_y; // of the surface that has the pointer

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

// What is dragged hangs on the pointer.
static void carry(struct pointer *pointer) {
	wlr_scene_node_set_position(&pointer->server->depths[DEPTH_DRAG]->node, (int)pointer->cursor->x,
		(int)pointer->cursor->y);
}

static void pass(struct pointer *pointer, uint32_t time) {
	struct wlr_seat *seat = pointer->server->seat;
	const struct wlr_seat_pointer_state *state = &seat->pointer_state;
	// While a button is held, all belongs to the surface where it went down. Menus and what is dragged have ways of
	// their own.
	if (state->button_count > 0 && state->focused_surface != NULL && !wlr_seat_pointer_has_grab(seat)) {
		wlr_seat_pointer_notify_motion(seat, time, pointer->cursor->x - pointer->origin_x,
			pointer->cursor->y - pointer->origin_y);
		return;
	}
	struct below below = below_at(pointer->server, pointer->cursor->x, pointer->cursor->y);
	struct window *held = frame_held();
	if (below.surface == NULL || held != NULL) {
		struct window *window = held != NULL ? held : below_window(&below);
		cursor_show(pointer->server, frame_point(window, pointer->cursor->x, pointer->cursor->y));
		wlr_seat_pointer_notify_clear_focus(seat);
		return;
	}
	frame_point(NULL, 0, 0);
	pointer->origin_x = pointer->cursor->x - below.x;
	pointer->origin_y = pointer->cursor->y - below.y;
	wlr_seat_pointer_notify_enter(seat, below.surface, below.x, below.y);
	wlr_seat_pointer_notify_motion(seat, time, below.x, below.y);
}

static void moved(struct pointer *pointer, uint32_t time) {
	if (!grab_moved(pointer->cursor->x, pointer->cursor->y)) {
		carry(pointer);
		pass(pointer, time);
	}
}

void pointer_go(struct server *server, double x, double y) {
	struct timespec now;
	clock_gettime(CLOCK_MONOTONIC, &now);
	wlr_cursor_warp_closest(server->pointer->cursor, NULL, x, y);
	moved(server->pointer, (uint32_t)(now.tv_sec * 1000 + now.tv_nsec / 1000000));
}

static void on_motion(struct wl_listener *listener, void *data) {
	struct pointer *pointer = wl_container_of(listener, pointer, motion);
	const struct wlr_pointer_motion_event *event = data;
	wlr_cursor_move(pointer->cursor, &event->pointer->base, event->delta_x, event->delta_y);
	moved(pointer, event->time_msec);
}

static void on_motion_absolute(struct wl_listener *listener, void *data) {
	struct pointer *pointer = wl_container_of(listener, pointer, motion_absolute);
	const struct wlr_pointer_motion_absolute_event *event = data;
	wlr_cursor_warp_absolute(pointer->cursor, &event->pointer->base, event->x, event->y);
	moved(pointer, event->time_msec);
}

// The edges that are nearest to the pointer: with Super the window can be held anywhere.
static uint32_t nearest_edges(const struct pointer *pointer, const struct wlr_box *box) {
	uint32_t edges = pointer->cursor->x < box->x + box->width / 2.0 ? WLR_EDGE_LEFT : WLR_EDGE_RIGHT;
	return edges | (pointer->cursor->y < box->y + box->height / 2.0 ? WLR_EDGE_TOP : WLR_EDGE_BOTTOM);
}

// Whether the button is only for the window manager.
static bool pressed(struct pointer *pointer, uint32_t button, uint32_t time) {
	struct server *server = pointer->server;
	struct below below = below_at(pointer->server, pointer->cursor->x, pointer->cursor->y);
	struct window *window = below_window(&below);
	struct screen *screen = screens_at(server, pointer->cursor->x, pointer->cursor->y);
	server->screen = screen != NULL ? screen : server->screen;
	adjust_end();
	if (window != NULL || below.surface == NULL) {
		choice_cancel();
	}
	layers_clicked(server, window == NULL ? below.surface : NULL);
	if (window == NULL) {
		return false;
	}
	if (server->active != window) {
		desk_use(server, window);
	}
	struct wlr_keyboard *keyboard = wlr_seat_get_keyboard(server->seat);
	bool super = keyboard != NULL && wlr_keyboard_get_modifiers(keyboard) == WLR_MODIFIER_LOGO;
	if (super && button == BTN_LEFT) {
		grab_move(window);
	} else if (super && button == BTN_RIGHT) {
		grab_resize(window, nearest_edges(pointer, &window->box));
	} else if (below.surface == NULL) {
		struct window *tab = frame_tab_at(window, pointer->cursor->x, pointer->cursor->y);
		if (button == BTN_MIDDLE && tab != NULL) {
			tab->kind->close(tab);
		}
		if (button == BTN_RIGHT) {
			frame_ask_menu(window, pointer->cursor->x, pointer->cursor->y);
		}
		struct grip grip = button == BTN_LEFT ? frame_press(time) : (struct grip){0};
		if (grip.kind == GRIP_MOVE) {
			grab_move(window);
		} else if (grip.kind == GRIP_RESIZE) {
			grab_resize(window, grip.edges);
		} else if (grip.kind == GRIP_TAB && grip.window != NULL) {
			desk_use(server, grip.window);
			grab_tab(grip.window);
		}
	} else {
		return false;
	}
	return true;
}

static void on_button(struct wl_listener *listener, void *data) {
	struct pointer *pointer = wl_container_of(listener, pointer, button);
	const struct wlr_pointer_button_event *event = data;
	if (event->state == WL_POINTER_BUTTON_STATE_RELEASED && grab_is_on()) {
		grab_end(pointer->cursor->x, pointer->cursor->y);
		// The program has seen the button go down, so it has to see it go up.
		wlr_seat_pointer_notify_button(pointer->server->seat, event->time_msec, event->button, event->state);
		pass(pointer, event->time_msec);
		return;
	}
	if (event->state == WL_POINTER_BUTTON_STATE_RELEASED && frame_held() != NULL) {
		if (event->button == BTN_LEFT) {
			frame_release();
			pass(pointer, event->time_msec);
		}
		return;
	}
	if (event->state == WL_POINTER_BUTTON_STATE_PRESSED && pressed(pointer, event->button, event->time_msec)) {
		return;
	}
	wlr_seat_pointer_notify_button(pointer->server->seat, event->time_msec, event->button, event->state);
	if (event->state == WL_POINTER_BUTTON_STATE_RELEASED) {
		pass(pointer, event->time_msec);
	}
}

static void on_axis(struct wl_listener *listener, void *data) {
	struct pointer *pointer = wl_container_of(listener, pointer, axis);
	const struct wlr_pointer_axis_event *event = data;
	wlr_seat_pointer_notify_axis(pointer->server->seat, event->time_msec, event->orientation, event->delta,
		event->delta_discrete, event->source, event->relative_direction);
}

static void on_frame(struct wl_listener *listener, void *data) {
	struct pointer *pointer = wl_container_of(listener, pointer, frame);
	wlr_seat_pointer_notify_frame(pointer->server->seat);
}

static void on_request_cursor(struct wl_listener *listener, void *data) {
	struct pointer *pointer = wl_container_of(listener, pointer, request_cursor);
	const struct wlr_seat_pointer_request_set_cursor_event *event = data;
	if (!grab_is_on() && event->seat_client == pointer->server->seat->pointer_state.focused_client) {
		wlr_cursor_set_surface(pointer->cursor, event->surface, event->hotspot_x, event->hotspot_y);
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
	if (wlr_seat_validate_pointer_grab_serial(pointer->server->seat, event->origin, event->serial)) {
		wlr_seat_start_pointer_drag(pointer->server->seat, event->drag, event->serial);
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
		carry(pointer);
	}
}

static void on_let_go(struct wl_listener *listener, void *data) {
	struct pointer *pointer = wl_container_of(listener, pointer, let_go);
	pass(pointer, 0);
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

void pointer_add(struct server *server, struct wlr_input_device *device) {
	wlr_cursor_attach_input_device(server->pointer->cursor, device);
}
