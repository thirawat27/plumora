// The keyboards, and the keys that belong to the window manager.
#ifndef LUMINUS_KEYBOARD_H
#define LUMINUS_KEYBOARD_H

struct server;
struct wlr_input_device;

void keyboards_start(struct server *server);
void keyboards_add(struct server *server, struct wlr_input_device *device);

#endif
