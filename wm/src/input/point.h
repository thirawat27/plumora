// Where the pointer is, and which surface hears of it.
#ifndef LUMINUS_POINT_H
#define LUMINUS_POINT_H

#include <stdint.h>

struct server;

// Something else than a mouse, such as a finger or a key, puts it there.
void point_put(struct server *server, double x, double y, uint32_t time);
void point_go(struct server *server, double x, double y);
// The cursor has been moved by hand.
void point_moved(struct server *server, uint32_t time);
// It is where it was, but something else may be below it now.
void point_pass(struct server *server, uint32_t time);
// What is dragged hangs on the pointer.
void point_carry(struct server *server);

#endif
