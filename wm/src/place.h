// Where windows go on a screen that they share. This only counts, and moves nothing.
#ifndef LUMINUS_PLACE_H
#define LUMINUS_PLACE_H

#include <stdbool.h>
#include <stdint.h>
#include <wlr/util/box.h>

enum {
	PLACE_GAP = 8, // around windows that share a screen
};

// How the windows of a workspace are arranged.
enum way {
	WAY_FREE, // each one where it was put
	WAY_HALVES, // each one in half of what is left
	WAY_MAIN, // a large one, and all others beside it
	WAY_ROW, // columns in a row that may be longer than the screen
	WAY_ONE, // one at a time
	WAY_COUNT,
};

// A half is named by one of enum wlr_edges, and a quarter by two. 0 is all of it.
struct wlr_box place_part(struct wlr_box free, uint32_t side);

// Shares it among all of these for WAY_HALVES or WAY_MAIN. The first one gets this part of it.
void place_share(struct wlr_box free, enum way way, double first, struct wlr_box boxes[], int count);
// Which part the first one has when the border next to it is here.
double place_first(struct wlr_box free, int border);
// Whether the first one lies beside the others, and not above them.
bool place_is_wide(struct wlr_box free);

// A column of a row, as wide as this part of the screen. `along` is where the left end of the screen lies in the row. It
// changes no more than it has to for the column `used` to be seen. A row that fits stands in the middle.
void place_row(struct wlr_box free, const double parts[], int count, int used, int *along, struct wlr_box boxes[]);
// Which part a column has that is this wide.
double place_column(struct wlr_box free, int width);
// The part of a column where nobody has said anything.
double place_usual_column(struct wlr_box free);
// One of the windows of a column that lie above each other.
struct wlr_box place_in_column(struct wlr_box column, int at, int count);

#endif
