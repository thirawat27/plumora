// What lies at a place on the screen.
#ifndef LUMINUS_BELOW_H
#define LUMINUS_BELOW_H

#include "base/server.h"

struct window;
struct wlr_surface;

// The surface that is there, with the place in it, and what it belongs to. Each may be NULL.
struct below {
	struct wlr_surface *surface;
	double x, y;
	enum owner *owner;
};

struct below below_at(struct server *server, double x, double y);
// The window that it belongs to, also when it is on its frame, or NULL.
struct window *below_window(const struct below *below);

#endif
