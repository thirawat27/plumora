#include "input/wheel.h"

#include <wlr/types/wlr_pointer.h>
#include <wlr/types/wlr_seat.h>

#include "base/server.h"
#include "settings/settings.h"

static bool is_on;

bool wheel_is_on(void) {
	return is_on;
}

void wheel_set(bool on) {
	is_on = on;
}

static void turn(struct server *server, uint32_t time, enum wl_pointer_axis axis, double way) {
	if (way != 0) {
		wlr_seat_pointer_notify_axis(server->seat, time, axis, way * settings()->mouse_scroll / 100, 0,
			WL_POINTER_AXIS_SOURCE_CONTINUOUS, WL_POINTER_AXIS_RELATIVE_DIRECTION_IDENTICAL);
	}
}

bool wheel_turn(struct server *server, const struct wlr_pointer_motion_event *event) {
	if (is_on) {
		turn(server, event->time_msec, WL_POINTER_AXIS_VERTICAL_SCROLL, event->delta_y);
		turn(server, event->time_msec, WL_POINTER_AXIS_HORIZONTAL_SCROLL, event->delta_x);
	}
	return is_on;
}
