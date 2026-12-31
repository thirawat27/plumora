// What a button, a finger or a pen does to the window manager itself where it goes down, at the place of the cursor.
#ifndef LUMINUS_PRESS_H
#define LUMINUS_PRESS_H

#include <stdbool.h>
#include <stdint.h>

struct below;
struct server;
struct wlr_pointer_axis_event;

// This is the window or the layer that the person works with now.
void press_use(struct server *server, const struct below *below);
// A button goes down. True when it was only for the window manager.
bool press(struct server *server, uint32_t button, uint32_t time);
// The same for a wheel, or two fingers on a touchpad.
bool press_scroll(struct server *server, const struct wlr_pointer_axis_event *event);

#endif
