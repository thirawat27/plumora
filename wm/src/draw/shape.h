// Reads the shape of a region: programs describe a box with round corners as many flat boxes.
#ifndef LUMINUS_SHAPE_H
#define LUMINUS_SHAPE_H

#include <pixman.h>
#include <wlr/util/box.h>

#include "draw/effects.h"

struct piece {
	struct wlr_box box;
	struct corners corners;
};

// Divides the region into pieces, and returns how many they are. A region with more than `most` boxes that is not one box
// with round corners is taken as the box around it.
int shape_pieces(const pixman_region32_t *region, struct piece pieces[], int most);

#endif
