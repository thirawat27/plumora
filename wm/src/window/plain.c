#include "window/plain.h"

#include <stddef.h>

#include "draw/canvas.h"

enum {
	PADDING = 8, // at both ends
	BUTTON = 30,
	BETWEEN = 2,
	HOLD = 36, // beside the tabs there is always a place to hold the whole window
	TAB = 160, // none is wider, and with more of them each one gets less
	RIGHT = 3 * (BUTTON + BETWEEN) + PADDING,
};

static const uint32_t CLOSE = 0xe5484d, CALLS = 0x8576ea;

bool plain_same(const struct plain_look *one, const struct plain_look *other) {
	return one->width == other->width && one->height == other->height && one->scale == other->scale &&
		one->signs == other->signs && one->active == other->active && one->filled == other->filled &&
		one->calls == other->calls && one->tabs == other->tabs && one->own == other->own &&
		one->calling == other->calling && one->button == other->button && one->tab == other->tab &&
		one->down == other->down;
}

static void draw_sign(struct canvas *canvas, int button, double x, double y, bool filled, struct paint paint) {
	const double thick = 1.75, half = 5.25; // from the middle to the end of a sign
	if (button == 0) {
		canvas_line(canvas, x - half + thick / 2, y, x + half - thick / 2, y, thick, paint);
	} else if (button == 1 && filled) {
		// One window before another: it goes back to its own size.
		const double size = 2 * half - 2, left = x - 1.25 - size / 2, top = y - half + 0.75, right = x + half - 0.75;
		canvas_round(canvas, left, y + 1.25 - size / 2, size, size, 2, thick, paint);
		canvas_line(canvas, left + 3.5, top, right, top, thick - 0.25, paint);
		canvas_line(canvas, right, top, right, y + 1.25 + size / 2 - 3.5, thick - 0.25, paint);
	} else if (button == 1) {
		canvas_round(canvas, x - half, y - half, 2 * half, 2 * half, 2, thick, paint);
	} else {
		const double far = half - thick / 2;
		canvas_line(canvas, x - far, y - far, x + far, y + far, thick, paint);
		canvas_line(canvas, x + far, y - far, x - far, y + far, thick, paint);
	}
}

static void draw_buttons(struct canvas *canvas, const struct plain_look *look, struct plain_picture *picture) {
	const int high = look->height - 10, begin = picture->left + picture->name;
	const struct paint sign = {look->signs, look->active || look->calls ? 1 : 0.65};
	for (int button = 0; button < 3; button++) {
		const int x = begin + button * (BUTTON + BETWEEN);
		// The gaps belong to them, and so does the end of the window.
		picture->buttons[button] = (struct strip_place){x, button == 2 ? RIGHT - 2 * (BUTTON + BETWEEN) : BUTTON + BETWEEN};
		const bool pointed = look->button == button + 1, closes = pointed && button == 2;
		if (pointed) {
			const double strength = closes ? (look->down ? 0.8 : 1) : (look->down ? 0.2 : 0.12);
			canvas_round(canvas, x, 5, BUTTON, high, 8, 0, (struct paint){closes ? CLOSE : look->signs, strength});
		}
		draw_sign(canvas, button, x + BUTTON / 2.0, look->height / 2.0, look->filled,
			closes ? (struct paint){0xffffff, 1} : sign);
	}
}

static void draw_tabs(struct canvas *canvas, const struct plain_look *look, const struct plain_picture *picture) {
	const double middle = look->height / 2.0;
	for (int tab = 0; tab < look->tabs; tab++) {
		const bool own = tab == look->own, pointed = tab + 1 == look->tab;
		const double x = picture->left + tab * picture->tab, wide = picture->tab - BETWEEN;
		const struct paint paint = {look->signs, own ? 0.3 : pointed ? 0.2 : 0.1};
		if (wide > 0) {
			canvas_round(canvas, x, 5, wide, look->height - 10, wide < 16 ? wide / 2 : 8, 0, paint);
		}
		if ((look->calling >> tab & 1) != 0) {
			canvas_round(canvas, x + wide / 2 - 4, middle - 4, 8, 8, 4, 0, (struct paint){CALLS, 1});
		}
	}
}

struct plain_picture plain_draw(const struct plain_look *look) {
	struct plain_picture picture = {.left = PADDING, .right = RIGHT};
	if (look->tabs > 0) {
		const int room = look->width - PADDING - HOLD - RIGHT, each = room / look->tabs;
		picture.tab = each > TAB ? TAB : each > 0 ? each : 0;
		picture.name = picture.tab * look->tabs;
	} else if (look->calls) {
		picture.left += PADDING;
	}
	struct canvas *canvas = canvas_create(picture.left + picture.name + picture.right, look->height, look->scale);
	if (canvas == NULL) {
		return picture;
	}
	if (look->tabs == 0 && look->calls) {
		canvas_round(canvas, PADDING, look->height / 2.0 - 4, 8, 8, 4, 0, (struct paint){CALLS, 1});
	}
	draw_tabs(canvas, look, &picture);
	draw_buttons(canvas, look, &picture);
	picture.buffer = canvas_finish(canvas);
	return picture;
}
