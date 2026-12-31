// Windows that arrange themselves, on each workspace in a way of its own: see enum way in place.h. Dialogs, windows of a
// fixed size and those that are always in front stay free, and so does every window that somebody has let loose.
// rearrange.h has what a person can do about it.
#ifndef PLUMORA_TILE_H
#define PLUMORA_TILE_H

#include <stdbool.h>

struct server;
struct window;

void tiles_start(struct server *server);
void tiles_finish(struct server *server);

// Something has changed that all places depend on.
void tiles_soon(void);

// Columns of a row.
bool tiles_share_column(const struct window *one, const struct window *other);
// The part of the screen that its column has.
double tiles_width(const struct window *window);
// It gets a column for itself, where it is among all windows.
void tiles_part(struct window *window);

// The window stands behind this one: it would take the same place.
void tiles_follow(struct window *window, struct window *front);

#endif
