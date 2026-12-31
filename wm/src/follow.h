// The window below the pointer has the keyboard, for those who want it so: see "focus" in settings.c.
#ifndef LUMINUS_FOLLOW_H
#define LUMINUS_FOLLOW_H

struct server;
struct window;

void follow_start(struct server *server);
void follow_finish(struct server *server);
// Somebody has moved the pointer, and it is on this window now, or with NULL on none.
void follow_pointer(struct server *server, struct window *window);

#endif
