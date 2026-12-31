// Where windows go on a screen that they share. This only counts, and moves nothing.
#ifndef PLUMORA_PLACE_H
#define PLUMORA_PLACE_H

#include <stdint.h>
#include <wlr/util/box.h>

// A half is named by one of enum wlr_edges, and a quarter by two.
struct wlr_box place_part(struct wlr_box free, uint32_t side);

#endif
