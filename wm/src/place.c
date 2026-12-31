#include "place.h"

#include <stdbool.h>
#include <wlr/util/edges.h>

enum {
	GAP = 8, // around windows that share a screen
};

// One half of a length, or with none of both ends all of it.
static void part(int *begin, int *length, bool first, bool last) {
	int half = (*length - 3 * GAP) / 2;
	if (!first && !last) {
		*begin += GAP;
		*length -= 2 * GAP;
		return;
	}
	*begin += first ? GAP : *length - GAP - half;
	*length = half;
}

struct wlr_box place_part(struct wlr_box free, uint32_t side) {
	part(&free.x, &free.width, (side & WLR_EDGE_LEFT) != 0, (side & WLR_EDGE_RIGHT) != 0);
	part(&free.y, &free.height, (side & WLR_EDGE_TOP) != 0, (side & WLR_EDGE_BOTTOM) != 0);
	return free;
}
