#include "pointer.h"

#include <linux/input-event-codes.h>
#include <stdlib.h>
#include <time.h>
#include <wlr/types/wlr_cursor.h>
#include <wlr/types/wlr_cursor_shape_v1.h>
#include <wlr/types/wlr_data_device.h>
#include <wlr/types/wlr_input_device.h>
#include <wlr/types/wlr_keyboard.h>
#include <wlr/types/wlr_output_layout.h>
#include <wlr/types/wlr_pointer.h>
#include <wlr/types/wlr_seat.h>
#include <wlr/types/wlr_subcompositor.h>
#include <wlr/types/wlr_xcursor_manager.h>
#include <wlr/util/edges.h>
#include <wlr/util/log.h>

#include "adjust.h"
#include "choice.h"
#include "desk.h"
#include "frame.h"
#include "layer.h"
#include "rearrange.h"
#include "scene.h"
#include "server.h"
#include "snap.h"
#include "tabs.h"
#include "window.h"
#include "windows.h"

enum work {
	WORK_NONE,
	WORK_MOVE,
	WORK_RESIZE,
	WORK_TAB,
};

struct pointer {
	struct server *server;
	struct wlr_cursor *cursor;
	struct wlr_xcursor_manager *shapes;

	enum work work;
	struct window *window; // that is moved or resized
	double from_x, from_y; // where the pointer was then
	struct wlr_box from; // where the window was then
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
};

// The surface at the pointer, with the place in it, and what it belongs to. Each may be NULL.
struct below {
	struct wlr_surface *surface;
	double x, y;
	enum owner *owner;
};

static struct below look(struct pointer *pointer) {
	struct below below = {0};
	struct wlr_scene_node *node = NULL;
	// What is dragged lies in front of everything, but what counts is where it would fall.
	for (int depth = DEPTH_DRAG - 1; depth >= 0 && node == NULL; depth--) {
		node = wlr_scene_node_at(&pointer->server->depths[depth]->node, pointer->cursor->x, pointer->cursor->y,
			&below.x, &below.y);
	}
	if (node == NULL) {
		return below;
	}
	if (node->type == WLR_SCENE_NODE_BUFFER) {
		struct wlr_scene_surface *surface = wlr_scene_surface_try_from_buffer(wlr_scene_buffer_from_node(node));
		below.surface = surface != NULL ? surface->surface : NULL;
	}
	while (node != NULL && node->data == NULL) {
		node = node->parent != NULL ? &node->parent->node : NULL;
	}
	below.owner = node != NULL ? node->data : NULL;
	return below;
}

static struct window *window_of(const struct below *below) {
	struct window *window = NULL;
	if (below->owner != NULL && *below->owner == OWNER_WINDOW) {
		window = wl_container_of(below->owner, window, owner);
	}
	return window;
}

static void show_shape(struct pointer *pointer, const char *name) {
	wlr_cursor_set_xcursor(pointer->cursor, pointer->shapes, name);
}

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
	struct below below = look(pointer);
	struct window *held = frame_held();
	if (below.surface == NULL || held != NULL) {
		struct window *window = held != NULL ? held : window_of(&below);
		show_shape(pointer, frame_point(window, pointer->cursor->x, pointer->cursor->y));
		wlr_seat_pointer_notify_clear_focus(seat);
		return;
	}
	frame_point(NULL, 0, 0);
	pointer->origin_x = pointer->cursor->x - below.x;
	pointer->origin_y = pointer->cursor->y - below.y;
	wlr_seat_pointer_notify_enter(seat, below.surface, below.x, below.y);
	wlr_seat_pointer_notify_motion(seat, time, below.x, below.y);
}

static void work_on(struct pointer *pointer) {
	struct window *window = pointer->window;
	int across = (int)(pointer->cursor->x - pointer->from_x);
	int down = (int)(pointer->cursor->y - pointer->from_y);
	struct wlr_box box = pointer->from;
	if (pointer->work == WORK_MOVE) {
		if (window->maximized || window->side != 0) {
			// It is taken off with the pointer still at the same part of its upper edge.
			if (abs(across) + abs(down) < 16) {
				return;
			}
			double part = (pointer->from_x - box.x) / box.width;
			pointer->from = window->before;
			pointer->from.x = (int)(pointer->from_x - part * window->before.width);
			pointer->from.y = box.y;
			// A smaller window would end above the pointer.
			const double depth = pointer->from_y - box.y;
			if (depth >= window->before.height) {
				pointer->from.y = (int)(pointer->from_y - depth * window->before.height / box.height);
			}
			window->before = pointer->from;
			windows_snap(window, 0, NULL);
			return;
		}
		window_move(window, box.x + across, box.y + down);
		if (abs(across) + abs(down) >= 16) {
			snap_show(window, pointer->cursor->x, pointer->cursor->y);
		} else {
			snap_hide();
		}
		return;
	}
	if ((window->edges & WLR_EDGE_LEFT) != 0) {
		box.x += across;
		box.width -= across;
	} else if ((window->edges & WLR_EDGE_RIGHT) != 0) {
		box.width += across;
	}
	if ((window->edges & WLR_EDGE_TOP) != 0) {
		box.y += down;
		box.height -= down;
	} else if ((window->edges & WLR_EDGE_BOTTOM) != 0) {
		box.height += down;
	}
	window_place(window, window_within_limits(window, box, window->edges));
}

// A tab changes places with others along its title, and leaves them once it is far enough away.
static void pull_tab(struct pointer *pointer) {
	const double far = 24;
	struct window *window = pointer->window;
	const double x = pointer->cursor->x, y = pointer->cursor->y;
	const struct wlr_box box = window_outside(window, window->box);
	if (y > box.y - far && y < window->box.y + far && x > box.x - far && x < box.x + box.width + far) {
		const struct window *other = frame_tab_at(window, x, y);
		if (other != NULL && other != window) {
			tabs_put(window, tabs_number(other));
		}
		return;
	}
	tabs_leave(window);
	pointer->work = WORK_MOVE;
	pointer->from = window->box;
	window->carried = true;
	work_on(pointer);
}

static void moved(struct pointer *pointer, uint32_t time) {
	if (pointer->work == WORK_NONE) {
		carry(pointer);
		pass(pointer, time);
	} else if (pointer->work == WORK_TAB) {
		pull_tab(pointer);
	} else {
		work_on(pointer);
	}
}

static void stop_work(struct pointer *pointer) {
	struct window *window = pointer->window;
	pointer->window = NULL;
	if (pointer->work == WORK_RESIZE) {
		window->resized = false;
		// The last size is on its way, or still has to be sent.
		window_place(window, window->wanted);
		window_tell(window);
		rearrange_resized(window);
	} else if (pointer->work == WORK_MOVE) {
		window->carried = false;
		if (!snap_drop(window, pointer->cursor->x, pointer->cursor->y)) {
			windows_settle(window);
		}
		rearrange_let_go(window);
	}
	pointer->work = WORK_NONE;
}

static void start_work(struct window *window, enum work work, const char *shape) {
	struct pointer *pointer = window->server->pointer;
	if (pointer->work != WORK_NONE || window->fullscreen || !window->shown) {
		return;
	}
	pointer->work = work;
	window->carried = work == WORK_MOVE;
	pointer->window = window;
	pointer->from = window->box;
	pointer->from_x = pointer->cursor->x;
	pointer->from_y = pointer->cursor->y;
	wlr_seat_pointer_notify_clear_focus(pointer->server->seat);
	show_shape(pointer, shape);
}

void pointer_place(struct server *server, double *x, double *y) {
	*x = server->pointer->cursor->x;
	*y = server->pointer->cursor->y;
}

void pointer_go(struct server *server, double x, double y) {
	struct timespec now;
	clock_gettime(CLOCK_MONOTONIC, &now);
	wlr_cursor_warp_closest(server->pointer->cursor, NULL, x, y);
	moved(server->pointer, (uint32_t)(now.tv_sec * 1000 + now.tv_nsec / 1000000));
}

void pointer_move_window(struct window *window) {
	start_work(window, WORK_MOVE, "grabbing");
}

void pointer_resize_window(struct window *window, uint32_t edges) {
	if (edges == 0 || window->maximized || window_is_rolled(window)) {
		return;
	}
	start_work(window, WORK_RESIZE, wlr_xcursor_get_resize_name(edges));
	if (window->server->pointer->window == window) {
		window->side = 0;
		window->edges = edges;
		window->resized = true;
		window->wanted = window->box;
		window_tell(window);
	}
}

void pointer_let_go(struct window *window) {
	struct pointer *pointer = window->server->pointer;
	if (pointer->window == window) {
		snap_hide();
		window->carried = false;
		window->resized = false;
		rearrange_let_go(window);
		pointer->window = NULL;
		pointer->work = WORK_NONE;
		pass(pointer, 0);
	}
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
	struct below below = look(pointer);
	struct window *window = window_of(&below);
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
		pointer_move_window(window);
	} else if (super && button == BTN_RIGHT) {
		pointer_resize_window(window, nearest_edges(pointer, &window->box));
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
			pointer_move_window(window);
		} else if (grip.kind == GRIP_RESIZE) {
			pointer_resize_window(window, grip.edges);
		} else if (grip.kind == GRIP_TAB && grip.window != NULL) {
			desk_use(server, grip.window);
			start_work(grip.window, WORK_TAB, "default");
		}
	} else {
		return false;
	}
	return true;
}

static void on_button(struct wl_listener *listener, void *data) {
	struct pointer *pointer = wl_container_of(listener, pointer, button);
	const struct wlr_pointer_button_event *event = data;
	if (event->state == WL_POINTER_BUTTON_STATE_RELEASED && pointer->work != WORK_NONE) {
		stop_work(pointer);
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
	if (pointer->work == WORK_NONE && event->seat_client == pointer->server->seat->pointer_state.focused_client) {
		wlr_cursor_set_surface(pointer->cursor, event->surface, event->hotspot_x, event->hotspot_y);
	}
}

static void on_request_shape(struct wl_listener *listener, void *data) {
	struct pointer *pointer = wl_container_of(listener, pointer, request_shape);
	const struct wlr_cursor_shape_manager_v1_request_set_shape_event *event = data;
	if (pointer->work == WORK_NONE && event->device_type == WLR_CURSOR_SHAPE_MANAGER_V1_DEVICE_TYPE_POINTER &&
			event->seat_client == pointer->server->seat->pointer_state.focused_client) {
		show_shape(pointer, wlr_cursor_shape_v1_name(event->shape));
	}
}

static void on_focus_change(struct wl_listener *listener, void *data) {
	struct pointer *pointer = wl_container_of(listener, pointer, focus_change);
	const struct wlr_seat_pointer_focus_change_event *event = data;
	if (event->new_surface == NULL && pointer->work == WORK_NONE) {
		show_shape(pointer, "default");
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
	pointer->cursor = wlr_cursor_create();
	wlr_cursor_attach_output_layout(pointer->cursor, server->layout);
	pointer->shapes = wlr_xcursor_manager_create(getenv("XCURSOR_THEME"), 24);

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
	wlr_xcursor_manager_destroy(pointer->shapes);
	wlr_cursor_destroy(pointer->cursor);
	free(pointer);
	server->pointer = NULL;
}

void pointer_add(struct server *server, struct wlr_input_device *device) {
	wlr_cursor_attach_input_device(server->pointer->cursor, device);
}

struct wlr_xcursor_image *pointer_default_image(struct server *server) {
	struct wlr_xcursor_manager *shapes = server->pointer->shapes;
	struct wlr_xcursor *shape =
		wlr_xcursor_manager_load(shapes, 1) ? wlr_xcursor_manager_get_xcursor(shapes, "default", 1) : NULL;
	return shape != NULL ? shape->images[0] : NULL;
}
