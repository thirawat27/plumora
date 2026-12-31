// A program that locks the screens. Until it unlocks them nothing else is seen, clicked or typed into, also when the
// program breaks: then the screens stay black, and only another such program can go on.
#ifndef LUMINUS_LOCK_H
#define LUMINUS_LOCK_H

#include <stdbool.h>

struct server;
struct wl_client;
struct wl_global;

void lock_start(struct server *server);
void lock_finish(struct server *server);

// With a desktop only its own programs may lock the screens.
bool lock_hides(const struct wl_client *client, const struct wl_global *global);

#endif
