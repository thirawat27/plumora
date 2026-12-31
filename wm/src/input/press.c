#include "input/press.h"

#include <linux/input-event-codes.h>
#include <math.h>
#include <wlr/types/wlr_cursor.h>
#include <wlr/types/wlr_keyboard.h>
#include <wlr/types/wlr_pointer.h>
#include <wlr/types/wlr_seat.h>

#include "input/below.h"
#include "input/grab.h"
#include "programs/layer.h"
#include "settings/trigger.h"
#include "window/adjust.h"
#include "window/choice.h"
#include "window/desk.h"
#include "window/frame.h"
#include "window/window.h"

enum {
	TURN = 120, // that a wheel says for each of its steps
	FINGERS = 30, // points that two fingers move for the same
	STEPS = 10, // at once at most, whatever a device says
};

static double scrolled[2]; // the part of a step that is left, for each direction

void press_use(struct server *server, const struct below *below) {
	struct window *window = below_window(below);
	struct screen *screen = screens_at(server, server->cursor->x, server->cursor->y);
	server->screen = screen != NULL ? screen : server->screen;
	adjust_end();
	if (window != NULL || below->surface == NULL) {
		choice_cancel();
	}
	layers_clicked(server, window == NULL ? below->surface : NULL);
	if (window != NULL && server->active != window) {
		desk_use(server, window);
	}
}

static void press_frame(struct window *window, uint32_t button, uint32_t time) {
	const double x = window->server->cursor->x, y = window->server->cursor->y;
	struct window *tab = frame_tab_at(window, x, y);
	if (button == BTN_MIDDLE && tab != NULL) {
		tab->kind->close(tab);
	}
	if (button == BTN_RIGHT) {
		frame_ask_menu(window, x, y);
	}
	struct grip grip = button == BTN_LEFT ? frame_press(time) : (struct grip){0};
	if (grip.kind == GRIP_MOVE) {
		grab_move(window);
	} else if (grip.kind == GRIP_RESIZE) {
		grab_resize(window, grip.edges);
	} else if (grip.kind == GRIP_TAB && grip.window != NULL) {
		desk_use(window->server, grip.window);
		grab_tab(grip.window);
	}
}

static uint32_t held_keys(const struct server *server) {
	struct wlr_keyboard *keyboard = wlr_seat_get_keyboard(server->seat);
	const uint32_t all = WLR_MODIFIER_SHIFT | WLR_MODIFIER_CTRL | WLR_MODIFIER_ALT | WLR_MODIFIER_LOGO;
	return keyboard != NULL ? wlr_keyboard_get_modifiers(keyboard) & all : 0;
}

// Most mice call the buttons at their side by other names than what they are for.
static int name_of(uint32_t button) {
	switch (button) {
	case BTN_LEFT:
		return MOUSE_LEFT;
	case BTN_MIDDLE:
		return MOUSE_MIDDLE;
	case BTN_RIGHT:
		return MOUSE_RIGHT;
	case BTN_SIDE:
	case BTN_BACK:
		return MOUSE_BACK;
	case BTN_EXTRA:
	case BTN_FORWARD:
		return MOUSE_FORWARD;
	default:
		return -1;
	}
}

// A layer that keeps the keyboard for itself also keeps this, as it does with the keys, and so does a window that has been
// given all of them.
static bool is_free(const struct server *server) {
	return server->holder == NULL && !server->locked && !grab_is_on() &&
		(server->active == NULL || !server->active->takes_keys);
}

bool press(struct server *server, uint32_t button, uint32_t time) {
	const struct below below = below_at(server, server->cursor->x, server->cursor->y);
	struct window *window = below_window(&below);
	press_use(server, &below);
	const struct trigger trigger = {TRIGGER_MOUSE, .which = name_of(button), .modifiers = held_keys(server)};
	if (is_free(server) && trigger_hold(server, trigger, window)) {
		return true;
	}
	if (window == NULL || below.surface != NULL) {
		return false;
	}
	press_frame(window, button, time);
	return true;
}

bool press_scroll(struct server *server, const struct wlr_pointer_axis_event *event) {
	const bool across = event->orientation == WL_POINTER_AXIS_HORIZONTAL_SCROLL;
	const double steps = event->delta_discrete != 0 ? (double)event->delta_discrete / TURN : event->delta / FINGERS;
	const struct trigger trigger = {TRIGGER_MOUSE, .modifiers = held_keys(server),
		.which = across ? (steps < 0 ? MOUSE_TO_LEFT : MOUSE_TO_RIGHT) : (steps < 0 ? MOUSE_UP : MOUSE_DOWN)};
	double *left = &scrolled[across ? 1 : 0];
	if (steps == 0 || !is_free(server) || !trigger_is_set(trigger)) {
		*left = 0;
		return false;
	}
	// The other way it begins anew.
	*left = fmax(-STEPS, fmin(STEPS, (*left < 0) == (steps < 0) ? *left + steps : steps));
	for (; fabs(*left) >= 1; *left -= copysign(1, *left)) {
		trigger_do(server, trigger);
	}
	return true;
}
