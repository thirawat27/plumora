#include "window/strip.h"

#include <math.h>
#include <string.h>
#include <wlr/types/wlr_buffer.h>

#include "draw/scene.h"

enum {
	LEFT,
	NAME,
	RIGHT,
};

void strip_create(struct strip *strip, struct wlr_scene_tree *tree) {
	for (int piece = 0; piece < STRIP_PIECES; piece++) {
		strip->pieces[piece] = wlr_scene_buffer_create(tree, NULL);
		wlr_scene_node_set_enabled(&strip->pieces[piece]->node, false);
	}
}

void strip_clear(struct strip *strip) {
	for (int piece = 0; piece < STRIP_PIECES; piece++) {
		strip->widths[piece] = 0;
		wlr_scene_buffer_set_buffer(strip->pieces[piece], NULL);
		wlr_scene_node_set_enabled(&strip->pieces[piece]->node, false);
	}
	memset(strip->buttons, 0, sizeof(strip->buttons));
	memset(strip->tabs, 0, sizeof(strip->tabs));
}

static int total(const struct strip *strip) {
	return strip->widths[LEFT] + strip->widths[NAME] + strip->widths[RIGHT];
}

static void put_piece(struct strip *strip, int piece, int x, int width, int whole) {
	struct wlr_scene_buffer *buffer = strip->pieces[piece];
	wlr_scene_node_set_enabled(&buffer->node, width > 0 && whole >= x + width && x >= 0);
	if (width <= 0) {
		return;
	}
	int begin = 0;
	for (int before = 0; before < piece; before++) {
		begin += strip->widths[before];
	}
	// No rounding may lead beyond its end.
	struct wlr_fbox part = {.x = begin * strip->scale};
	part.width = fmin(width * strip->scale, strip->pixels[0] - part.x);
	part.height = fmin(strip->height * strip->scale, strip->pixels[1]);
	wlr_scene_buffer_set_source_box(buffer, &part);
	wlr_scene_buffer_set_dest_size(buffer, width, strip->height);
	wlr_scene_node_set_position(&buffer->node, x, 0);
}

void strip_put(struct strip *strip, int width) {
	const int left = strip->widths[LEFT], right = strip->widths[RIGHT], name = strip->widths[NAME];
	const int room = width - left - right;
	// The buttons at the right are the last ones to go.
	put_piece(strip, LEFT, 0, room >= 0 ? left : 0, width);
	put_piece(strip, NAME, left, name < room ? name : room, width);
	put_piece(strip, RIGHT, width - right, right, width);
}

void strip_show(struct strip *strip, struct wlr_buffer *picture, const int widths[STRIP_PIECES], int height) {
	memcpy(strip->widths, widths, sizeof(strip->widths));
	strip->height = height;
	strip->pixels[0] = picture->width;
	strip->pixels[1] = picture->height;
	// A picture for another height would reach beyond its end.
	strip->scale = fmin((double)picture->width / total(strip), (double)picture->height / height);
	memcpy(strip->buttons, strip->next_buttons, sizeof(strip->buttons));
	memset(strip->next_buttons, 0, sizeof(strip->next_buttons));
	memcpy(strip->tabs, strip->next_tabs, sizeof(strip->tabs));
	memset(strip->next_tabs, 0, sizeof(strip->next_tabs));
	for (int piece = 0; piece < STRIP_PIECES; piece++) {
		wlr_scene_buffer_set_buffer(strip->pieces[piece], picture);
	}
}

static bool is_in(const struct strip_place *place, double x) {
	return x >= place->x && x < place->x + place->width;
}

int strip_button_at(const struct strip *strip, int width, double x) {
	if (x >= width - strip->widths[RIGHT]) {
		x += total(strip) - width;
	} else if (x >= strip->widths[LEFT]) {
		return 0;
	}
	for (int button = 1; button < STRIP_BUTTONS; button++) {
		if (is_in(&strip->buttons[button], x)) {
			return button;
		}
	}
	return 0;
}

int strip_tab_at(const struct strip *strip, int width, double x) {
	const double end = fmin(strip->widths[LEFT] + strip->widths[NAME], width - strip->widths[RIGHT]);
	for (int tab = 0; tab < TABS_MOST; tab++) {
		if (x < end && is_in(&strip->tabs[tab], x)) {
			return tab + 1;
		}
	}
	return 0;
}
