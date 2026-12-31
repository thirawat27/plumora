// What there is to point with: mice, touchpads, touchscreens and pens, and which screen each of them lies on.
#ifndef PLUMORA_DEVICE_H
#define PLUMORA_DEVICE_H

struct server;
struct wlr_input_device;

void devices_start(struct server *server);
void devices_finish(struct server *server);
void devices_add(struct server *server, struct wlr_input_device *device);

#endif
