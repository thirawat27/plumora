#include "window/frame.h"

#include <math.h>
#include <stdlib.h>
#include <wlr/util/edges.h>
#include <wlr/util/log.h>
#include <wlr/xcursor.h>

#include "base/server.h"
#include "draw/effects.h"
#include "draw/scene.h"
#include "programs/desktop.h"
#include "settings/settings.h"
#include "window/desk.h"
#include "window/tabs.h"
#include "window/title.h"
#include "window/window.h"
#include "window/windows.h"

enum {
	SHADOW_ACTIVE = 28,
	SHADOW_OTHER = 18,
	GRIP = 8, // this far outside a window it can still be held to resize it
	CORNER = 20, // this far from a corner both edges are held
	DOUBLE_CLICK = 400, // milliseconds
	DOUBLE_CLICK_ROOM = 4, // between both clicks
};
static const float shadow_active[4] = {0x1e / 255.0f, 0x1c / 255.0f, 0x3c / 255.0f, 0x60 / 255.0f};
static const float shadow_other[4] = {0x1e / 255.0f, 0x1c / 255.0f, 0x3c / 255.0f, 0x40 / 255.0f};

struct frame {
	struct window *window;
	struct wlr_scene_tree *inside;
	struct wlr_scene_tree *outside; // behind it
	struct wlr_scene_rect *grip; // cannot be seen, only held
	struct wlr_scene_node *shadow; // NULL without effects
	struct wlr_scene_node *line;
	struct title *title; // NULL while there is none

	struct wl_listener change;
	struct wl_listener placed;
	struct wl_listener hidden;
	struct wl_listener titles_change;
	struct wl_listener screen_free;
	struct wl_listener destroy;
};

// Where the pointer is on a frame.
struct spot {
	struct frame *frame; // or NULL
	uint32_t edges; // on the outside
	enum title_button button;
	int tab; // from 1 on, or 0
	double x, y; // on the screen
};

static struct {
	struct spot pointed;
	struct spot held; // of a button
	struct spot clicked; // the last title that was clicked, and when
	uint32_t clicked_at;
} hand;

struct rounding {
	struct wlr_box box;
	struct corners corners;
};

// Only the corners of the window are round, and not those of a video in its middle.
static void round_buffer(struct wlr_scene_buffer *buffer, int x, int y, void *data) {
	const struct rounding *rounding = data;
	const struct wlr_box *box = &rounding->box;
	int width = buffer->dst_width, height = buffer->dst_height;
	bool left = x <= box->x, right = x + width >= box->x + box->width;
	bool top = y <= box->y, bottom = y + height >= box->y + box->height;
	struct corners corners = {
		.top_left = top && left ? rounding->corners.top_left : 0,
		.top_right = top && right ? rounding->corners.top_right : 0,
		.bottom_right = bottom && right ? rounding->corners.bottom_right : 0,
		.bottom_left = bottom && left ? rounding->corners.bottom_left : 0,
	};
	effects_round(buffer, corners);
}

static void forget(struct frame *frame) {
	struct spot *all[] = {&hand.pointed, &hand.held, &hand.clicked};
	for (size_t at = 0; at < sizeof(all) / sizeof(all[0]); at++) {
		if (all[at]->frame == frame) {
			*all[at] = (struct spot){0};
		}
	}
}

static void update_title(struct frame *frame, bool wanted, int above, int below) {
	if (!wanted && frame->title != NULL) {
		forget(frame);
		title_destroy(frame->title);
		frame->title = NULL;
	} else if (wanted && frame->title == NULL) {
		frame->title = title_create(frame->window, frame->outside);
	}
	if (frame->title != NULL) {
		title_update(frame->title, above, below);
	}
}

static void update(struct frame *frame) {
	const struct window *window = frame->window;
	bool loose = window_is_titled(window) && !window->maximized && !window->fullscreen;
	const struct margins margins = window_margins(window);
	bool titled = window->shown && margins.top > 0;
	// While the window is fullscreen its title waits, so that it is there at once afterwards.
	bool keeps_title = window->shown && window_is_titled(window) && window->server->title_height > 0;
	const bool rolled = window_is_rolled(window);
	const int height = rolled ? 0 : window->box.height;
	struct wlr_box all = {-margins.left, -margins.top, window->box.width + margins.left + margins.right,
		height + margins.top + margins.bottom};

	// Inside of the line the corners are a little less round.
	const int whole = loose ? settings()->corners : 0;
	int radius = whole > margins.left ? whole - margins.left : 0;
	struct rounding rounding = {
		.box = {0, 0, window->box.width, window->box.height},
		.corners = {titled ? 0 : radius, titled ? 0 : radius, radius, radius},
	};
	// The walk begins at the place of the tree in its parent.
	wlr_scene_node_for_each_buffer(&frame->inside->node, round_buffer, &rounding);
	wlr_scene_node_set_enabled(&frame->inside->node, !rolled);
	update_title(frame, keeps_title, radius, rolled ? radius : 0);

	if (frame->shadow != NULL) {
		wlr_scene_node_set_enabled(frame->shadow, loose && settings()->shadows);
		effects_shadow_place(frame->shadow, all, whole, window->active ? SHADOW_ACTIVE : SHADOW_OTHER,
			window->active ? shadow_active : shadow_other);
	}
	if (frame->line != NULL) {
		wlr_scene_node_set_enabled(frame->line, titled && loose);
		if (titled && loose) {
			effects_line_place(frame->line, all, whole, titles_line());
		}
	}
	wlr_scene_node_set_enabled(&frame->grip->node, titled && loose);
	wlr_scene_node_set_position(&frame->grip->node, all.x - GRIP, all.y - GRIP);
	wlr_scene_rect_set_size(frame->grip, all.width + 2 * GRIP, all.height + 2 * GRIP);
}

// The pointer

static bool is_on_title(const struct window *window, double y) {
	return y >= window->box.y - window->server->title_height && y < window->box.y;
}

static uint32_t edges_at(const struct window *window, double x, double y) {
	const struct margins margins = window_margins(window);
	const struct wlr_box box = window_outside(window, window->box);
	if (margins.left == 0 || window_is_rolled(window) || wlr_box_contains_point(&(struct wlr_box){box.x + margins.left, box.y + margins.left,
			box.width - 2 * margins.left, box.height - 2 * margins.left}, x, y)) {
		return 0;
	}
	uint32_t edges = 0;
	if (x < box.x + CORNER) {
		edges |= WLR_EDGE_LEFT;
	} else if (x >= box.x + box.width - CORNER) {
		edges |= WLR_EDGE_RIGHT;
	}
	if (y < box.y + CORNER) {
		edges |= WLR_EDGE_TOP;
	} else if (y >= box.y + box.height - CORNER) {
		edges |= WLR_EDGE_BOTTOM;
	}
	// Some windows have only one size.
	const struct limits limits = window->kind->limits(window);
	if (limits.most_width > 0 && limits.least_width >= limits.most_width) {
		edges &= ~(uint32_t)(WLR_EDGE_LEFT | WLR_EDGE_RIGHT);
	}
	if (limits.most_height > 0 && limits.least_height >= limits.most_height) {
		edges &= ~(uint32_t)(WLR_EDGE_TOP | WLR_EDGE_BOTTOM);
	}
	return edges;
}

static void show_pointed(void) {
	const struct spot *spot = &hand.pointed;
	if (spot->frame != NULL && spot->frame->title != NULL) {
		// Another button does not react while one is held.
		bool counts = hand.held.frame == NULL ||
			(hand.held.frame == spot->frame && hand.held.button == spot->button);
		title_point(spot->frame->title, counts ? spot->button : TITLE_NONE, counts ? spot->tab : 0,
			counts && hand.held.frame != NULL);
	}
}

const char *frame_point(struct window *window, double x, double y) {
	struct frame *frame = window != NULL ? window->frame : NULL;
	if (hand.pointed.frame != NULL && hand.pointed.frame != frame && hand.pointed.frame->title != NULL) {
		title_point(hand.pointed.frame->title, TITLE_NONE, 0, false);
	}
	hand.pointed = (struct spot){.frame = frame, .x = x, .y = y};
	if (frame == NULL) {
		return "default";
	}
	hand.pointed.edges = edges_at(window, x, y);
	if (frame->title != NULL && hand.pointed.edges == 0 && is_on_title(window, y)) {
		hand.pointed.button = title_button_at(frame->title, x - window->box.x);
		hand.pointed.tab = title_tab_at(frame->title, x - window->box.x);
	}
	show_pointed();
	return hand.pointed.edges != 0 ? wlr_xcursor_get_resize_name(hand.pointed.edges) : "default";
}

struct grip frame_press(uint32_t time) {
	const struct spot spot = hand.pointed, last = hand.clicked;
	uint32_t since = time - hand.clicked_at;
	hand.clicked = (struct spot){0};
	if (spot.frame == NULL) {
		return (struct grip){0};
	}
	if (spot.edges != 0) {
		return (struct grip){.kind = GRIP_RESIZE, .edges = spot.edges};
	}
	if (spot.button != TITLE_NONE) {
		hand.held = spot;
		show_pointed();
		return (struct grip){0};
	}
	struct window *window = spot.frame->window;
	if (spot.tab != 0) {
		return (struct grip){.kind = GRIP_TAB, .window = tabs_window(window, spot.tab - 1)};
	}
	bool same_place = fabs(spot.x - last.x) <= DOUBLE_CLICK_ROOM && fabs(spot.y - last.y) <= DOUBLE_CLICK_ROOM;
	if (last.frame == spot.frame && same_place && since < DOUBLE_CLICK && window_is_rolled(window)) {
		desk_roll(window, false);
		return (struct grip){0};
	}
	if (last.frame == spot.frame && same_place && since < DOUBLE_CLICK) {
		windows_maximize(window, !window->maximized);
		return (struct grip){0};
	}
	hand.clicked = spot;
	hand.clicked_at = time;
	return (struct grip){.kind = GRIP_MOVE};
}

struct window *frame_tab_at(const struct window *window, double x, double y) {
	if (window->frame == NULL || window->frame->title == NULL || !is_on_title(window, y)) {
		return NULL;
	}
	const int tab = title_tab_at(window->frame->title, x - window->box.x);
	return tab != 0 ? tabs_window(window, tab - 1) : NULL;
}

void frame_ask_menu(struct window *window, double x, double y) {
	struct window *tab = frame_tab_at(window, x, y);
	if (tab != NULL && tab != window) {
		desk_use(window->server, tab);
		window = tab;
	}
	if (window->frame != NULL && window->frame->title != NULL && is_on_title(window, y)) {
		desktop_ask_menu(window, x, y);
	}
}

struct window *frame_held(void) {
	return hand.held.frame != NULL ? hand.held.frame->window : NULL;
}

void frame_release(void) {
	const struct spot held = hand.held;
	hand.held = (struct spot){0};
	show_pointed();
	if (held.frame == NULL || hand.pointed.frame != held.frame || hand.pointed.button != held.button) {
		return;
	}
	struct window *window = held.frame->window;
	if (held.button == TITLE_HIDE) {
		desk_minimize(window, true);
	} else if (held.button == TITLE_FILL) {
		windows_maximize(window, !window->maximized);
	} else {
		window->kind->close(window);
	}
}

// Following the window

static void on_change(struct wl_listener *listener, void *data) {
	struct frame *frame = wl_container_of(listener, frame, change);
	update(frame);
}

static void on_placed(struct wl_listener *listener, void *data) {
	struct frame *frame = wl_container_of(listener, frame, placed);
	update(frame);
}

static void on_hidden(struct wl_listener *listener, void *data) {
	struct frame *frame = wl_container_of(listener, frame, hidden);
	update(frame);
}

static void on_titles_change(struct wl_listener *listener, void *data) {
	struct frame *frame = wl_container_of(listener, frame, titles_change);
	update(frame);
}

static void on_screen_free(struct wl_listener *listener, void *data) {
	struct frame *frame = wl_container_of(listener, frame, screen_free);
	update(frame);
}

static void on_destroy(struct wl_listener *listener, void *data) {
	struct frame *frame = wl_container_of(listener, frame, destroy);
	forget(frame);
	if (frame->title != NULL) {
		title_destroy(frame->title);
	}
	wl_list_remove(&frame->change.link);
	wl_list_remove(&frame->placed.link);
	wl_list_remove(&frame->hidden.link);
	wl_list_remove(&frame->titles_change.link);
	wl_list_remove(&frame->screen_free.link);
	wl_list_remove(&frame->destroy.link);
	frame->window->frame = NULL;
	free(frame);
}

static void listen(struct wl_signal *signal, struct wl_listener *listener, wl_notify_func_t notify) {
	listener->notify = notify;
	wl_signal_add(signal, listener);
}

void frame_follow(struct window *window, struct wlr_scene_tree *inside) {
	const float none[4] = {0};
	struct frame *frame = calloc(1, sizeof(*frame));
	if (frame == NULL) {
		wlr_log_errno(WLR_ERROR, "Cannot keep the frame of a window");
		return;
	}
	window->frame = frame;
	frame->window = window;
	frame->inside = inside;
	frame->outside = wlr_scene_tree_create(window->tree);
	wlr_scene_node_lower_to_bottom(&frame->outside->node);
	frame->grip = wlr_scene_rect_create(frame->outside, 0, 0, none);
	frame->shadow = effects_shadow(frame->outside);
	frame->line = effects_line(frame->outside);
	listen(&window->events.change, &frame->change, on_change);
	listen(&window->events.placed, &frame->placed, on_placed);
	listen(&window->events.hidden, &frame->hidden, on_hidden);
	listen(&window->server->events.titles_change, &frame->titles_change, on_titles_change);
	listen(&window->server->events.screen_free, &frame->screen_free, on_screen_free);
	listen(&window->tree->node.events.destroy, &frame->destroy, on_destroy);
	update(frame);
}
