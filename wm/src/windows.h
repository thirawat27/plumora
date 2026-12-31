// All windows together: which one is used, which one is in front, and where a new one goes.
#ifndef PLUMORA_WINDOWS_H
#define PLUMORA_WINDOWS_H

#include <stdbool.h>
#include <stdint.h>
#include <wlr/util/box.h>

struct server;
struct window;
struct wlr_output;
struct wlr_surface;

void windows_start(struct server *server);
void windows_finish(struct server *server);

// A window has its first picture, or none any more.
void windows_show(struct window *window);
void windows_hide(struct window *window);

// Gives it the keyboard and brings it to the front, also when it was put away. NULL takes the keyboard away.
void windows_use(struct server *server, struct window *window);
// The one that was used before.
void windows_use_next(struct server *server);
// A layer keeps the keyboard for itself, or with NULL gives it back.
void windows_hold_keyboard(struct server *server, struct wlr_surface *holder);

void windows_maximize(struct window *window, bool maximized);
// On this screen, or with NULL on the one where the window is.
void windows_fullscreen(struct window *window, bool fullscreen, struct wlr_output *output);
void windows_minimize(struct window *window, bool minimized);
// Takes a part of a screen: see place.h. With 0 it goes back to where it was before.
void windows_snap(struct window *window, uint32_t side, struct wlr_output *output);
// In front of all other windows, also when it is not used.
void windows_keep_on_top(struct window *window, bool on_top);
// Puts all windows away, or brings those back that were put away so.
void windows_show_desktop(struct server *server);
// Whether we draw its frame.
void windows_set_framed(struct window *window, bool framed);

// The place next to this one where it can be seen and held, as X11 lets programs choose their place.
struct wlr_box windows_reachable(struct window *window, struct wlr_box box);

#endif
