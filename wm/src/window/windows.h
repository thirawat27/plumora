// Where windows go: a place of their own, or one that the screen gives them. desk.h says what is seen of them.
#ifndef LUMINUS_WINDOWS_H
#define LUMINUS_WINDOWS_H

#include <stdbool.h>
#include <stdint.h>
#include <wlr/util/box.h>

struct server;
struct space;
struct window;
struct wlr_output;

void windows_start(struct server *server);
void windows_finish(struct server *server);

// A window has its first picture, or none any more.
void windows_show(struct window *window);
void windows_hide(struct window *window);

void windows_maximize(struct window *window, bool maximized);
// On this screen, or with NULL on the one where the window is.
void windows_fullscreen(struct window *window, bool fullscreen, struct wlr_output *output);
// Takes a part of a screen: see place.h. With 0 it goes back to where it was before.
void windows_snap(struct window *window, uint32_t side, struct wlr_output *output);
// Gives it a place among those that arrange themselves, or with NULL takes it away again. While somebody holds it, or it
// fills the screen, it goes there afterwards.
void windows_tile(struct window *window, const struct wlr_box *box);
// It takes the same place as this one, and fills the screen in the same way.
void windows_follow(struct window *window, const struct window *front);
// Its frame has changed. Together with it the window takes this place, or the one that the screen gives it.
void windows_fit(struct window *window, struct wlr_box outside);
// Whether we draw its frame.
void windows_set_framed(struct window *window, bool framed);

// Somebody has moved it. It belongs to the screen now where most of it is.
void windows_settle(struct window *window);
// To a workspace, also one of another screen, together with its dialogs.
void windows_send(struct window *window, struct space *space);
// All windows of two workspaces.
void windows_swap(struct space *one, struct space *other);

// The place next to this one where it can be seen and held, as X11 lets programs choose their place.
struct wlr_box windows_reachable(struct window *window, struct wlr_box box);

#endif
