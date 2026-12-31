#include "snap.h"

#include <wlr/types/wlr_output.h>
#include <wlr/types/wlr_output_layout.h>
#include <wlr/util/edges.h>

#include "desk.h"
#include "effects.h"
#include "frame.h"
#include "place.h"
#include "scene.h"
#include "screen.h"
#include "server.h"
#include "tile.h"
#include "window.h"
#include "windows.h"

enum {
	EDGE = 4, // this near to an edge of the screens the pointer means it
	CORNER = 80, // this near to a corner it means a quarter

	ACROSS = WLR_EDGE_LEFT | WLR_EDGE_RIGHT,
	ALONG = WLR_EDGE_TOP | WLR_EDGE_BOTTOM,
};
// The violet of the wings, a quarter of it. The scene takes colors that are multiplied with their opacity.
static const float color[4] = {0x85 / 255.0f / 4, 0x76 / 255.0f / 4, 0xea / 255.0f / 4, 0.25f};

// Where the window would go now.
static struct {
	struct wlr_scene_rect *rect; // NULL while it stays where it is
	struct wl_listener gone;
	struct wlr_output *output;
	uint32_t side; // 0 is the whole screen
} hint;

// To the half that is nearest on the next screen, if there is one.
static void go_on(struct window *window, uint32_t direction) {
	double x = window->box.x + window->box.width / 2.0, y = window->box.y + window->box.height / 2.0;
	const struct screen *screen = window->space != NULL ? window->space->screen : NULL;
	struct wlr_output *next = NULL;
	if (screen != NULL) {
		// Both count the edges in the same way.
		next = wlr_output_layout_adjacent_output(window->server->layout, (enum wlr_direction)direction, screen->output, x, y);
	}
	if (next != NULL) {
		windows_snap(window, ACROSS & ~direction, next);
	}
}

void snap_toward(struct window *window, uint32_t direction) {
	const uint32_t side = window->side, across = side & ACROSS, along = side & ALONG;
	if (window->fullscreen) {
		return;
	}
	if (window->tile.on) {
		if (window->maximized) {
			windows_maximize(window, direction == WLR_EDGE_TOP);
		} else {
			tiles_go_toward(window, direction);
		}
		return;
	}
	if ((direction & ACROSS) != 0) {
		if (window->maximized || across == 0) {
			windows_snap(window, direction, NULL);
		} else if (across != direction) {
			windows_snap(window, direction | along, NULL);
		} else if (along != 0) {
			windows_snap(window, direction, NULL);
		} else {
			go_on(window, direction);
		}
	} else if (window->maximized) {
		if (direction == WLR_EDGE_BOTTOM) {
			windows_maximize(window, false);
		}
	} else if (across != 0 && along != direction) {
		windows_snap(window, along == 0 ? across | direction : across, NULL);
	} else if (direction == WLR_EDGE_TOP) {
		windows_maximize(window, true);
	} else {
		desk_minimize(window, true);
	}
}

// The pointer

static void on_gone(struct wl_listener *listener, void *data) {
	wl_list_remove(&hint.gone.link);
	hint.rect = NULL;
}

void snap_hide(void) {
	if (hint.rect != NULL) {
		wlr_scene_node_destroy(&hint.rect->node);
	}
}

static bool is_end(const struct server *server, double x, double y) {
	return wlr_output_layout_output_at(server->layout, x, y) == NULL;
}

// Only where no other screen goes on, so that nothing is in the way to that one.
static bool find(struct server *server, double x, double y) {
	const struct screen *screen = screens_at(server, x, y);
	if (screen == NULL) {
		return false;
	}
	const struct wlr_box box = screens_box(server, screen);
	const double right = box.x + box.width - 1 - x, below = box.y + box.height - 1 - y;
	x -= box.x;
	y -= box.y;
	const bool at_left = x < EDGE && is_end(server, box.x - 1, box.y + y);
	const bool at_right = right < EDGE && is_end(server, box.x + box.width, box.y + y);
	const bool at_top = y < EDGE && is_end(server, box.x + x, box.y - 1);
	const bool at_bottom = below < EDGE && is_end(server, box.x + x, box.y + box.height);
	if (!at_left && !at_right && !at_top && !at_bottom) {
		return false;
	}
	uint32_t across = 0, along = 0;
	if (at_left || ((at_top || at_bottom) && x < CORNER)) {
		across = WLR_EDGE_LEFT;
	} else if (at_right || ((at_top || at_bottom) && right < CORNER)) {
		across = WLR_EDGE_RIGHT;
	}
	if (across != 0 && y < CORNER) {
		along = WLR_EDGE_TOP;
	} else if (across != 0 && below < CORNER) {
		along = WLR_EDGE_BOTTOM;
	}
	hint.output = screen->output;
	hint.side = across | along;
	// The middle of the lower edge means nothing: many go there to reach the bar.
	return hint.side != 0 || at_top;
}

void snap_show(struct window *window, double x, double y) {
	struct server *server = window->server;
	// Among those that arrange themselves it changes places with another one.
	const struct window *other = window->tile.on ? tiles_at(window, x, y) : NULL;
	if (window->tile.on ? other == NULL : !find(server, x, y)) {
		snap_hide();
		return;
	}
	if (hint.rect == NULL) {
		hint.rect = wlr_scene_rect_create(window->tree->node.parent, 0, 0, color);
		if (hint.rect == NULL) {
			return;
		}
		hint.gone.notify = on_gone;
		wl_signal_add(&hint.rect->node.events.destroy, &hint.gone);
		const int radius = WINDOW_RADIUS;
		effects_round_rect(hint.rect, (struct corners){radius, radius, radius, radius});
		wlr_scene_node_place_below(&hint.rect->node, &window->tree->node);
	}
	const struct wlr_box box =
		other != NULL ? other->tile.box : place_part(screens_of(server, hint.output)->free, hint.side);
	wlr_scene_rect_set_size(hint.rect, box.width, box.height);
	wlr_scene_node_set_position(&hint.rect->node, box.x, box.y);
}

bool snap_drop(struct window *window, double x, double y) {
	if (hint.rect == NULL) {
		return false;
	}
	snap_hide();
	if (window->tile.on) {
		struct window *other = tiles_at(window, x, y);
		if (other != NULL) {
			tiles_swap(window, other);
		}
		return other != NULL;
	}
	// The screen may have gone meanwhile.
	struct wlr_output *output = screens_of(window->server, hint.output) != NULL ? hint.output : NULL;
	if (hint.side != 0) {
		windows_snap(window, hint.side, output);
	} else {
		windows_maximize(window, true);
	}
	return true;
}
