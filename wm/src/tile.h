// Windows that arrange themselves, on each workspace in a way of its own: see enum way in place.h. Dialogs, windows of a
// fixed size and those that are always in front stay free, and so does every window that somebody has let loose.
#ifndef PLUMORA_TILE_H
#define PLUMORA_TILE_H

#include <stdint.h>

struct server;
struct window;

void tiles_start(struct server *server);
void tiles_finish(struct server *server);

// The workspace that was used last is arranged in the next way.
void tiles_next_way(struct server *server, uint32_t value);
// The window that is used is let loose, or takes its place again.
void tiles_loosen(struct server *server, uint32_t value);
// In a row the column that is used gets the next width, or the window joins the column on its left, or leaves it.
void tiles_widen(struct server *server, uint32_t value);
void tiles_join(struct server *server, uint32_t value);

// The next window in this direction, of enum wlr_edges, gets the keyboard.
void tiles_look_toward(struct server *server, uint32_t direction);
// An arranged window changes places with the next one there.
void tiles_go_toward(struct window *window, uint32_t direction);

// The arranged window at this point that another one could change places with, or NULL.
struct window *tiles_at(const struct window *window, double x, double y);
void tiles_swap(struct window *window, struct window *other);
// It is not held any more, and goes to its place.
void tiles_let_go(struct window *window);
// Its edges were moved, and the others get what is left.
void tiles_resized(struct window *window);

#endif
