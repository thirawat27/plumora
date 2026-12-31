#include "input/point.h"

#include <stdbool.h>
#include <time.h>
#include <wlr/types/wlr_cursor.h>
#include <wlr/types/wlr_seat.h>

#include "base/server.h"
#include "draw/scene.h"
#include "input/below.h"
#include "input/cursor.h"
#include "input/follow.h"
#include "input/grab.h"
#include "window/frame.h"

static double origin_x, origin_y; // of the surface that has the pointer

void point_carry(struct server *server) {
	wlr_scene_node_set_position(&server->depths[DEPTH_DRAG]->node, (int)server->cursor->x, (int)server->cursor->y);
}

static void pass(struct server *server, uint32_t time, bool by_hand) {
	struct wlr_seat *seat = server->seat;
	const struct wlr_seat_pointer_state *state = &seat->pointer_state;
	// While a button is held, all belongs to the surface where it went down. Menus and what is dragged have ways of
	// their own.
	if (state->button_count > 0 && state->focused_surface != NULL && !wlr_seat_pointer_has_grab(seat)) {
		wlr_seat_pointer_notify_motion(seat, time, server->cursor->x - origin_x, server->cursor->y - origin_y);
		return;
	}
	struct below below = below_at(server, server->cursor->x, server->cursor->y);
	struct window *held = frame_held();
	if (by_hand && held == NULL && !wlr_seat_pointer_has_grab(seat)) {
		follow_pointer(server, below_window(&below));
	}
	if (below.surface == NULL || held != NULL) {
		struct window *window = held != NULL ? held : below_window(&below);
		cursor_show(server, frame_point(window, server->cursor->x, server->cursor->y));
		wlr_seat_pointer_notify_clear_focus(seat);
		return;
	}
	frame_point(NULL, 0, 0);
	origin_x = server->cursor->x - below.x;
	origin_y = server->cursor->y - below.y;
	wlr_seat_pointer_notify_enter(seat, below.surface, below.x, below.y);
	wlr_seat_pointer_notify_motion(seat, time, below.x, below.y);
}

void point_pass(struct server *server, uint32_t time) {
	pass(server, time, false);
}

void point_moved(struct server *server, uint32_t time) {
	if (!grab_moved(server->cursor->x, server->cursor->y)) {
		point_carry(server);
		pass(server, time, true);
	}
}

void point_put(struct server *server, double x, double y, uint32_t time) {
	wlr_cursor_warp_closest(server->cursor, NULL, x, y);
	point_moved(server, time);
}

void point_go(struct server *server, double x, double y) {
	struct timespec now;
	clock_gettime(CLOCK_MONOTONIC, &now);
	point_put(server, x, y, (uint32_t)(now.tv_sec * 1000 + now.tv_nsec / 1000000));
}
