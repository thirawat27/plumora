// Where the window that an action is about goes, and how large it is: the part of action.c that has numbers in it. What
// the words say is checked when they are read, without a server.
#ifndef LUMINUS_BOUNDS_H
#define LUMINUS_BOUNDS_H

#include <stdbool.h>
#include <stdint.h>

struct server;

// "800x600" or "50%x100%" of the screen.
bool bounds_can_size(const char *text);
void bounds_size(struct server *server, const char *text);
// "100 50" or "0% 50%" from the corner of its free part, "pointer", "free" or "usual".
bool bounds_can_place(const char *text);
void bounds_place(struct server *server, const char *text);
void bounds_center(struct server *server, uint32_t value);

// "left", "right", "up" or "down" to the next edge, or with a length behind it so far.
bool bounds_can_change(const char *text);
void bounds_grow(struct server *server, const char *text);
void bounds_shrink(struct server *server, const char *text);
// Here "far" also stands for a length: past all windows to the edge of the screen.
bool bounds_can_go(const char *text);
void bounds_go(struct server *server, const char *text);

// "left", "up-right" and so on: this half or quarter of the screen.
bool bounds_can_fill(const char *text);
void bounds_fill(struct server *server, const char *text);
// The enum wlr_edges of such a word, or 0.
uint32_t bounds_part(const char *text);
// Not larger than its screen, and not beyond it.
void bounds_fit(struct server *server, uint32_t value);

// "window" or "screen", and a place in it like that of a window. A number below 0 counts from the other end.
bool bounds_can_point(const char *text);
void bounds_point(struct server *server, const char *text);

#endif
