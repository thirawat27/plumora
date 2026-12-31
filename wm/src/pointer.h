// The mouse, and what lies below it.
#ifndef PLUMORA_POINTER_H
#define PLUMORA_POINTER_H

struct server;
struct wlr_input_device;

void pointer_start(struct server *server);
void pointer_finish(struct server *server);
void pointer_add(struct server *server, struct wlr_input_device *device);
void pointer_go(struct server *server, double x, double y);

#endif
