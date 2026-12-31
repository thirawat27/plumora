#include "draw/shape.h"

#include <math.h>
#include <stdbool.h>

// How much of a square a quarter of a circle leaves free.
#define FREE_PART (1 - 3.14159265 / 4)

// How far the edge of a corner lies inside of the box, this far from its end.
static double inset(int radius, double away) {
	double high = fmin(radius - away, radius);
	return high > 0 ? radius - sqrt(radius * (double)radius - high * high) : 0;
}

// Programs do not agree on which dots belong to a circle.
static bool is_near(int radius, int row, int inside) {
	return inside > inset(radius, row + 2) - 1.5 && inside < inset(radius, row - 1) + 1.5;
}

static bool is_round(int radius, int from, int to, int inside) {
	return is_near(radius, from, inside) && is_near(radius, to, inside);
}

static bool find_corners(const pixman_box32_t *all, const pixman_box32_t *boxes, int count, struct corners *corners) {
	const int middle = all->y1 + (all->y2 - all->y1) / 2;
	int bottom = all->y1;
	double top_left = 0, top_right = 0, bottom_left = 0, bottom_right = 0;
	for (int at = 0; at < count; at++) {
		const pixman_box32_t *box = &boxes[at];
		if (box->y1 != bottom) {
			return false; // two next to each other, or none
		}
		bottom = box->y2;
		double left = (double)(box->x1 - all->x1) * (box->y2 - box->y1);
		double right = (double)(all->x2 - box->x2) * (box->y2 - box->y1);
		*(box->y1 < middle ? &top_left : &bottom_left) += left;
		*(box->y1 < middle ? &top_right : &bottom_right) += right;
	}
	*corners = (struct corners){
		.top_left = (int)lround(sqrt(top_left / FREE_PART)),
		.top_right = (int)lround(sqrt(top_right / FREE_PART)),
		.bottom_right = (int)lround(sqrt(bottom_right / FREE_PART)),
		.bottom_left = (int)lround(sqrt(bottom_left / FREE_PART)),
	};
	for (int at = 0; at < count; at++) {
		const pixman_box32_t *box = &boxes[at];
		const bool is_top = box->y1 < middle;
		// The rows of the box, counted from the end of the whole that is nearer.
		int from = is_top ? box->y1 - all->y1 : all->y2 - box->y2;
		int to = is_top ? box->y2 - all->y1 - 1 : all->y2 - box->y1 - 1;
		if (!is_round(is_top ? corners->top_left : corners->bottom_left, from, to, box->x1 - all->x1) ||
				!is_round(is_top ? corners->top_right : corners->bottom_right, from, to, all->x2 - box->x2)) {
			return false;
		}
	}
	return true;
}

static struct wlr_box to_box(const pixman_box32_t *box) {
	return (struct wlr_box){.x = box->x1, .y = box->y1, .width = box->x2 - box->x1, .height = box->y2 - box->y1};
}

int shape_pieces(const pixman_region32_t *region, struct piece pieces[], int most) {
	int count;
	const pixman_box32_t *boxes = pixman_region32_rectangles(region, &count);
	const pixman_box32_t *all = pixman_region32_extents(region);
	struct corners corners;
	if (count == 0) {
		return 0;
	}
	if (find_corners(all, boxes, count, &corners)) {
		pieces[0] = (struct piece){.box = to_box(all), .corners = corners};
		return 1;
	}
	if (count > most) {
		pieces[0] = (struct piece){.box = to_box(all)};
		return 1;
	}
	for (int at = 0; at < count; at++) {
		pieces[at] = (struct piece){.box = to_box(&boxes[at])};
	}
	return count;
}
