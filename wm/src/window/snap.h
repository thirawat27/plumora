// Windows that take a half or a quarter of the screen: which one an arrow key or the pointer means.
#ifndef LUMINUS_SNAP_H
#define LUMINUS_SNAP_H

#include <stdbool.h>
#include <stdint.h>

struct server;
struct window;
struct wlr_output;

// Super with an arrow: halves and quarters, up to the whole screen and down until it is put away.
void snap_toward(struct window *window, uint32_t direction);

// While a window is moved the pointer shows where it goes when it is let go at an edge of the screens.
void snap_show(struct window *window, double x, double y);
// It goes nowhere any more.
void snap_hide(void);
// It is let go there. False when it stays where it is.
bool snap_drop(struct window *window, double x, double y);

#endif
