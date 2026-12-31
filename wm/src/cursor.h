// The arrow on the screen: where it is, and what it looks like.
#ifndef PLUMORA_CURSOR_H
#define PLUMORA_CURSOR_H

struct server;
struct wlr_surface;
struct wlr_xcursor_image;

void cursor_start(struct server *server);
void cursor_finish(struct server *server);
// Nobody uses a mouse now, and until somebody does the arrow is not seen.
void cursor_hide(struct server *server);
void cursor_reveal(struct server *server);
// One of the names of the shapes, such as "grabbing".
void cursor_show(struct server *server, const char *name);
// A picture of a program, or with NULL none.
void cursor_show_surface(struct server *server, struct wlr_surface *surface, int x, int y);
// The arrow, or NULL when no pictures of pointers are installed.
struct wlr_xcursor_image *cursor_default_image(struct server *server);

#endif
