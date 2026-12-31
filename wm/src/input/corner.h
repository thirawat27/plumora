// The corners of the screens. The pointer that rests in one of them can do something, see trigger.h.
#ifndef LUMINUS_CORNER_H
#define LUMINUS_CORNER_H

struct server;

void corners_start(struct server *server);
void corners_finish(struct server *server);
// Somebody has moved the pointer.
void corners_pointer(void);
// Or has pressed a button or let go of it: then the pointer has something else to do where it is, until it has left.
void corners_button(void);

#endif
