// What the programs of the desktop show of windows, with luminus_desktop_v1: the menu of a window, and the windows that
// somebody chooses from while Alt is held.
#ifndef LUMINUS_DESKTOP_H
#define LUMINUS_DESKTOP_H

#include <stdbool.h>

struct server;
struct window;
struct wl_client;
struct wl_global;

void desktop_start(struct server *server);
void desktop_finish(struct server *server);
// Whether this program must not see that there is such a thing.
bool desktop_hides(const struct wl_client *client, const struct wl_global *global);

// Somebody wants something that the desktop does, such as "overview". False when no program of it is there.
bool desktop_ask(const char *action);
// Somebody wants the menu of this window at this point.
void desktop_ask_menu(struct window *window, double x, double y);

#endif
