#include "window/place.h"

#include <wlr/util/edges.h>

#include "settings/settings.h"

// One half of a length, or with none of both ends all of it.
static void part(int *begin, int *length, bool first, bool last) {
	int half = (*length - 3 * settings()->gap) / 2;
	if (!first && !last) {
		*begin += settings()->gap;
		*length -= 2 * settings()->gap;
		return;
	}
	*begin += first ? settings()->gap : *length - settings()->gap - half;
	*length = half;
}

struct wlr_box place_part(struct wlr_box free, uint32_t side) {
	part(&free.x, &free.width, (side & WLR_EDGE_LEFT) != 0, (side & WLR_EDGE_RIGHT) != 0);
	part(&free.y, &free.height, (side & WLR_EDGE_TOP) != 0, (side & WLR_EDGE_BOTTOM) != 0);
	return free;
}

static struct wlr_box inside(struct wlr_box free) {
	return (struct wlr_box){free.x + settings()->gap, free.y + settings()->gap, free.width - 2 * settings()->gap, free.height - 2 * settings()->gap};
}

// Takes this much of the room, on its left or above.
static struct wlr_box take(struct wlr_box *room, bool wide, int length) {
	struct wlr_box piece = *room;
	if (wide) {
		piece.width = length;
		room->x += length + settings()->gap;
		room->width -= length + settings()->gap;
	} else {
		piece.height = length;
		room->y += length + settings()->gap;
		room->height -= length + settings()->gap;
	}
	return piece;
}

static struct wlr_box cut(struct wlr_box *room, bool wide, double part) {
	return take(room, wide, (int)(((wide ? room->width : room->height) - settings()->gap) * part));
}

// One of so many that are all as long as each other.
static struct wlr_box one_of(struct wlr_box *room, bool wide, int count) {
	return take(room, wide, ((wide ? room->width : room->height) - (count - 1) * settings()->gap) / count);
}

bool place_is_wide(struct wlr_box free) {
	return free.width > free.height;
}

void place_share(struct wlr_box free, enum way way, double first, struct wlr_box boxes[], int count) {
	const bool wide = place_is_wide(free);
	struct wlr_box room = inside(free);
	for (int at = 0; at < count; at++) {
		if (at == count - 1) {
			boxes[at] = room;
		} else if (at == 0) {
			boxes[at] = cut(&room, wide, first);
		} else if (way == WAY_MAIN) {
			boxes[at] = one_of(&room, !wide, count - at);
		} else {
			boxes[at] = cut(&room, place_is_wide(room), 0.5);
		}
	}
}

static double part_of(int length, int room) {
	const double part = room > 0 ? (double)length / room : 0.5;
	return part < 0.2 ? 0.2 : part > 0.8 ? 0.8 : part;
}

double place_first(struct wlr_box free, int border) {
	return place_is_wide(free) ? part_of(border - free.x - settings()->gap, free.width - 3 * settings()->gap) :
		part_of(border - free.y - settings()->gap, free.height - 3 * settings()->gap);
}

static int column_width(struct wlr_box free, double part) {
	return (int)((free.width - settings()->gap) * part) - settings()->gap;
}

void place_row(struct wlr_box free, const double parts[], int count, int used, int *along, struct wlr_box boxes[]) {
	const struct wlr_box room = inside(free);
	int all = settings()->gap;
	for (int at = 0; at < count; at++) {
		boxes[at] = (struct wlr_box){all, room.y, column_width(free, parts[at]), room.height};
		all += boxes[at].width + settings()->gap;
	}
	if (used >= 0 && used < count) {
		const int left = boxes[used].x - settings()->gap, right = boxes[used].x + boxes[used].width + settings()->gap;
		*along = *along < right - free.width ? right - free.width : *along;
		*along = *along > left ? left : *along;
	}
	*along = *along > all - free.width ? all - free.width : *along;
	if (all <= free.width) {
		*along = -(free.width - all) / 2;
	} else if (*along < 0) {
		*along = 0;
	}
	for (int at = 0; at < count; at++) {
		boxes[at].x += free.x - *along;
	}
}

double place_column(struct wlr_box free, int width) {
	const double part = (double)(width + settings()->gap) / (free.width - settings()->gap);
	return part < 0.2 ? 0.2 : part > 1 ? 1 : part;
}

double place_usual_column(struct wlr_box free) {
	return free.width >= 2400 ? 1.0 / 3 : free.width >= 1100 ? 0.5 : 1;
}

struct wlr_box place_in_column(struct wlr_box column, int at, int count) {
	struct wlr_box piece = column;
	for (; at >= 0 && count > 1; at--, count--) {
		piece = one_of(&column, false, count);
	}
	return at < 0 ? piece : column;
}
