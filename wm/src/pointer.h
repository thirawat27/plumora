// The mouse: what lies below it, and moving and resizing windows with it.
#ifndef PLUMORA_POINTER_H
#define PLUMORA_POINTER_H

#include <stdint.h>

struct server;
struct window;
struct wlr_input_device;
struct wlr_xcursor_image;

void pointer_start(struct server *server);
void pointer_finish(struct server *server);
void pointer_add(struct server *server, struct wlr_input_device *device);
// The arrow, or NULL when no pictures of pointers are installed.
struct wlr_xcursor_image *pointer_default_image(struct server *server);

void pointer_place(struct server *server, double *x, double *y);
void pointer_go(struct server *server, double x, double y);

// Until the button is released.
void pointer_move_window(struct window *window);
void pointer_resize_window(struct window *window, uint32_t edges);
// The window is gone, or fills its place now.
void pointer_let_go(struct window *window);

#endif
