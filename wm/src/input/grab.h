// What moves with the pointer until its button is released: a window, an edge of one, or a tab.
#ifndef LUMINUS_GRAB_H
#define LUMINUS_GRAB_H

#include <stdbool.h>
#include <stdint.h>

struct window;

void grab_move(struct window *window);
void grab_resize(struct window *window, uint32_t edges);
// With the edges that are nearest to the pointer, so that the window can be held anywhere.
void grab_resize_nearest(struct window *window);
void grab_tab(struct window *window);
// The window is gone, or fills its place now.
void grab_let_go(struct window *window);

bool grab_is_on(void);
// The pointer is here now. False when it holds nothing, and then the move belongs to what is below it.
bool grab_moved(double x, double y);
void grab_end(double x, double y);

#endif
