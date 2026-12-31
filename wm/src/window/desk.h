// What is seen of all windows, which one is in front, and which one has the keyboard.
#ifndef LUMINUS_DESK_H
#define LUMINUS_DESK_H

#include <stdbool.h>

struct server;
struct space;
struct window;
struct wlr_surface;

// A window comes to the list and to its workspace, or goes.
void desk_add(struct window *window);
void desk_remove(struct window *window);

// Gives it the keyboard and brings it to the front, also when it was put away or is on another workspace. NULL takes
// the keyboard away.
void desk_use(struct server *server, struct window *window);
// It only gets the keyboard, and stays behind others.
void desk_use_behind(struct server *server, struct window *window);
// The one that was used before, on the same screen.
void desk_use_next(struct server *server);
// A layer keeps the keyboard for itself, or with NULL gives it back.
void desk_hold_keyboard(struct server *server, struct wlr_surface *holder);
// The same while the screens are locked, when nothing else gets it. NULL when there is nothing to type into.
void desk_lock_keyboard(struct server *server, struct wlr_surface *holder);

// A window and its dialogs are put away together, and come back together.
void desk_minimize(struct window *window, bool minimized);
// It has no room on the screen while its workspace is seen, or has room again.
void desk_wait(struct window *window, bool waits);
// Another one that has the same place is seen instead.
void desk_cover(struct window *window, bool covered);
// In front of all other windows, also when it is not used.
void desk_keep_on_top(struct window *window, bool on_top);
// Behind all other windows, also when it is used.
void desk_keep_on_bottom(struct window *window, bool on_bottom);
// In front of the others or behind them, until another one is used. The keyboard stays where it is.
void desk_raise(struct window *window);
void desk_lower(struct window *window);
// It comes along to every workspace of its screen, or stays on the one that is seen now.
void desk_keep_everywhere(struct window *window, bool everywhere);
// Only its title is seen, and nothing that somebody types gets to it, until it is unrolled. One that cannot do that
// stays as it is.
void desk_roll(struct window *window, bool rolled);
// Puts all windows away that are seen, or brings those back that were put away so.
void desk_clear(struct server *server);
// Which window lies above which, after one of them began or stopped to fill its screen.
void desk_arrange(struct server *server);
// Shows and hides windows after screens have come or gone.
void desk_look(struct server *server);

// The screen of this workspace shows it, and its window that was used last gets the keyboard. A window that the pointer
// holds comes along.
void desk_show(struct space *space);
// This does not move it on the screen, and it does not change which window has the keyboard.
void desk_put(struct window *window, struct space *space);

#endif
