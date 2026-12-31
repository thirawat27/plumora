#include "input/press.h"

#include <linux/input-event-codes.h>
#include <wlr/types/wlr_cursor.h>
#include <wlr/types/wlr_keyboard.h>
#include <wlr/types/wlr_seat.h>
#include <wlr/util/edges.h>

#include "input/below.h"
#include "input/grab.h"
#include "programs/layer.h"
#include "window/adjust.h"
#include "window/choice.h"
#include "window/desk.h"
#include "window/frame.h"
#include "window/window.h"

// The edges that are nearest to the pointer: with Super the window can be held anywhere.
static uint32_t nearest_edges(const struct wlr_cursor *cursor, const struct wlr_box *box) {
	uint32_t edges = cursor->x < box->x + box->width / 2.0 ? WLR_EDGE_LEFT : WLR_EDGE_RIGHT;
	return edges | (cursor->y < box->y + box->height / 2.0 ? WLR_EDGE_TOP : WLR_EDGE_BOTTOM);
}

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

bool press(struct server *server, uint32_t button, uint32_t time) {
	const struct below below = below_at(server, server->cursor->x, server->cursor->y);
	struct window *window = below_window(&below);
	press_use(server, &below);
	if (window == NULL) {
		return false;
	}
	struct wlr_keyboard *keyboard = wlr_seat_get_keyboard(server->seat);
	const bool super = keyboard != NULL && wlr_keyboard_get_modifiers(keyboard) == WLR_MODIFIER_LOGO;
	if (super && button == BTN_LEFT) {
		grab_move(window);
	} else if (super && button == BTN_RIGHT) {
		grab_resize(window, nearest_edges(server->cursor, &window->box));
	} else if (below.surface == NULL) {
		press_frame(window, button, time);
	} else {
		return false;
	}
	return true;
}
