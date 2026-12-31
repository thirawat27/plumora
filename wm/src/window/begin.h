// Where a window goes that has no place yet, or wants a new one. This only looks for it, and moves nothing.
#ifndef LUMINUS_BEGIN_H
#define LUMINUS_BEGIN_H

#include <wlr/util/box.h>

struct window;

// In the middle of its parent or of the screen, and a step further down for each window that already begins there.
struct wlr_box begin_usual(struct window *window);
// Where it covers the least of the others on its screen.
struct wlr_box begin_free(struct window *window);

#endif
