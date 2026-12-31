// Windows that share one place, with a tab for each of them in the title. Only the one that was used last is seen, and
// all others follow whatever happens to it.
#ifndef LUMINUS_TABS_H
#define LUMINUS_TABS_H

#include <stdbool.h>
#include <stdint.h>

struct server;
struct window;

enum { TABS_MOST = 16 }; // in one place

// How many windows share its place with it, together with itself, or 0 when it is alone.
int tabs_count(const struct window *window);
// The one with this number, from 0 on and from the left, or NULL.
struct window *tabs_window(const struct window *window, int number);
int tabs_number(const struct window *window);

bool tabs_can_join(const struct window *window, const struct window *other);
// The window comes to the place of the other one, with all that share its own, and is seen there.
void tabs_join(struct window *window, struct window *other);
// It has a place of its own again, for now the same one.
void tabs_leave(struct window *window);
// Its tab goes to this number, and those between make room.
void tabs_put(struct window *window, int number);

// The keys. The window that is used joins the one that was used before, or leaves the place that it shares.
void tabs_change(struct server *server, uint32_t value);
// To the next tab, or with 1 to the one before.
void tabs_go(struct server *server, uint32_t back);
// Takes the tab along.
void tabs_carry(struct server *server, uint32_t back);

#endif
