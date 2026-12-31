// When nobody is there: programs hear of it, and can switch the screens off until somebody comes back.
#ifndef LUMINUS_IDLE_H
#define LUMINUS_IDLE_H

#include <stdbool.h>

struct server;
struct wl_client;
struct wl_global;

void idle_start(struct server *server);
void idle_finish(struct server *server);

// Somebody types, or moves something.
void idle_end(void);
// With a desktop only its own programs may switch the screens off.
bool idle_hides(const struct wl_client *client, const struct wl_global *global);

#endif
