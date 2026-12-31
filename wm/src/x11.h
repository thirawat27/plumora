// Programs for X11. Xwayland draws them, and starts only once the first one comes.
#ifndef PLUMORA_X11_H
#define PLUMORA_X11_H

#include <stdbool.h>

struct server;
struct wl_client;
struct wl_global;

void x11_start(struct server *server);
void x11_finish(struct server *server);

// What such programs need in DISPLAY. NULL when this computer has no Xwayland.
const char *x11_display(void);
// Whether this is only for Xwayland, and this program is another one.
bool x11_hides(const struct wl_client *client, const struct wl_global *global);

#endif
