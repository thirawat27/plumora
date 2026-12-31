// What a person does with windows that arrange themselves: see tile.h.
#ifndef LUMINUS_REARRANGE_H
#define LUMINUS_REARRANGE_H

#include <stdbool.h>
#include <stdint.h>

struct server;
struct window;

// The workspace that was used last is arranged in the next way.
void rearrange_next_way(struct server *server, uint32_t value);
// It lies where somebody puts it, or takes its place again.
void rearrange_let_loose(struct window *window, bool loose);
// The same with the window that is used, whatever it is not yet.
void rearrange_loosen(struct server *server, uint32_t value);
// In a row the column that is used gets the next width, or the window joins the column on its left, or leaves it.
void rearrange_widen(struct server *server, uint32_t value);
void rearrange_join(struct server *server, uint32_t value);

// The next window in this direction, of enum wlr_edges, gets the keyboard.
void rearrange_look_toward(struct server *server, uint32_t direction);
// An arranged window changes places with the next one there.
void rearrange_go_toward(struct window *window, uint32_t direction);

// The arranged window at this point that another one could change places with, or NULL.
struct window *rearrange_at(const struct window *window, double x, double y);
void rearrange_swap(struct window *window, struct window *other);
// It is not held any more, and goes to its place.
void rearrange_let_go(struct window *window);
// Its edges were moved, and the others get what is left.
void rearrange_resized(struct window *window);

#endif
