// The parts of the desktop itself, such as the bar and the wallpaper: they lie at the edges of a screen, before or behind
// the windows, and may keep their place free of windows.
#ifndef PLUMORA_LAYER_H
#define PLUMORA_LAYER_H

struct server;
struct wlr_surface;

void layers_start(struct server *server);
void layers_finish(struct server *server);

// Something else than a window was clicked. A layer that wants the keyboard on a click gets it.
void layers_clicked(struct server *server, struct wlr_surface *surface);

#endif
